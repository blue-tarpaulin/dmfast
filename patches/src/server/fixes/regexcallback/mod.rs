//! `regexcallback`: a `/regex` can be searched, changed, or deleted inside its own `Replace()` callback.
//!
//! BYOND keeps a search's match positions, and the text's encoding, in the compiled pattern that the `/regex` owns,
//! and `Replace()` reads them again after each callback. A search inside the callback overwrites them (lost or wrong
//! replacements, or a crash), and `New()` or `del` frees the pattern (a crash). Before its first callback, the fix
//! gives a `Replace()` its own copy of the compiled pattern, which it keeps to the end. A deleted `/regex` is also no
//! longer passed as the later callbacks' `src`.
//!
//! Safe: the copy holds what the pattern held, and only its `Replace()` sees it. It lives until a later `Replace()`
//! with a callback starts no deeper in the stack, so its own has returned or unwound by then.

use crate::base::Result;
use crate::base::code::Foreign;
use crate::base::feature::{Ctx, Feature, Hosts, Tier, install};
use crate::base::sync::{Installed, Owned};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static REGEXCALLBACK: Feature = Feature::fix(
    Hosts::SERVER,
    "regexcallback",
    "a /regex can be used inside its own Replace() callback",
    Tier::Safe,
    install!(windows: windows::install, linux: linux::install),
);

/// Offsets in a compiled pattern: the text its matches must hold (a pointer into the pattern, or null), and the size of
/// the whole pattern in bytes.
const MUST: usize = 0x54;
const SIZE: usize = 0x5C;

/// The disp32 of the callback's `src` (id, then type) in the pushes of its call, from the start of the call's pattern.
const ID: usize = 11;
const TYPE: usize = 17;

/// byondapi's `Byond_TestRef`: whether a value's object still exists; if not, the value becomes null.
type TestRef = unsafe extern "C" fn(*mut [u32; 2]) -> u8;

static TEST_REF: Installed<Foreign<TestRef>> = Installed::new();

/// A compiled pattern's copy, and the frame of the `Replace()` it was made for.
type Pattern = (usize, Box<[u32]>);

static COPIES: Owned<Vec<Pattern>> = Owned::new();

fn prepare(cx: &Ctx) -> Result<()> {
    let test_ref = cx.core().export(c"Byond_TestRef")?;
    TEST_REF.commit(cx, Foreign::at(test_ref));
    COPIES.set(Vec::new())
}

/// A `Replace()` is about to call its callback. `re` is the pattern it searches with, `frame` its frame pointer, and
/// `ty` and `id` the `/regex` it passes as the callback's `src`. Returns the pattern it goes on with.
///
/// # Safety
/// As the patched code calls it: `re` is a compiled pattern, and `ty` and `id` are that `Replace()`'s locals.
unsafe extern "C" fn before_callback(re: *const u32, frame: usize, ty: *mut u32, id: *mut u32) -> *const u32 {
    // SAFETY: the caller's locals; BYOND's check of a value, on the thread running DM code.
    unsafe {
        let mut src = [*ty, *id];
        if TEST_REF.get().get()(&mut src) == 0 {
            (*ty, *id) = (0, 0);
        }
    }
    let Some(copies) = COPIES.get() else { return re };
    if copies.iter().any(|(_, copy)| copy.as_ptr() == re) {
        return re;
    }
    // This `Replace()` has no copy yet: one made at its frame or deeper in the stack belongs to a finished one.
    copies.retain(|&(at, _)| at > frame);
    // SAFETY: a compiled pattern is one allocation of the size it records; `MUST` is null or points into it.
    let copy = unsafe {
        let size = *re.byte_add(SIZE) as usize;
        let mut copy = vec![0u32; size.div_ceil(4)].into_boxed_slice();
        std::ptr::copy_nonoverlapping(re.cast::<u8>(), copy.as_mut_ptr().cast::<u8>(), size);
        let must = copy[MUST / 4];
        if must != 0 {
            copy[MUST / 4] = must.wrapping_sub(re as u32).wrapping_add(copy.as_ptr() as u32);
        }
        copy
    };
    let ptr = copy.as_ptr();
    copies.push((frame, copy));
    ptr
}
