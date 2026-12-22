//! For `listleak`: releases what BYOND's C++ frames hold in locals when a runtime error unwinds them.
//!
//! BYOND raises a caught error as a C++ exception, and these functions have no destructor for what they hold, so it
//! stays referenced. A hooked function runs inside a wrapper frame with an unwind handler (SEH on Windows, a DWARF
//! personality on Linux), which releases the [`Guard`]'s values only if the frame is unwound.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use crate::base::Result;
use crate::base::code::{self, Foreign, Stub};
use crate::base::image::Image;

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
/// The innermost [`Guard`] (DM code runs on one thread).
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// What a wrapper frame keeps: up to two (type, data) values.
#[repr(C)]
pub(super) struct Guard {
    prev: usize,
    release: usize,
    count: u32,
    values: [[u32; 2]; 2],
}

const GUARD: usize = size_of::<Guard>();
const _: () = assert!(GUARD == 28);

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

/// The guard's frame is unwound by an error: release what's still held.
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

/// The argument release, found by its own code.
pub(super) fn release_args(core: &Image) -> Result<usize> {
    os::release_args(core)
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
