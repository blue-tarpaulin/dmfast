//! `newleak`: a `new` that fails (a null or wrong type, a bad turf location) no longer leaks references to its args.
//!
//! BYOND's `new` owns its args and releases them when it returns, or hands them to New(). An error raised before that
//! unwinds it past the release, and its "can't create this type" path returns without releasing them even when no
//! `try` catches the error. The fix releases them on both.
//!
//! Safe: nothing is released once New() (or an alist's construction) has the args, and BYOND's argument release
//! zeroes each slot, so those it released itself are skipped.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static NEWLEAK: Feature = Feature::fix(
    Hosts::SERVER,
    "newleak",
    "a failed new releases its args",
    Tier::Safe,
    install!(windows: windows::install, linux: linux::install),
)
.since(516_1648);
