//! `replacecatch`: a `try` around a `Replace()` (or `Replace_char()`, `replacetext()`...) with a proc replacement
//! catches the proc's errors (`CRASH`, `throw`, runtime errors), and the replacement stops there, as for any call.
//!
//! BYOND calls the replacement proc like a `set waitfor = 0` proc, so its search for the `try` stopped at the call
//! (the error went to `world/Error` and the replacement went on), and where it didn't (515), the replacement went on
//! with the error pending, to be raised somewhere later. While the call runs, the fix lets the search go past it
//! (`trysearch`), and raises the pending error as soon as the call returns, which BYOND's own code unwinds from as it
//! does from its errors there. A replacement proc that sleeps returns at once as before.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static REPLACECATCH: Feature = Feature::fix(
    Hosts::SERVER,
    "replacecatch",
    "a try around Replace() catches its proc's errors",
    Tier::Extended,
    install!(windows: windows::install, linux: linux::install),
);
