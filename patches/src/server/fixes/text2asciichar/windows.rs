//! `text2asciichar`, Windows: after the forward walk, a jump to the backward walk's test of its result.

use crate::base::code::Stub;
use crate::base::feature::Ctx;
use crate::base::{Result, ensure};

/// The forward walk: test bl,bl ; je ; push edx ; lea eax,[position] ; push eax ; call walk ; add esp,8 ;
/// mov ecx,[position] ; jmp read
const FORWARD: &str = "84 DB 74 ?? 52 8D 45 ?? 50 E8 ?? ?? ?? ?? 83 C4 08 8B 4D ?? EB";
/// Its `add esp,8`.
const AFTER: usize = 14;
/// After the backward walk: add esp,8 ; test al,al ; jne (the forward walk's `mov ecx`) ; return 0
const TEST: &str = "83 C4 08 84 C0 75 ?? 51 C7 04 24 00 00 00 00 E8";

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let forward = core.find_unique(FORWARD, "text2ascii_char walk")?;
    let test = core.find_unique_in(forward - 0x60, 0x60, TEST, "text2ascii_char walk result")?;
    ensure!(core.rel8(test + 6)? == forward + AFTER + 3, "the walk's test goes elsewhere");
    let mut s = Stub::new();
    s.jmp8(test);
    core.write_stub(forward + AFTER, 2, &s)?;
    Ok(core.report(&[forward]))
}
