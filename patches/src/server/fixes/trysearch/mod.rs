//! What the fixes that make a `try` catch errors share (`overloadcatch`, `callcatch`, `replacecatch`). BYOND makes
//! some calls like `set waitfor = 0` procs, and its search for the `try` that catches an error stops at such a call
//! (515's doesn't). The fixes replace the search to go past the calls kept here while they run; the error is then
//! pending when the call returns, and is raised as if the call had thrown it. Since 516.1690 BYOND's search also goes
//! past calls flagged [`THROUGH`], as BYOND's own fix flags its overload calls, which the replacement keeps doing. The
//! fixes don't set that flag: procs copy it into the frames they make, `spawn(-1)`'s too.
//!
//! The running calls are kept by stack position: a call BYOND left by unwinding is dropped as soon as a later call
//! or search sees the stack above it, so the search only goes past calls that are still running.

use crate::base::code::{self, Foreign};
use crate::base::sync::{Installed, Owned};
use crate::server::values::{ReleaseFn, Slot};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub(super) use linux::{Site, after_call, before_call, hook, movable, pass_on};
#[cfg(windows)]
pub(super) use windows::{call_stub, hook, pass_on};

/// The flag of a call BYOND's search goes past since 516.1690.
const THROUGH: u8 = 0x40;
/// A proc frame's call info and its caller's frame; the call info's flags, and the flag of a call made like
/// `set waitfor = 0`.
const CALL: usize = 0;
const CALLER: usize = 4;
const FLAGS: usize = 4;
const NO_WAIT: u8 = 0x10;

/// The replaced search: the running proc's frame (a global), where a frame keeps its innermost `try` (handler), and
/// the flags of the calls BYOND's search goes past ([`THROUGH`] since 516.1690, else 0).
#[derive(Clone, Copy)]
pub(super) struct Search {
    pub(super) running: usize,
    pub(super) try_at: usize,
    through: u8,
}

/// Set once a feature replaced the search.
static SEARCH: Installed<Search> = Installed::new();

/// A pending error: the flag a proc's end sets when its caller is to catch its error, and BYOND's release of values.
struct Pending {
    flag: usize,
    release: Foreign<ReleaseFn>,
}

static PENDING: Installed<Pending> = Installed::new();

/// The calls the replaced search goes past, innermost last: the calling proc's frame and the stack position of the
/// call. Set only when the search is replaced (not on 515).
static CALLS: Owned<Vec<(usize, usize)>> = Owned::new();

/// Drop the calls BYOND left by unwinding: those below `sp`, a stack position deeper than every running call.
fn drop_left(calls: &mut Vec<(usize, usize)>, sp: usize) {
    while calls.last().is_some_and(|&(_, at)| at <= sp) {
        calls.pop();
    }
}

/// A call the search is to go past is about to be made, at stack position `sp`.
extern "C" fn enter(sp: usize) {
    let Some(calls) = CALLS.get() else { return };
    drop_left(calls, sp);
    // SAFETY: the running proc's frame global, found at install.
    calls.push((unsafe { code::read::<usize>(SEARCH.get().running) }, sp));
}

/// The call at `sp` returned.
extern "C" fn pop(sp: usize) {
    let Some(calls) = CALLS.get() else { return };
    drop_left(calls, sp - 1);
    if calls.last().is_some_and(|&(_, at)| at == sp) {
        calls.pop();
    }
}

/// The call at `sp` returned `(ty, data)`. Whether its proc ended with an error that its caller's `try` is to catch;
/// if so the result is released, for the call to pass the error on instead of using it.
extern "C" fn leave(sp: usize, ty: u32, data: u32) -> bool {
    pop(sp);
    let pending = PENDING.get();
    // SAFETY: the flag global, found at install; BYOND's release of the value the call returned. The flag is off
    // while the release runs, so a proc it runs (a `Del()`) doesn't take the error as its own.
    unsafe {
        if code::read::<u8>(pending.flag) == 0 {
            return false;
        }
        code::write::<u8>(pending.flag, 0);
        let mut value: Slot = [ty, data];
        pending.release.get()(&mut value, 1);
        code::write::<u8>(pending.flag, 1);
    }
    true
}

/// BYOND's search for the `try` that catches an error raised in `frame`: the innermost handler of `frame`'s callers
/// (0: none), stopping at a `waitfor = 0` call BYOND stops at unless it is a running call of the caller kept here.
extern "C" fn find_try_from(frame: usize) -> usize {
    let search = SEARCH.get();
    let here = 0u8;
    let calls = CALLS.get().map(|calls| {
        drop_left(calls, &here as *const u8 as usize);
        &calls[..]
    });
    let mut calls = calls.unwrap_or(&[]);
    let mut frame = frame;
    // SAFETY: BYOND's frames: each caller is live while the frames it called run.
    unsafe {
        loop {
            let caller = code::read::<usize>(frame + CALLER);
            if caller == 0 {
                return 0;
            }
            let flags = code::read::<u8>(code::read::<usize>(frame + CALL) + FLAGS);
            if flags & NO_WAIT != 0 && flags & search.through == 0 {
                match calls.split_last() {
                    Some((&(by, _), rest)) if by == caller => calls = rest,
                    _ => return 0,
                }
            }
            frame = caller;
            let handler = code::read::<usize>(frame + search.try_at);
            if handler != 0 {
                return handler;
            }
        }
    }
}

/// [`find_try_from`] the running proc.
extern "C" fn find_try() -> usize {
    // SAFETY: the running proc's frame global, found at install.
    find_try_from(unsafe { code::read::<usize>(SEARCH.get().running) })
}
