//! `dirremove` (forum report 109218): removing `null`, a number, or `""` from a savefile's `dir` removes nothing,
//! instead of everything in the current directory (at `/`, the whole savefile).
//!
//! `dir -=` and `Remove()` pass BYOND's remove by path the value's text, or none for a value that isn't text, and its
//! path lookup reads an empty path as the current directory, which the remove then deletes. The fix wraps that lookup:
//! an empty name finds only the current directory's entry of exactly that name (`dir[i] = ""` and `dir[i] = null`
//! make one), or nothing. Safe: other names are looked up as before, and the remove's own checks (a read-only
//! savefile, say) still come first.

use crate::base::code::{Foreign, live_u32, read};
use crate::base::feature::{Feature, Hosts, Tier, install};
use crate::base::sync::Installed;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static DIRREMOVE: Feature = Feature::fix(
    Hosts::SERVER,
    "dirremove",
    "removing `null`, a number, or `\"\"` from a savefile's `dir` removes nothing",
    Tier::Safe,
    install!(windows: windows::install, linux: linux::install),
);

/// The string id of a value that isn't text.
const NO_TEXT: u32 = 0xFFFF;

/// BYOND's path lookup: (the path, the savefile) to the node, or 0.
#[cfg(windows)]
type Lookup = unsafe extern "thiscall" fn(usize, usize) -> usize;
#[cfg(target_os = "linux")]
type Lookup = unsafe extern "C" fn(usize, usize) -> usize;

struct Found {
    lookup: Foreign<Lookup>,
    /// A string id's entry, whose first field is the text.
    string: Foreign<unsafe extern "C" fn(u32) -> *const *const u8>,
}

static FOUND: Installed<Found> = Installed::new();

/// The remove's lookup, given also the name it removes.
unsafe extern "C" fn find(path: usize, savefile: usize, name: u32) -> usize {
    let found = FOUND.get();
    // SAFETY: BYOND's string lookup, on an id it gave the remove; then the savefile the remove is about to look in,
    // whose current directory it has loaded, or BYOND's lookup with its own arguments.
    unsafe {
        if name == NO_TEXT || **found.string.get()(name) == 0 {
            entry(savefile, name)
        } else {
            found.lookup.get()(path, savefile)
        }
    }
}

/// The last entry named `name` in the current directory, or 0.
///
/// # Safety
/// `savefile` is BYOND's open savefile, with its current directory loaded.
unsafe fn entry(savefile: usize, name: u32) -> usize {
    let mut found = 0;
    // SAFETY: the current directory and its list of entries, walked as BYOND walks them for `dir[i]`.
    unsafe {
        let dir = live_u32(savefile + 8) as usize;
        if dir == 0 {
            return 0;
        }
        let mut link = live_u32(dir + 0x40) as usize;
        while link != 0 {
            let node = live_u32(link + 0x20) as usize;
            if read::<u8>(node + 0x38) & 1 == 0 && live_u32(node + 0x28) == name {
                found = node;
            }
            link = live_u32(link + 0x0C) as usize;
        }
    }
    found
}
