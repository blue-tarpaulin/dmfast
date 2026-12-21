//! `charspan`: `spantext_char()` and `nonspantext_char()` count the characters of the span from their Start, so their
//! results are right when there is non-ASCII text before or in it.
//!
//! BYOND finds the span's length in bytes from Start, then counts the characters in that many bytes from the start of
//! the string. The fix counts them from Start.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static CHARSPAN: Feature = Feature::fix(
    Hosts::SERVER,
    "charspan",
    "`spantext_char` and `nonspantext_char` count from their Start",
    Tier::Safe,
    install!(windows: windows::install, linux: linux::install),
);
