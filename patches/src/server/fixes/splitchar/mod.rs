//! `splitchar`: `splittext_char()` with a Start or an End on non-ASCII text splits as `splittext()` does, and a regex
//! delimiter with a Start no longer crashes.
//!
//! By a regex, BYOND adds Start's offset to the string's start and then searches from Start's offset past that, so
//! matches are missed or the search reads past the string. The fix leaves the string's start as it is.
//!
//! By text or a regex, an End past the end of the string drops BYOND's check that Start comes before it, so a Start at
//! the end gives the whole text instead of an empty list. The fix takes such an End as the end of the string.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static SPLITCHAR: Feature = Feature::fix(
    Hosts::SERVER,
    "splitchar",
    "`splittext_char` takes its Start and End as `splittext` does",
    Tier::Safe,
    install!(windows: windows::install, linux: linux::install),
);
