//! `alistxor`: `^` and `^=` on two alists no longer corrupt memory, which showed as wrong results, values or datums
//! lost elsewhere in the world, and crashes.
//!
//! For a key only the right alist has, BYOND's symmetric difference inserts a tree node into the left one, whose
//! value is uninitialized memory, and then assigns the value to it, which releases the "old value": whatever those
//! bytes name, so something else loses a reference. The other alist operators write a new node's value directly. The
//! fix nulls the node's value before that assignment, which makes its release a no-op; it's the only assignment to
//! a node just inserted, and everything else it does is unchanged.

use crate::base::code::Foreign;
use crate::base::feature::{Ctx, Feature, Hosts, Tier, install};
use crate::base::{Result, bail};
use crate::server::values::Slot;

pub static ALISTXOR: Feature = Feature::fix(
    Hosts::SERVER,
    "alistxor",
    "`^` and `^=` on alists don't corrupt memory",
    Tier::Safe,
    install!(windows: install, linux: install),
);

/// The key only the right alist has (esi its node): insert it into the left one ; incref the key ; assign the value
/// to the new node.
#[cfg(windows)]
const INSERT: &str = "FF 76 04 FF 36 53 E8 ?? ?? ?? ?? 8B F8 83 C4 0C 85 FF 74 ?? FF 76 04 FF 36 E8 ?? ?? ?? ?? FF 76 \
                      0C 8D 47 08 FF 76 08 50 E8";
/// The same with the node in ebx.
#[cfg(target_os = "linux")]
const INSERT: &str = "83 EC 04 FF 73 04 FF 33 57 E8 ?? ?? ?? ?? 83 C4 10 89 C6 85 C0 0F 84 ?? ?? ?? ?? 83 EC 08 FF 73 \
                      04 83 C6 08 FF 33 E8 ?? ?? ?? ?? 83 C4 0C FF 73 0C FF 73 08 56 E8";
/// The `call` of IncRef, which `argload` retargets on Linux, and the assignment's.
#[cfg(windows)]
const INCREF_CALL: usize = 25;
#[cfg(target_os = "linux")]
const INCREF_CALL: usize = 38;
#[cfg(windows)]
const ASSIGN_CALL: usize = 40;
#[cfg(target_os = "linux")]
const ASSIGN_CALL: usize = 53;

/// BYOND's assignment of a value to a slot (cdecl): the value gains a reference, the slot's old one loses it.
static ASSIGN: Foreign<unsafe extern "C" fn(*mut Slot, u32, u32)> = Foreign::new();

/// [`ASSIGN`] to a new node's value, which holds no value yet.
unsafe extern "C" fn assign_new(value: *mut Slot, ty: u32, data: u32) {
    // SAFETY: the value of the node BYOND just inserted, passed to its assignment.
    unsafe {
        value.write([0, 0]);
        ASSIGN.get()(value, ty, data);
    }
}

fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let found = core.probe_all(INSERT)?;
    let [insert] = found.as_slice()[..] else { bail!("alist symmetric difference: insert: {} matches", found.len()) };
    // All but IncRef's target, which `argload` may have rewritten.
    core.rely(insert, INCREF_CALL + 1)?;
    core.rely(insert + INCREF_CALL + 5, ASSIGN_CALL - INCREF_CALL - 5)?;
    let call = insert + ASSIGN_CALL;
    ASSIGN.set(core.call_target(call)?);
    core.retarget(call + 1, assign_new as unsafe extern "C" fn(*mut Slot, u32, u32))?;
    Ok(core.report(&[call]))
}
