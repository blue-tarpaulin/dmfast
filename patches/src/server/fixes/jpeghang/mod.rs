//! `jpeghang`: a damaged JPEG no longer hangs Windows DreamDaemon.
//!
//! The libjpeg that BYOND ships for Windows shows each warning, such as "Premature end of JPEG file" for a truncated
//! file, in a message box, which stops DreamDaemon until someone clicks it away. BYOND replaces libjpeg's error
//! handler, but not that one. The fix prints the warning to stderr instead, as libjpeg on Linux does. Safe: only what
//! happens to the message changes.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(windows)]
mod windows;

pub static JPEGHANG: Feature = Feature::fix(
    Hosts::SERVER,
    "jpeghang",
    "a damaged JPEG doesn't stop DreamDaemon with a message box",
    Tier::Safe,
    install!(windows: windows::install),
);
