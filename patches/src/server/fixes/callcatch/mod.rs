//! `callcatch`: a `try` around `call(obj, /type/proc/path)(args)` catches the called proc's errors (`CRASH`, `throw`,
//! runtime errors), as it does for the other forms of `call()` and for direct calls.
//!
//! BYOND makes that call like a `set waitfor = 0` proc's, so the caller goes on once the proc sleeps, and its search
//! for the `try` also stopped at it before the proc slept. While the call runs, the fix lets the search go past it
//! (`trysearch`). Sleeping is unchanged: once the proc has slept, its errors go to `world/Error` as before. 515's
//! search goes past such calls already.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static CALLCATCH: Feature = Feature::fix(
    Hosts::SERVER,
    "callcatch",
    "a try around call(obj, path)() catches the proc's errors",
    Tier::Extended,
    install!(windows: windows::install, linux: linux::install),
)
.since(516_1648);
