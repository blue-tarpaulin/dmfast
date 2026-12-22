//! `trysearch`, Windows: the calls of BYOND's search function call [`find_try`], and [`call_stub`] makes a call the
//! search goes past, raising a passed-on error where the call returns.

use std::arch::naked_asm;

use super::{CALLS, PENDING, Pending, SEARCH, Search, THROUGH, enter, find_try, leave};
use crate::base::code::{Addr, Cond, Foreign, Stub};
use crate::base::feature::Ctx;
use crate::base::{Result, ensure};
use crate::server::values;

/// The search for an error's `try`, which stops at `waitfor = 0` calls: mov eax,[running] ; test eax,eax ; je none ;
/// (loop:) mov ecx,[eax+4] (the caller) ; test ecx,ecx ; je none ; mov eax,[eax] ; test byte [eax+4],10h ;
/// jne none ; mov eax,ecx ; mov ecx,[eax+try] ; test ecx,ecx ; je loop ; mov eax,ecx ; ret ; none: xor eax,eax ; ret
const SEARCH_STOPS: &str = "A1 ?? ?? ?? ?? 85 C0 74 ?? 0F 1F 80 00 00 00 00 8B 48 04 85 C9 74 ?? 8B 00 F6 40 04 10 \
                            75 ?? 8B C1 8B 48 ?? 85 C9 74 ?? 8B C1 C3 33 C0 C3";
const SEARCH_RUNNING: usize = 1;
const SEARCH_TRY: usize = 35;
/// Since 516.1690, which goes past calls also flagged `THROUGH`: ... ; mov al,[eax+4] ; and al,50h ; cmp al,10h ; ...
const SEARCH_THROUGH: &str = "A1 ?? ?? ?? ?? 85 C0 74 ?? 0F 1F 80 00 00 00 00 8B 48 04 85 C9 74 ?? 8B 00 8A 40 04 24 \
                              50 3C 10 74 ?? 8B C1 8B 48 ?? 85 C9 74 ?? 8B C1 C3 33 C0 C3";
const SEARCH_THROUGH_TRY: usize = 38;
/// 515's, which goes past every call: mov ecx,[running] ; test ecx,ecx ; je none ; (loop:) mov ecx,[ecx+4] ;
/// test ecx,ecx ; je none ; mov eax,[ecx+try] ; test eax,eax ; je loop ; ret
const SEARCH_ALL: &str = "8B 0D ?? ?? ?? ?? 85 C9 74 ?? 66 0F 1F 44 00 00 8B 49 04 85 C9 74 ?? 8B 41 ?? 85 C0 74 ?? \
                          C3 33 C0 C3";
/// The raise of the pending error in the running proc: push error ; push -1 ; lea ecx,[ebp-x] ;
/// mov byte [pending],0 ; call make_exception ; push throw_info ; lea eax,[ebp-x] ; push eax ; call throw
const RAISE: &str = "68 ?? ?? ?? ?? 6A FF 8D 8D ?? ?? ?? ?? C6 05 ?? ?? ?? ?? 00 E8 ?? ?? ?? ?? 68 ?? ?? ?? ?? 8D 85 ?? \
                     ?? ?? ?? 50 E8";
const RAISE_ERROR: usize = 1;
const RAISE_PENDING: usize = 15;
const RAISE_MAKE: usize = 20;
const RAISE_INFO: usize = 26;
const RAISE_THROW: usize = 37;

/// The pending error's flag and value, and BYOND's construction and throw of its exception.
static FLAG: Addr = Addr::new();
static ERROR: Addr = Addr::new();
static MAKE_EXCEPTION: Addr = Addr::new();
static THROW_INFO: Addr = Addr::new();
static THROW: Addr = Addr::new();

/// Replace BYOND's search, once: `None` if it goes past every call (515), else the search replaced.
pub(in super::super) fn hook(cx: &Ctx) -> Result<Option<Search>> {
    let found = *cx.shared("try search", |cx| {
        let core = cx.core();
        let (ida, try_at, through) = if !core.probe_all(SEARCH_STOPS)?.is_empty() {
            (SEARCH_STOPS, SEARCH_TRY, 0)
        } else if !core.probe_all(SEARCH_THROUGH)?.is_empty() {
            (SEARCH_THROUGH, SEARCH_THROUGH_TRY, THROUGH)
        } else {
            core.find_unique(SEARCH_ALL, "try search")?;
            return Ok(None);
        };
        let search = core.find_unique(ida, "try search")?;
        let running = core.ptr_at(search + SEARCH_RUNNING)?;
        let try_at = usize::from(core.u8_at(search + try_at)?);
        Ok(Some((search, Search { running, try_at, through })))
    })?;
    let Some((at, search)) = found else { return Ok(None) };
    if !SEARCH.is_set() {
        cx.core().redirect_calls(at, find_try as extern "C" fn() -> usize)?;
        CALLS.set(Vec::new())?;
        SEARCH.commit(cx, search);
    }
    Ok(Some(search))
}

/// Find how BYOND raises a pending error, for [`call_stub`].
pub(in super::super) fn pass_on(cx: &Ctx) -> Result<()> {
    let flag = *cx.shared("pending error raise", |cx| {
        let core = cx.core();
        let copies = core.probe_all(RAISE)?;
        let raise = copies.first_or("pending error raise")?;
        core.require(raise, RAISE, "pending error raise")?;
        let parts = |at: usize| -> Result<[usize; 3]> {
            Ok([core.ptr_at(at + RAISE_PENDING)?, core.ptr_at(at + RAISE_ERROR)?, core.ptr_at(at + RAISE_INFO)?])
        };
        let [flag, error, info] = parts(raise)?;
        for &copy in copies.iter() {
            ensure!(parts(copy)? == [flag, error, info], "pending error raises differ");
        }
        FLAG.set(flag);
        ERROR.set(error);
        THROW_INFO.set(info);
        MAKE_EXCEPTION.set(core.call_target(raise + RAISE_MAKE)?);
        THROW.set(core.call_target(raise + RAISE_THROW)?);
        Ok(flag)
    })?;
    let release = Foreign::at(values::release(cx)?);
    PENDING.commit(cx, Pending { flag, release });
    Ok(())
}

/// Raise the pending error as BYOND does, jumped to with the stack as at a function's entry: every caller unwinds as
/// if the call that entered had thrown it.
#[unsafe(naked)]
unsafe extern "C" fn raise_pending() {
    naked_asm!(
        // The exception object, on this stack, which stays until the catch is done.
        "sub esp, 16",
        "mov eax, dword ptr [{flag}]",
        "mov byte ptr [eax], 0",
        "push dword ptr [{error}]",
        "push -1",
        "lea ecx, [esp + 8]",
        "call dword ptr [{make}]",
        "push dword ptr [{info}]",
        "lea eax, [esp + 4]",
        "push eax",
        "call dword ptr [{throw}]",
        flag = sym FLAG,
        error = sym ERROR,
        make = sym MAKE_EXCEPTION,
        info = sym THROW_INFO,
        throw = sym THROW,
    )
}

/// A stub to call instead of `target` (cdecl, `args` arguments, a value in edx:eax), with the same arguments and
/// result: [`enter`], the call, [`leave`], then, if it says so, the pending error raised ([`raise_pending`]).
pub(in super::super) fn call_stub(target: usize, args: u8) -> Result<usize> {
    let size = 4 * args;
    let mut stub = Stub::new();
    stub.bytes(&[0x8D, 0x44, 0x24, 0x04, 0x50]) // lea eax,[esp+4] ; push eax
        .call(enter as extern "C" fn(usize))
        .bytes(&[0x83, 0xC4, 0x04]); // add esp,4
    for _ in 0..args {
        stub.bytes(&[0xFF, 0x74, 0x24, size]); // push dword [esp+size] (the next argument, last first)
    }
    stub.call(target)
        .bytes(&[0x83, 0xC4, size]) // add esp,size
        .bytes(&[0x52, 0x50]) // push edx ; push eax
        .bytes(&[0x8D, 0x4C, 0x24, 0x0C, 0x51]) // lea ecx,[esp+12] ; push ecx
        .call(leave as extern "C" fn(usize, u32, u32) -> bool)
        .bytes(&[0x83, 0xC4, 0x04]) // add esp,4
        .bytes(&[0x84, 0xC0, 0x58, 0x5A]) // test al,al ; pop eax ; pop edx
        .jcc(Cond::NotEqual, raise_pending as unsafe extern "C" fn())
        .bytes(&[0xC3]); // ret
    stub.exec()
}
