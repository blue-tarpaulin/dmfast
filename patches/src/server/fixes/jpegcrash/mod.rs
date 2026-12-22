//! `jpegcrash`: a CMYK JPEG, or one with a bad marker after its pixels, no longer crashes Windows DreamDaemon.
//!
//! BYOND's JPEG reader marks a read as successful once it has the image's size. A libjpeg error after that (finishing
//! a CMYK image, whose pixels it doesn't read, or parsing what follows the pixels) frees the pixels and still reports
//! success, so BYOND goes on with freed memory. The fix reports such an error as a failed read, as Linux does, unless
//! only the size was asked for: BYOND gets the size by finishing with no pixels read, which is such an error too.
//! Safe: it only changes reads that returned freed memory.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(windows)]
mod windows;

pub static JPEGCRASH: Feature = Feature::fix(
    Hosts::SERVER,
    "jpegcrash",
    "a CMYK or damaged JPEG fails to load",
    Tier::Safe,
    install!(windows: windows::install),
);
