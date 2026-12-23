//! `call_ext()` implementation for the combined `callleak` fix: `arglist()` no longer leaks a reference to every arg.
//!
//! Both call_ext() opcodes that take an `arglist()` copy the list's items into a buffer, referencing each, but the
//! buffer's cleanup does nothing, so every item stays referenced for good. A long list's allocated block is leaked too.
//! The cleanup releases the items and frees the block. An opcode whose cleanup BYOND already makes release everything
//! is left alone (516.1693 does for `call_ext(lib, fn)`, not for a `load_ext()` handle): releasing twice would be a bug.
//!
//! Safe: the cleanup runs when the call is done with the buffer, and the items were referenced for it alone.

use crate::base::code::{self, Foreign};
use crate::base::feature::Ctx;
use crate::base::image::Image;
use crate::base::sync::Installed;
use crate::base::{Result, ensure};
use crate::server::values::{self, ReleaseFn, Slot};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as os;

type AllocFn = unsafe extern "C" fn(usize, u32) -> usize;

struct Found {
    alloc: Foreign<AllocFn>,
    release: Foreign<ReleaseFn>,
    free: Foreign<unsafe extern "C" fn(usize)>,
    used: usize,
    block: usize,
}

static FOUND: Installed<Found> = Installed::new();

extern "C" fn alloc(buffer: usize, count: u32) -> usize {
    let f = FOUND.get();
    // SAFETY: BYOND's allocation for its buffer; the inline slot is the buffer's own.
    unsafe {
        let at = f.alloc.get()(buffer, count);
        if code::read::<u32>(buffer + f.block) != 0 {
            code::write::<Slot>(buffer, [at as u32, count]);
        }
        at
    }
}

extern "C" fn cleanup(buffer: usize) {
    let f = FOUND.get();
    // SAFETY: the opcode's buffer once the call is done; its items are the values [`alloc`] noted, or the inline ones.
    unsafe {
        if code::read::<u32>(buffer + f.block) != 0 {
            let [at, count] = code::read::<Slot>(buffer);
            f.release.get()(at as usize as *mut Slot, count);
            f.free.get()(at as usize);
            code::write::<u32>(buffer + f.block, 0);
        } else {
            f.release.get()(buffer as *mut Slot, code::read::<u32>(buffer + f.used));
        }
        code::write::<u32>(buffer + f.used, 0);
    }
}

fn shipped_u32(core: &Image, at: usize) -> Result<u32> {
    let b = core.haystack(at, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn shipped_target(core: &Image, call: usize) -> Result<usize> {
    Ok((call + 5).wrapping_add(shipped_u32(core, call + 1)? as i32 as usize))
}

/// How far after an allocation its opcode's cleanup is.
const REACH: usize = 0x400;
/// How much of a function to look into for its call to the release.
const BODY: usize = 0x30;

/// An opcode's call to the buffer allocation, and the frame slot of the buffer it passes.
struct Alloc {
    call: usize,
    buffer: u32,
}

/// A call to the buffer cleanup: the pattern's start, its length, the `call`, and the frame slot of the buffer.
struct Cleanup {
    at: usize,
    len: usize,
    call: usize,
    target: usize,
    buffer: u32,
}

fn allocs(core: &Image, f: usize) -> Result<Vec<Alloc>> {
    let back = os::ALLOC_CALL.split(' ').count() - 1;
    let mut found = Vec::new();
    for &at in core.probe_calls_to(f)?.iter() {
        if core.is_at(at - back, os::ALLOC_CALL)? {
            found.push(Alloc { call: at, buffer: core.u32_at(at - back + 2)? });
        }
    }
    ensure!(!found.is_empty(), "call_ext(arglist()): no buffer allocation");
    Ok(found)
}

/// Every call to the cleanup that BYOND leaves empty, where the pattern's buffer is one an allocation passes.
fn cleanups(core: &Image, allocs: &[Alloc]) -> Result<Vec<Cleanup>> {
    let mut found = Vec::new();
    for pat in os::CLEANUP {
        let len = pat.split(' ').count();
        for &at in core.probe_all(pat)?.iter() {
            let buffer = shipped_u32(core, at + 2)?;
            if !allocs.iter().any(|a| a.buffer == buffer) {
                continue;
            }
            let call = at + len - 1;
            let target = shipped_target(core, call)?;
            if core.haystack(target, 3).is_ok_and(os::is_ret) {
                found.push(Cleanup { at, len, call, target, buffer });
            }
        }
    }
    found.sort_unstable_by_key(|c| c.at);
    let target = allocs
        .iter()
        .find_map(|a| found.iter().find(|c| c.at > a.call && c.at < a.call + REACH))
        .map(|c| c.target)
        .ok_or("call_ext(arglist()): no buffer cleanup after the allocation")?;
    found.retain(|c| c.target == target);
    Ok(found)
}

/// Whether BYOND itself releases the buffer's items when it gets to the cleanup at `at`: the call before it, which
/// the cleanup follows right away, is to a function that calls the release (and frees the block), not to the release
/// itself. (An unrelocated call, which targets its own operand, is no function.)
fn cleaned(core: &Image, at: usize, release: usize) -> Result<bool> {
    let Some(call) = os::before(core, at)? else {
        return Ok(false);
    };
    let target = core.call_target(call)?;
    let own = target != release
        && !(target..target + BODY).contains(&call)
        && core.calls_in(target, BODY, release).is_ok_and(|calls| !calls.is_empty());
    Ok(own)
}

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let release = values::release(cx)?;
    let f = core.find_unique(os::ALLOC, "call_ext(arglist()) buffer allocation")?;
    let free = os::free(core, f)?;
    let allocs = allocs(core, f)?;
    let cleanups = cleanups(core, &allocs)?;
    // The opcodes whose cleanup BYOND leaves empty: those that pass a buffer something cleans up (not another caller
    // of the allocation) and whose own code, right after the allocation, doesn't get to a cleanup BYOND made work.
    let mut opcodes = 0;
    let mut hooked = Vec::new();
    for a in allocs.iter().filter(|a| cleanups.iter().any(|c| c.buffer == a.buffer)) {
        opcodes += 1;
        let next = cleanups.iter().find(|c| c.at > a.call && c.at < a.call + REACH);
        if !next.map_or(Ok(false), |c| cleaned(core, c.at, release))? {
            hooked.push(a);
        }
    }
    ensure!((1..=2).contains(&opcodes), "call_ext(arglist()): {opcodes} buffer allocations");
    ensure!(!hooked.is_empty(), "call_ext(arglist()): BYOND releases the buffers itself");
    let mut open = Vec::new();
    for c in cleanups.iter().filter(|c| hooked.iter().any(|a| a.buffer == c.buffer)) {
        if !cleaned(core, c.at, release)? {
            core.rely(c.at, c.len + 4)?;
            core.rely(c.target, 1)?;
            open.push(c.call);
        }
    }
    let calls: Vec<usize> = hooked.iter().map(|a| a.call).collect();
    FOUND.commit(
        cx,
        Found {
            alloc: Foreign::at(f),
            release: Foreign::at(release),
            free,
            used: usize::from(core.u8_at(f + os::USED)?),
            block: usize::from(core.u8_at(f + os::BLOCK)?),
        },
    );
    for &at in &calls {
        core.retarget(at + 1, alloc as extern "C" fn(usize, u32) -> usize)?;
    }
    for &at in &open {
        core.retarget(at + 1, cleanup as extern "C" fn(usize))?;
    }
    Ok(core.report(&[calls, open].concat()))
}
