//! `seenclear`: SendMaps clears each client's "seen this scan" flag by sweeping the record tree's pool in memory order
//! instead of walking its id-ordered list. Both platforms also answer `ClientTree_AnyUnseen` with a pool scan.
//!
//! The pool's in-use slots are exactly the list's nodes: each tree allocates its nodes from its own pool and links every
//! one into the list at once. A free slot's word at [`COLOUR`] is FFFFh (set by the node constructor and free); an
//! allocated node holds its red-black colour, 0 or 1. `DMFAST_VERIFY=1` compares these scans with BYOND's list walks.
//!
//! Dependency guards (`deps`): the pool's allocator (its callers) and its frees.

use crate::base::code::{read, write};
use crate::base::driver::verify;
use crate::base::feature::{Feature, Hosts, install};
use crate::server::layout::{RECORD_FLAGS, SEEN};

#[cfg(target_os = "linux")]
mod linux;
mod verify;
#[cfg(windows)]
mod windows;

pub static SEENCLEAR: Feature = Feature::perf(
    Hosts::SERVER,
    "seenclear",
    "SendMaps seen-record scans",
    install!(windows: windows::install, linux: linux::install),
)
.stats(print_stats);

/// Node size, as the allocator's `imul 5Ch` (checked at install).
const NODE: usize = 0x5C;
/// Tree header: the first node in id order, the chunk count, the chunk array ({first slot, live nodes} each), and the
/// slots per chunk.
const FIRST: usize = 0x04;
const NCHUNKS: usize = 0x14;
const CHUNKS: usize = 0x18;
const SLOTS: usize = 0x20;
/// Node: the next in id order, and the red-black colour ([`FREE`]: a free slot).
const NEXT: usize = 0x0C;
const COLOUR: usize = 0x18;
const FREE: u16 = 0xFFFF;

/// Calls `f(slot, in use)` on each slot of the chunks with live nodes; unless `all`, a chunk stops after its last live
/// node.
///
/// # Safety
/// `tree` is a live record tree.
#[inline(always)]
unsafe fn each_slot(tree: usize, all: bool, mut f: impl FnMut(usize, bool)) {
    // SAFETY: a live tree (caller): `NCHUNKS` chunks of `SLOTS` nodes each.
    unsafe {
        let (chunks, slots) = (read::<u32>(tree + CHUNKS) as usize, read::<u32>(tree + SLOTS));
        for c in 0..read::<u32>(tree + NCHUNKS) as usize {
            let (mut node, mut live) = (read::<u32>(chunks + 8 * c) as usize, read::<u32>(chunks + 8 * c + 4));
            if live == 0 || node == 0 {
                continue;
            }
            for _ in 0..slots {
                let used = read::<u16>(node + COLOUR) != FREE;
                f(node, used);
                if used && !all {
                    live -= 1;
                    if live == 0 {
                        break;
                    }
                }
                node += NODE;
            }
        }
    }
}

/// Clears the seen flag on every in-use node of the tree's pool.
///
/// # Safety
/// `tree` is a live record tree.
#[inline(always)]
unsafe fn sweep(tree: usize) {
    // SAFETY: a live tree (caller).
    unsafe {
        each_slot(tree, false, |node, used| {
            if used {
                write(node + RECORD_FLAGS, read::<u16>(node + RECORD_FLAGS) & !SEEN);
            }
        })
    }
}
#[cfg(any(target_os = "linux", windows))]
/// Whether any in-use record lacks `SEEN`, scanning the pool's slots in memory order.
///
/// # Safety
/// `tree` is a live client record tree; only its owner uses it during the scan.
#[inline(always)]
unsafe fn any_unseen_in_pool(tree: usize) -> bool {
    // SAFETY: a live tree (caller): its chunks contain `SLOTS` nodes each.
    unsafe {
        let (chunks, slots) = (read::<usize>(tree + CHUNKS), read::<u32>(tree + SLOTS));
        for c in 0..read::<u32>(tree + NCHUNKS) as usize {
            let (mut node, mut live) = (read::<u32>(chunks + 8 * c) as usize, read::<u32>(chunks + 8 * c + 4));
            if live == 0 || node == 0 {
                continue;
            }
            for _ in 0..slots {
                if read::<u16>(node + COLOUR) != FREE {
                    live -= 1;
                    if read::<u16>(node + RECORD_FLAGS) & SEEN == 0 {
                        return true;
                    }
                    if live == 0 {
                        break;
                    }
                }
                node += NODE;
            }
        }
    }
    false
}

/// Replaces BYOND's clear (cdecl `tree`); returns 0, as the original leaves eax.
///
/// # Safety
/// `tree` is a live client record tree; only its owner's thread uses it during the call.
unsafe extern "C" fn clear_seen(tree: usize) -> u32 {
    // SAFETY: a live tree only this thread uses (caller).
    unsafe {
        if verify() {
            verify::clear(tree);
        } else {
            sweep(tree);
        }
    }
    0
}
#[cfg(any(target_os = "linux", windows))]
/// The `AnyUnseen` replacement; verify the pool scan against BYOND's list walk when requested.
///
/// # Safety
/// `tree` is a live client record tree; only its owner uses it during the scan.
pub(super) unsafe fn any_unseen(tree: usize) -> u32 {
    // SAFETY: the caller passes BYOND's live client record tree.
    unsafe { if verify() { verify::check_unseen(tree) } else { u32::from(any_unseen_in_pool(tree)) } }
}

fn print_stats() {
    if verify() {
        eprintln!("dmfast: seenclear verified={} mismatches={}", verify::CALLS, verify::MISMATCHES);
        #[cfg(any(target_os = "linux", windows))]
        eprintln!("dmfast: unseen checked={} mismatches={}", verify::UNSEEN_CALLS, verify::UNSEEN_MISMATCHES);
    }
}
#[cfg(all(test, target_pointer_width = "32"))]
mod tests {
    use super::*;

    fn put_u16(bytes: &mut [u8], at: usize, value: u16) {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn put_u32(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn pool_scan_matches_list_walk_and_ignores_free_slots() {
        let mut memory = vec![0; 0x400];
        let base = memory.as_mut_ptr() as usize;
        let chunk = 0x100;
        let nodes = 0x200;
        let address = |offset: usize| (base + offset) as u32;

        put_u32(&mut memory, NCHUNKS, 1);
        put_u32(&mut memory, CHUNKS, address(chunk));
        put_u32(&mut memory, SLOTS, 3);
        put_u32(&mut memory, FIRST, address(nodes));
        put_u32(&mut memory, chunk, address(nodes));
        put_u32(&mut memory, chunk + 4, 2);
        for i in 0..2 {
            let node = nodes + i * NODE;
            put_u16(&mut memory, node + COLOUR, i as u16);
            put_u16(&mut memory, node + RECORD_FLAGS, SEEN);
        }
        put_u32(&mut memory, nodes + NEXT, address(nodes + NODE));
        put_u32(&mut memory, nodes + NODE + NEXT, 0);
        put_u16(&mut memory, nodes + 2 * NODE + COLOUR, FREE);

        // SAFETY: the bytes above construct a live 32-bit record tree and pool.
        unsafe {
            assert_eq!(verify::check_unseen(base), 0);
            put_u16(&mut memory, nodes + NODE + RECORD_FLAGS, 0);
            assert_eq!(verify::check_unseen(base), 1);
        }
    }
}
