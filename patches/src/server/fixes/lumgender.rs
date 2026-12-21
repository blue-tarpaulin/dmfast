//! `lumgender` (forum report 2769964): a type whose compiled `luminosity` is 8 or more keeps its `gender`.
//!
//! An atom's appearance keeps the full `luminosity` in a byte of its own, which reading the var and `view()` go by,
//! and a copy limited to 0..7 in three flag bits just below the gender's. Writing the var limits the copy, but building
//! the appearance of a type with a `luminosity` of 8 or more shifts the whole value in, over the gender and the flags
//! above it. The fix limits it there as the var write does. Safe: the value read back is untouched, and the flags
//! become what writing the same value to the var makes them.

use crate::base::Result;
use crate::base::code::Stub;
use crate::base::feature::{Ctx, Feature, Hosts, Tier, install};

pub static LUMGENDER: Feature = Feature::fix(
    Hosts::SERVER,
    "lumgender",
    "a type's `luminosity` of 8 or more keeps its `gender`",
    Tier::Safe,
    install!(windows: install, linux: install),
);

/// The type appearance builder's `luminosity` override, with the value as a signed byte in al:
/// and ecx,~38h (clear the bits) ; movsx eax,al ; shl eax,3 ; cdq ; or eax,ecx ; or [flags+4],edx
#[cfg(windows)]
const OVERRIDE: &str = "88 85 ?? ?? ?? ?? 83 E1 C7 0F BE C0 C1 E0 03 99 0B C1 09 95";
/// mov [byte],al ; movsx eax,al ; movq xmm0,[flags] ; add esp,10h ; movdqa xmm1,[~38h] ; shl eax,3 ; cdq
#[cfg(target_os = "linux")]
const OVERRIDE: &str =
    "88 85 ?? ?? ?? ?? 0F BE C0 F3 0F 7E 85 ?? ?? ?? ?? 83 C4 10 66 0F 6F 0D ?? ?? ?? ?? C1 E0 03 99";
/// Past the `mov [byte],al`: the instructions the jump replaces, none of them position-dependent.
const AT: usize = 6;
#[cfg(windows)]
const LEN: usize = 9;
#[cfg(target_os = "linux")]
const LEN: usize = 11;

/// al = al clamped to 0..7 (signed). Changes flags, which the instructions after set again.
const CLAMP: [u8; 12] = [
    0x84, 0xC0, // test al,al
    0x79, 0x02, // jns +2
    0x30, 0xC0, // xor al,al
    0x3C, 0x07, // cmp al,7
    0x7E, 0x02, // jle +2
    0xB0, 0x07, // mov al,7
];

fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let at = core.find_unique(OVERRIDE, "type appearance: luminosity")? + AT;
    let stub = Stub::new()
        .bytes(&CLAMP)
        .bytes(core.bytes(at, LEN)?) // the replaced instructions
        .jmp(at + LEN) // jmp back
        .exec()?;
    core.jump(at, LEN, stub)?;
    Ok(core.report(&[at]))
}
