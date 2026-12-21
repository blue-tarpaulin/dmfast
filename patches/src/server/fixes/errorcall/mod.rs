//! `errorcall` (forum report 2306577): after a stack overflow ("Maximum recursion level reached"), procs called from
//! `world/Error` run and return to it.
//!
//! At the recursion limit BYOND sets a count of procs to end, so that every proc on the stack ends as soon as the one
//! it called returns. It calls `world/Error` with that count still set, so `world/Error` ends too at its first proc
//! call. The fix sets the count aside for the `world/Error` call and puts it back afterwards, so the overflowed stack
//! still ends. A count set during the call (`world/Error` overflowing itself) covers the same procs and more, so the
//! larger one is kept.
//!
//! Safe: `world/Error` runs as it does for any other runtime error. 516.1667 gave it 50 levels of recursion past the
//! limit, which still stops one that recurses forever. Older builds have no such limit, so the fix isn't offered
//! there.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static ERRORCALL: Feature = Feature::fix(
    Hosts::SERVER,
    "errorcall",
    "procs called from world/Error after a stack overflow return",
    Tier::Safe,
    install!(windows: windows::install, linux: linux::install),
)
.since(516_1667);
