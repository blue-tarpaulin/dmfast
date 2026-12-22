//! `jpeggray`: a grayscale JPEG icon keeps its shades of gray.
//!
//! BYOND's JPEG reader turns each one-component pixel into black (0) or white (anything else). The fix copies the
//! component to red, green, and blue instead. Safe: color JPEGs and other images take other code.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static JPEGGRAY: Feature = Feature::fix(
    Hosts::SERVER,
    "jpeggray",
    "a grayscale JPEG icon keeps its shades",
    Tier::Safe,
    install!(windows: windows::install, linux: linux::install),
);
