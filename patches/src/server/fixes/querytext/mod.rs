//! `querytext`: `/database/query`'s `New()` and `Add()` no longer crash DreamDaemon when the query text isn't text.
//!
//! With params, or with a list of the text and its params, BYOND takes the first item as the text without checking it:
//! a null, number, datum, or list there reads a string that doesn't exist, and an empty list reads whatever the stack
//! holds. The fix adds nothing in those cases, as BYOND does for a null or a datum given alone.
//!
//! Safe: a text goes on as before, and stock BYOND crashes or reads stray memory otherwise.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static QUERYTEXT: Feature = Feature::fix(
    Hosts::SERVER,
    "querytext",
    "a database query whose text isn't text doesn't crash",
    Tier::Safe,
    install!(windows: windows::install, linux: linux::install),
);

/// The type byte of a text value.
const TEXT: u8 = 6;
