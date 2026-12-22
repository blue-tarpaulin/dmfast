//! `listleak`: a runtime error in a list proc or operator no longer leaks references to its values.
//!
//! Two causes. A builtin proc (`Insert()`, `Find()`, `vars.Add()`, ...) owns its args and releases them when it
//! returns, but an error unwinds it past that: its unwind cleanup only unlinks the record of the call. And a list
//! assignment or operator (`contents = L`, `|=`, `^=`, `&=`, `-=`) copies its right operand (or `vars`) and releases
//! the copy at its end, which an error from the special list never reaches. The fix releases them on unwinding.
//!
//! Safe: the release happens only when the error unwinds the frame that held the reference. BYOND's argument release
//! zeroes each slot, so no slot is released twice.

use crate::base::Result;
use crate::base::feature::{Ctx, Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as os;
#[cfg(windows)]
use windows as os;

pub static LISTLEAK: Feature = Feature::fix(
    Hosts::SERVER,
    "listleak",
    "a failed list proc or operator releases its values",
    Tier::Safe,
    install!(windows: install, linux: install),
)
.since(516_1648);

fn install(cx: &Ctx) -> Result<String> {
    let mut parts = cx.parts();
    parts.part(|| os::builtins(cx));
    os::operators(cx, &mut parts);
    parts.finish()
}
