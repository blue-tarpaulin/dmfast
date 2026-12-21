//! `importfile`: on Linux, `savefile.ImportText()` of a file no longer crashes DreamDaemon (516.1690 and later).
//!
//! ImportText reads a file with the compiler's parser, which from 516.1690 resolves each file's real path through the
//! compiler's cache of directory listings. DreamDaemon has no compiler, so the cache it passes is a field of a null
//! pointer, and the lookup reads it. The fix passes "no cache" then, as BYOND's other callers without one do: the
//! same path is resolved, without the cache. Safe: in a compile the cache is passed on as before.
//!
//! Linux only: the Windows resolver never reads the cache.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;

pub static IMPORTFILE: Feature = Feature::fix(
    Hosts::SERVER,
    "importfile",
    "`savefile.ImportText()` of a file doesn't crash DreamDaemon",
    Tier::Safe,
    install!(linux: linux::install),
);
