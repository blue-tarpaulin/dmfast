//! `textrange`: text procs given an End before the Start. The `_char` procs do what the byte procs do (`copytext_char`
//! returns "", `findtext_char` 0, and so on), and `splicetext` and `splicetext_char` swap the two, as documented.
//!
//! BYOND's `_char` procs turn the first of their two positions into a byte offset, then walk on from it to the other by
//! the difference in characters (`findlasttext_char` from End to Start). A negative difference runs on to the end of
//! the string, so that position is lost. The fix walks to it from the start of the string instead, as BYOND does when
//! the first position is the first character.
//!
//! `splicetext` raises "bad text or out of bounds" for a reversed range; the fix swaps the two offsets there. Ranges
//! that are not reversed are untouched.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static TEXTRANGE: Feature = Feature::fix(
    Hosts::SERVER,
    "textrange",
    "text procs handle an End before the Start",
    Tier::Safe,
    install!(windows: windows::install, linux: linux::install),
);
