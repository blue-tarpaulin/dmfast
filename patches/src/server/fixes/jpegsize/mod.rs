//! `jpegsize` (forum report 2396931): on Linux, `Width()` and `Height()` of a JPEG icon are its size, not 0.
//!
//! BYOND's JPEG reader gets an image's size by reading the header and starting the decompression without asking for
//! pixels, then finishes the decompression anyway. libjpeg treats finishing with no rows read as an error, so the
//! read fails and the size is lost. The fix skips the finish when only the size was asked for and the image is one
//! the reader decodes (gray or three colors), leaving the cleanup to the destroy that follows. Safe: libjpeg allows
//! destroying a decompression at any point, reading the pixels is untouched, and other images (CMYK) still give no
//! size, as their pixels can't be read. Windows gets the size right.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;

pub static JPEGSIZE: Feature = Feature::fix(
    Hosts::SERVER,
    "jpegsize",
    "a JPEG icon's Width() and Height()",
    Tier::Safe,
    install!(linux: linux::install),
);
