//! `text2asciichar`: `text2ascii_char()` returns 0 for a position past the end of the text, as `text2ascii()` does,
//! instead of the first character's code.
//!
//! BYOND walks to the position and ignores that the walk ran out of string, which leaves it at the start. The fix sends
//! the walk's result through the same test as the backward walk's (a negative position), which returns 0.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static TEXT2ASCIICHAR: Feature = Feature::fix(
    Hosts::SERVER,
    "text2asciichar",
    "`text2ascii_char` past the end returns 0",
    Tier::Safe,
    install!(windows: windows::install, linux: linux::install),
);
