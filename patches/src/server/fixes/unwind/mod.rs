//! For `listleak` and `newleak`: releases what BYOND's C++ frames hold in locals when a runtime error unwinds them.
//!
//! BYOND raises a caught error as a C++ exception, and these functions have no destructor for what they hold, so it
//! stays referenced. A hooked function runs inside a wrapper frame with an unwind handler (SEH on Windows, a DWARF
//! personality on Linux), which releases the [`Guard`]'s values only if the frame is unwound.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use crate::base::code::{self, Foreign, Stub};
use crate::base::image::Image;
use crate::base::{Result, ensure};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as os;
#[cfg(windows)]
use windows as os;

/// BYOND's releases (cdecl): a value (type, data), or an argument array (address, count), which it zeroes.
type Release = unsafe extern "C" fn(u32, u32);

static RELEASE_VALUE: Foreign<Release> = Foreign::new();
static RELEASE_ARGS: Foreign<Release> = Foreign::new();
/// The innermost [`Guard`] (DM code runs on one thread).
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// What a wrapper frame keeps: up to two (type, data) values, or one argument array.
#[repr(C)]
pub(super) struct Guard {
    prev: usize,
    release: usize,
    count: u32,
    values: [[u32; 2]; 2],
}

const GUARD: usize = size_of::<Guard>();
/// The offset of [`Guard::count`], which [`disarm`]'s stub zeroes.
const COUNT: u8 = 8;
const _: () = assert!(GUARD == 28 && std::mem::offset_of!(Guard, count) == COUNT as usize);

/// Release what a guard holds, and drop it.
///
/// # Safety
/// `g` is the innermost live guard.
unsafe fn drop_values(g: *mut Guard) {
    // SAFETY: `g` is a live guard (caller); its values are BYOND references its function holds.
    unsafe {
        let (release, count) = ((*g).release, (*g).count);
        (*g).count = 0;
        CURRENT.store((*g).prev, Relaxed);
        let release = std::mem::transmute::<usize, Release>(release);
        for [a, b] in (*g).values.into_iter().take(count as usize) {
            release(a, b);
        }
    }
}

/// A list operator's wrapper is entered: nothing held yet.
extern "C" fn enter(g: *mut Guard) {
    let prev = CURRENT.swap(g as usize, Relaxed);
    let release = RELEASE_VALUE.addr();
    // SAFETY: the wrapper's room for a guard.
    unsafe { g.write(Guard { prev, release, count: 0, values: [[0; 2]; 2] }) }
}

/// The list operator returned: it released its copies itself.
extern "C" fn leave(g: *mut Guard) {
    // SAFETY: the wrapper's guard, from `enter`.
    CURRENT.store(unsafe { (*g).prev }, Relaxed);
}

/// `new`'s wrapper is entered with its arguments, which it owns until New() takes them.
extern "C" fn enter_new(g: *mut Guard, argv: u32, argc: u32) {
    let prev = CURRENT.swap(g as usize, Relaxed);
    let release = RELEASE_ARGS.addr();
    // SAFETY: the wrapper's room for a guard. The count is a u16.
    unsafe { g.write(Guard { prev, release, count: 1, values: [[argv, argc & 0xFFFF], [0; 2]] }) }
}

/// The guard's frame is unwound by an error, or `new` returned: release what's still held. On `new`'s return that is
/// args only its "can't create this type" path leaves (they're zeroed where BYOND released them).
extern "C" fn release_held(g: *mut Guard) {
    // SAFETY: the wrapper's guard, innermost as inner wrappers are gone.
    unsafe { drop_values(g) }
}

/// A list operator copied its right operand (or vars): hold the copy, which the operator releases when it's done.
extern "C" fn record(ty: u32, data: u32) {
    // SAFETY: copies are only tracked inside the operators' wrappers, whose guard is the innermost.
    unsafe {
        let g = CURRENT.load(Relaxed) as *mut Guard;
        if !g.is_null() && ((*g).count as usize) < 2 {
            (*g).values[(*g).count as usize] = [ty, data];
            (*g).count += 1;
        }
    }
}

/// The argument release, found by its own code (`new` and the builtin procs both use it).
pub(super) fn release_args(core: &Image) -> Result<usize> {
    let at = os::release_args(core)?;
    RELEASE_ARGS.set(at);
    Ok(at)
}

/// The value release, from the argument release's loop (read as shipped: its calls may be retargeted).
pub(super) fn release_value(core: &Image) -> Result<()> {
    let at = os::release_value(core, release_args(core)?)?;
    RELEASE_VALUE.set(at);
    Ok(())
}

/// Hook `f`'s first `len` bytes to run it inside `wrapper`.
fn guard(core: &Image, f: usize, len: usize, wrapper: unsafe extern "C" fn()) -> Result<()> {
    core.untouched(&[(f, len)])?;
    let original = code::trampoline(core.bytes(f, len)?, f + len)?;
    let stub = Stub::new()
        .bytes_u32(&[0xB9], original as u32, &[]) // mov ecx,original
        .jmp(wrapper)
        .exec()?;
    core.jump(f, len, stub)
}

/// Guard a list operator at `f`, and track its copies at the `call`s to `copy` in `copies`.
pub(super) fn guard_operator(core: &Image, f: usize, len: usize, copy: usize, copies: &[usize]) -> Result<()> {
    os::COPY.set(copy);
    for &site in copies {
        core.retarget(site + 1, os::tracked_copy as os::CopyFn)?;
    }
    guard(core, f, len, os::guard_operator)
}

/// Guard BYOND's `new` at `f`, by its callers: its entry holds a relocated address, so it isn't rewritten.
pub(super) fn guard_new(core: &Image, f: usize) -> Result<()> {
    let callers = core.probe_calls_to(f)?.len();
    let stub = Stub::new()
        .bytes_u32(&[0xB9], f as u32, &[]) // mov ecx,f
        .jmp(os::guard_new as unsafe extern "C" fn())
        .exec()?;
    ensure!(core.redirect_calls(f, stub)?.len() == callers, "new: another feature has one of its callers");
    Ok(())
}

/// Before the `call` at `site`, which takes the arguments over, let the running `new`'s guard go.
pub(super) fn disarm(core: &Image, site: usize) -> Result<()> {
    let stub = Stub::new()
        .bytes(&[0x50]) // push eax
        .bytes_u32(&[0xA1], CURRENT.as_ptr() as u32, &[]) // mov eax,[CURRENT]
        .bytes(&[0x85, 0xC0, 0x74, 0x07]) // test eax,eax ; je over (no guard: nothing to let go)
        .bytes(&[0xC7, 0x40, COUNT, 0, 0, 0, 0]) // mov dword [eax+COUNT],0
        .bytes(&[0x58]) // pop eax
        .jmp(core.call_target(site)?)
        .exec()?;
    core.retarget(site + 1, stub)
}
