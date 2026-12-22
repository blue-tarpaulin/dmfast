//! `spawncatch`: an error in a `spawn()` block goes to `world/Error` like any spawned code's, not into a `try` around
//! the `spawn()`.
//!
//! BYOND copies the running proc's frame for the spawned code, its `try` blocks too, though the spawned code runs on its
//! own, past the point the `try` covers. An error there ran the `catch` and the rest of the proc a second time, in the
//! spawned thread: a `try` around `spawn()` in a loop doubled the work each iteration until DreamDaemon ran out of
//! memory. The fix copies the frame without its `try` blocks; a `try` inside the spawn block catches as before.
//!
//! Not on 515, whose search goes on past `spawn(-1)`'s new frame to the spawner, so without its own `try` the block's
//! error would reach the spawner's, where `spawn` doesn't expect it.

use crate::base::code::{self, Foreign};
use crate::base::feature::{Feature, Hosts, Tier, install};
use crate::base::sync::Installed;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static SPAWNCATCH: Feature = Feature::fix(
    Hosts::SERVER,
    "spawncatch",
    "a spawn() block's errors don't run a try around the spawn()",
    Tier::Safe,
    install!(windows: windows::install, linux: linux::install),
)
.since(516_1648);

/// Where a frame keeps its innermost `try`.
static TRY_AT: Installed<usize> = Installed::new();

/// BYOND's copy of the running frame for a new thread (cdecl here: the frame; returns the thread).
static COPY: Foreign<unsafe extern "C" fn(usize) -> usize> = Foreign::new();

/// [`COPY`] of `frame` as if it had no `try`.
extern "C" fn copy_without_try(frame: usize) -> usize {
    let slot = frame + *TRY_AT.get();
    // SAFETY: the running proc's frame, its `try` slot found at install; BYOND's frame copy, which only reads it.
    unsafe {
        let handler = code::read::<usize>(slot);
        code::write::<usize>(slot, 0);
        let thread = COPY.get()(frame);
        code::write::<usize>(slot, handler);
        thread
    }
}
