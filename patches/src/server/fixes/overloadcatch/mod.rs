//! `overloadcatch` (forum report 2992875): an error in an operator overload (`CRASH`, `throw`, a runtime error) is
//! caught by a `try` around the operator, instead of going to `world/Error` while the operator's statement goes on
//! with a null result.
//!
//! BYOND calls overloads like `set waitfor = 0` procs, and its search for the `try` that catches an error stops at
//! such a call. While an overload call runs, the fix lets the search go on past it to the caller (`trysearch`): the
//! overload's proc then ends as any proc does whose caller catches its error, and once the call returns the error is
//! raised as if the call had thrown it, so the code around every call unwinds as it does for BYOND's own errors there.
//! `"[A]"` (`operator""`) keeps BYOND's behavior, as in BYOND's own fix (516.1690).
//!
//! Overloads that sleep return to their caller at once as before, and an error with no `try` past the call still goes
//! to `world/Error`.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static OVERLOADCATCH: Feature = Feature::fix(
    Hosts::SERVER,
    "overloadcatch",
    "a try around an operator catches its overload's errors",
    Tier::Extended,
    install!(windows: windows::install, linux: linux::install),
)
.fixed_in(516_1690, "https://www.byond.com/forum/post/2992875");
