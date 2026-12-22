//! `trysearch`, Linux: BYOND's two inlined searches jump to [`caught_search`] and [`recursion_search`], and a call the
//! search goes past goes through a stub before it and one after it, which raises a passed-on error as if the call had
//! thrown it ([`throw_pending`]).

use std::arch::naked_asm;

use super::{CALLS, PENDING, Pending, SEARCH, Search, THROUGH, enter, find_try, find_try_from, leave, pop};
use crate::base::code::{self, Addr, Cond, Foreign, Stub};
use crate::base::feature::Ctx;
use crate::base::image::Image;
use crate::base::{Result, bail, ensure};
use crate::server::values;

/// Where a caught error finds no `try` left in the proc, the search for its caller's, which stops at `waitfor = 0`
/// calls. A caught error's unwinding of the value stack, after each value's `call release` (which `argload` retargets,
/// so not part of the pattern): mov esi,[running] ; add esp,10h ; jmp next. Then: mov eax,edx ; mov edx,[edx+4] (the
/// caller) ; test edx,edx ; je none ; mov eax,[eax] ; test byte [eax+4],10h ; je next_frame
const CAUGHT_STOPS: &str = "8B 35 ?? ?? ?? ?? 83 C4 10 EB ?? 8B 85 ?? ?? ?? ?? A3 ?? ?? ?? ?? 89 D0 8B 52 04 85 D2 74 \
                            ?? 8B 00 F6 40 04 10 0F 84";
/// Since 516.1690, which goes past calls also flagged `THROUGH`: mov eax,[ebp-x] ; mov [y],eax ; mov eax,edx ;
/// mov edx,[edx+4] ; test edx,edx ; je none ; mov eax,[eax] ; movzx eax,byte [eax+4] ; and eax,50h ; cmp al,10h ;
/// jne next_frame
const CAUGHT_THROUGH: &str = "8B 85 ?? ?? ?? ?? A3 ?? ?? ?? ?? 89 D0 8B 52 04 85 D2 74 ?? 8B 00 0F B6 40 04 83 E0 50 \
                              3C 10 0F 85";
/// The search itself (mov eax,edx) and, after it, the no-caller target's `je` and the next frame's `jcc` field, in
/// each.
const CAUGHT_STOPS_AT: (usize, usize) = (22, 17);
const CAUGHT_THROUGH_AT: (usize, usize) = (11, 22);
const CAUGHT_NONE: usize = 8;
/// next_frame: cmp dword [edx+try],0 ; je search ; (found:) ... ; mov byte [pending],1
const CAUGHT_FRAME: &str = "83 7A ?? 00 0F 84";
const FRAME_TRY: usize = 2;
const FRAME_FOUND: usize = 10;
/// The search when the recursion limit is hit: its entry, mov ecx,[running] ; mov eax,ecx ; jmp check, then (after
/// padding) its loop: mov edx,[eax+4] ; test edx,edx ; je none ; mov eax,[eax] ; test byte [eax+4],10h ; jne none ;
/// mov eax,[edx+try] ; test eax,eax ; jne found ; mov eax,edx ; check: test eax,eax ; jne loop
const RECURSION_ENTRY: &str = "8B 0D ?? ?? ?? ?? 89 C8 EB";
const RECURSION_STOPS: &str = "8B 50 04 85 D2 74 ?? 8B 00 F6 40 04 10 75 ?? 8B 42 ?? 85 C0 75 ?? 89 D0 85 C0 75";
/// ... since 516.1690: mov eax,[eax] ; movzx eax,byte [eax+4] ; and eax,50h ; cmp al,10h ; je none ; ...
const RECURSION_THROUGH: &str = "8B 50 04 85 D2 74 ?? 8B 00 0F B6 40 04 83 E0 50 3C 10 74 ?? 8B 42 ?? 85 C0 75 ?? 89 \
                                 D0 85 C0 75";
/// In the loop: the two `none` jumps' fields, the try slot, and the `found` jump's field.
const RECURSION_STOPS_AT: ([usize; 2], usize, usize) = ([6, 14], 17, 21);
const RECURSION_THROUGH_AT: ([usize; 2], usize, usize) = ([6, 19], 22, 26);
/// How far before the loop the entry is.
const RECURSION_ENTRY_SPAN: usize = 0x10;
/// 515's search, which goes past every call: mov eax,[eax+4] ; test eax,eax ; je ; cmp dword [eax+try],0 ; je
const SEARCH_ALL: &str = "8B 40 04 85 C0 74 ?? 83 78 ?? 00 74 ??";
const RECURSION_RUNNING: usize = 2;
/// The raise of the pending error in the running proc: sub esp,0Ch ; mov byte [pending],0 ; push 0Ch ;
/// call __cxa_allocate_exception ; add esp,0Ch ; mov dword [eax],-1 ; movq xmm0,[error] ; movq [eax+4],xmm0 ;
/// push 0 ; push type_info ; push eax ; call __cxa_throw
const RAISE: &str = "83 EC 0C C6 05 ?? ?? ?? ?? 00 6A 0C E8 ?? ?? ?? ?? 83 C4 0C C7 00 FF FF FF FF F3 0F 7E 05 ?? ?? ?? \
                     ?? 66 0F D6 40 04 6A 00 68 ?? ?? ?? ?? 50 E8";
const RAISE_PENDING: usize = 5;
const RAISE_ALLOCATE: usize = 12;
const RAISE_ERROR: usize = 30;
const RAISE_TYPE: usize = 42;
const RAISE_THROW: usize = 47;

static RUNNING: Addr = Addr::new();
static CAUGHT_FOUND: Addr = Addr::new();
static CAUGHT_NO: Addr = Addr::new();
static RECURSION_YES: Addr = Addr::new();
static RECURSION_NO: Addr = Addr::new();
/// The pending error's flag and value.
static FLAG: Addr = Addr::new();
static ERROR: Addr = Addr::new();
/// `__cxa_allocate_exception` and `__cxa_throw` as BYOND calls them, and the type BYOND throws its errors as.
static ALLOCATE: Foreign<unsafe extern "C" fn(usize) -> usize> = Foreign::new();
static THROW: Foreign<unsafe extern "C" fn(usize, usize, usize) -> !> = Foreign::new();
static TYPE_INFO: Addr = Addr::new();

/// The pending error as BYOND raises it: an exception object of -1 and the error's value, the flag cleared.
extern "C" fn exception() -> usize {
    // SAFETY: BYOND's allocation of an exception object of its size; the globals found at install.
    unsafe {
        let e = ALLOCATE.get()(12);
        code::write::<i32>(e, -1);
        code::write::<u64>(e + 4, code::read::<u64>(ERROR.get()));
        code::write::<u8>(FLAG.get(), 0);
        e
    }
}

/// Throws [`exception`], jumped to with a call's return address pushed where the call pushed it: its unwind
/// information makes it a frame the call made, so the unwinder goes on to the call's function as if the call had
/// thrown.
#[unsafe(naked)]
unsafe extern "C" fn throw_pending() {
    naked_asm!(
        ".cfi_startproc",
        "sub esp, 12",
        ".cfi_adjust_cfa_offset 12",
        "call {exception}",
        "mov dword ptr [esp], eax",
        "mov eax, dword ptr [{type_info}]",
        "mov dword ptr [esp + 4], eax",
        "mov dword ptr [esp + 8], 0",
        "call dword ptr [{throw}]",
        "ud2",
        ".cfi_endproc",
        exception = sym exception,
        type_info = sym TYPE_INFO,
        throw = sym THROW,
    )
}

/// In place of the search after a caught error (the frame in edx): [`find_try_from`], then BYOND's found or none
/// case.
#[unsafe(naked)]
unsafe extern "C" fn caught_search() {
    naked_asm!(
        "push ebx",
        "mov ebx, esp",
        "and esp, -16",
        "sub esp, 12",
        "push edx",
        "call {find}",
        "mov esp, ebx",
        "pop ebx",
        "test eax, eax",
        "jz 2f",
        "jmp dword ptr [{found}]",
        "2:",
        "jmp dword ptr [{none}]",
        find = sym find_try_from,
        found = sym CAUGHT_FOUND,
        none = sym CAUGHT_NO,
    )
}

/// In place of the search when the recursion limit is hit: [`find_try`], then BYOND's found case or its none case
/// (the running frame in ecx).
#[unsafe(naked)]
unsafe extern "C" fn recursion_search() {
    naked_asm!(
        "push ebx",
        "mov ebx, esp",
        "and esp, -16",
        "call {find}",
        "mov esp, ebx",
        "pop ebx",
        "mov ecx, dword ptr [{running}]",
        "mov ecx, dword ptr [ecx]",
        "test eax, eax",
        "jz 2f",
        "jmp dword ptr [{found}]",
        "2:",
        "jmp dword ptr [{none}]",
        find = sym find_try,
        running = sym RUNNING,
        found = sym RECURSION_YES,
        none = sym RECURSION_NO,
    )
}

/// The searches to replace.
#[derive(Clone, Copy)]
struct Searches {
    caught: usize,
    recursion: usize,
    frame: usize,
    caught_none: usize,
    recursion_found: usize,
    recursion_none: usize,
    search: Search,
}

fn searches(core: &Image, through: u8) -> Result<Searches> {
    let (caught_ida, (at, next), loop_ida, (none, try_slot, found)) = if through == 0 {
        (CAUGHT_STOPS, CAUGHT_STOPS_AT, RECURSION_STOPS, RECURSION_STOPS_AT)
    } else {
        (CAUGHT_THROUGH, CAUGHT_THROUGH_AT, RECURSION_THROUGH, RECURSION_THROUGH_AT)
    };
    let caught = core.find_unique(caught_ida, "caught error's try search")? + at;
    let frame = core.rel32(caught + next)?;
    core.require(frame, CAUGHT_FRAME, "caught error's try search: frame check")?;
    ensure!(core.rel32(frame + 6)? == caught, "caught error's try search: not a loop");
    let try_at = usize::from(core.u8_at(frame + FRAME_TRY)?);
    let top = core.find_unique(loop_ida, "recursion limit's try search")?;
    let recursion = core.find_unique_in(
        top - RECURSION_ENTRY_SPAN,
        RECURSION_ENTRY_SPAN,
        RECURSION_ENTRY,
        "recursion limit's try search: entry",
    )?;
    let recursion_none = core.rel8(top + none[0])?;
    ensure!(
        core.rel8(top + none[1])? == recursion_none && usize::from(core.u8_at(top + try_slot)?) == try_at,
        "recursion limit's try search: not as expected"
    );
    let running = core.ptr_at(recursion + RECURSION_RUNNING)?;
    Ok(Searches {
        caught,
        recursion,
        frame,
        caught_none: core.rel8(caught + CAUGHT_NONE)?,
        recursion_found: core.rel8(top + found)?,
        recursion_none,
        search: Search { running, try_at, through },
    })
}

/// Replace BYOND's searches, once: `None` if they go past every call (515), else the search replaced.
pub(in super::super) fn hook(cx: &Ctx) -> Result<Option<Search>> {
    let found = *cx.shared("try search", |cx| {
        let core = cx.core();
        if !core.probe_all(CAUGHT_STOPS)?.is_empty() {
            return searches(core, 0).map(Some);
        }
        if !core.probe_all(CAUGHT_THROUGH)?.is_empty() {
            return searches(core, THROUGH).map(Some);
        }
        core.find_unique(SEARCH_ALL, "try search")?;
        Ok(None)
    })?;
    let Some(s) = found else { return Ok(None) };
    if !SEARCH.is_set() {
        let core = cx.core();
        core.untouched(&[(s.caught, 5)])?;
        core.jump(s.caught, 5, caught_search as unsafe extern "C" fn())?;
        core.jump(s.recursion, 6, recursion_search as unsafe extern "C" fn())?;
        RUNNING.set(s.search.running);
        CAUGHT_FOUND.set(s.frame + FRAME_FOUND);
        CAUGHT_NO.set(s.caught_none);
        RECURSION_YES.set(s.recursion_found);
        RECURSION_NO.set(s.recursion_none);
        CALLS.set(Vec::new())?;
        SEARCH.commit(cx, s.search);
    }
    Ok(Some(s.search))
}

/// The target of the `call rel32` field at `field` as it is now (BYOND's calls into libstdc++ are relocated at load).
fn live_call(core: &Image, field: usize) -> Result<usize> {
    Ok((field + 4).wrapping_add(core.live_u32(field)? as i32 as usize))
}

/// Find how BYOND raises a pending error, for [`after_call`].
pub(in super::super) fn pass_on(cx: &Ctx) -> Result<()> {
    let flag = *cx.shared("pending error raise", |cx| {
        let core = cx.core();
        let copies = core.probe_all(RAISE)?;
        let raise = copies.first_or("pending error raise")?;
        core.require(raise, RAISE, "pending error raise")?;
        let parts = |at: usize| -> Result<[usize; 3]> {
            Ok([core.ptr_at(at + RAISE_PENDING)?, core.ptr_at(at + RAISE_ERROR)?, core.ptr_at(at + RAISE_TYPE)?])
        };
        let [flag, error, type_info] = parts(raise)?;
        for &copy in copies.iter() {
            ensure!(parts(copy)? == [flag, error, type_info], "pending error raises differ");
        }
        FLAG.set(flag);
        ERROR.set(error);
        TYPE_INFO.set(type_info);
        ALLOCATE.set(live_call(core, raise + RAISE_ALLOCATE + 1)?);
        THROW.set(live_call(core, raise + RAISE_THROW + 1)?);
        Ok(flag)
    })?;
    let release = Foreign::at(values::release(cx)?);
    PENDING.commit(cx, Pending { flag, release });
    Ok(())
}

/// A call to patch: the call, its target, the length of the whole position-independent instructions after it that
/// its stub moves, and the stack its target pops (the result's address).
pub(in super::super) struct Site {
    pub(in super::super) at: usize,
    pub(in super::super) target: usize,
    pub(in super::super) moved: usize,
    pub(in super::super) popped: u8,
}

/// The stub the call at `site` calls instead: [`enter`] with the call's stack position (registers kept for the
/// call), then the target as if called from the site.
pub(in super::super) fn before_call(site: &Site) -> Result<usize> {
    Stub::new()
        .bytes(&[0x50, 0x52, 0x51]) // push eax ; push edx ; push ecx
        .bytes(&[0x8D, 0x44, 0x24, 0x10]) // lea eax,[esp+16]
        .bytes(&[0x83, 0xEC, 0x0C]) // sub esp,12
        .bytes(&[0x50]) // push eax
        .call(enter as extern "C" fn(usize))
        .bytes(&[0x83, 0xC4, 0x10]) // add esp,16
        .bytes(&[0x59, 0x5A, 0x58]) // pop ecx ; pop edx ; pop eax
        .jmp(site.target)
        .exec()
}

/// The stub the site jumps to after the call, in place of the moved instructions, then back. With `raises`, it calls
/// [`leave`] with the result (eax points to it) and, to pass an error on, jumps to [`throw_pending`] with the call's
/// return address pushed at the call's stack position, as if the call had thrown it; without, BYOND passes the error
/// on itself and it only calls [`pop`].
pub(in super::super) fn after_call(core: &Image, site: &Site, raises: bool) -> Result<usize> {
    let back = site.at + 5;
    let mut stub = Stub::new();
    let pass = stub.label();
    if site.popped != 0 {
        stub.bytes(&[0x83, 0xEC, site.popped]); // sub esp,popped (the call's stack position)
    }
    stub.bytes(&[0x50]); // push eax
    if raises {
        stub.bytes(&[0xFF, 0x70, 0x04]) // push dword [eax+4]
            .bytes(&[0xFF, 0x30]) // push dword [eax]
            .bytes(&[0x8D, 0x4C, 0x24, 0x0C]) // lea ecx,[esp+12]
            .bytes(&[0x51]) // push ecx
            .call(leave as extern "C" fn(usize, u32, u32) -> bool)
            .bytes(&[0x83, 0xC4, 0x0C]) // add esp,12
            .bytes(&[0x84, 0xC0]) // test al,al
            .bytes(&[0x58]) // pop eax
            .jcc8(Cond::NotEqual, pass);
    } else {
        stub.bytes(&[0x8D, 0x4C, 0x24, 0x04]) // lea ecx,[esp+4]
            .bytes(&[0x83, 0xEC, 0x08]) // sub esp,8
            .bytes(&[0x51]) // push ecx
            .call(pop as extern "C" fn(usize))
            .bytes(&[0x83, 0xC4, 0x0C]) // add esp,12
            .bytes(&[0x58]); // pop eax
    }
    if site.popped != 0 {
        stub.bytes(&[0x83, 0xC4, site.popped]); // add esp,popped
    }
    stub.bytes(core.bytes(back, site.moved)?) // the moved instructions
        .jmp(back + site.moved);
    if raises {
        stub.bind(pass)
            .bytes_u32(&[0x68], back as u32, &[]) // push return address
            .jmp(throw_pending as unsafe extern "C" fn());
    }
    stub.exec()
}

/// The length of the whole instructions at `at` that a stub can run anywhere, at least the 5 bytes of a jump: a
/// `mov` to a register from an absolute address, `[ebp+disp32]`, or a register's address, an `add` or `sub` of esp,
/// and a `movq` to an XMM register from `[ebp+disp]`.
pub(in super::super) fn movable(core: &Image, at: usize) -> Result<usize> {
    let mut len = 0;
    while len < 5 {
        let [op, a, b, c] = core.array::<4>(at + len)?;
        len += match (op, a, b, c & 0xC7) {
            (0xA1, ..) => 5,
            (0x8B, modrm, ..) if matches!(modrm & 0xC7, 0x05 | 0x85) => 6,
            (0x8B, modrm, ..) if modrm & 0xC0 == 0 && !matches!(modrm & 7, 4 | 5) => 2,
            (0x83, 0xC4 | 0xEC, ..) => 3,
            (0xF3, 0x0F, 0x7E, 0x45) => 5,
            (0xF3, 0x0F, 0x7E, 0x85) => 8,
            _ => bail!("{at:#x}: no movable instructions after a call"),
        };
    }
    Ok(len)
}
