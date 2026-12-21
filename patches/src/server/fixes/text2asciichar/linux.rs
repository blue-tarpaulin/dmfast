//! `text2asciichar`, Linux: after the forward walk, a jump to the backward walk's test of its result.

use crate::base::code::Stub;
use crate::base::feature::Ctx;
use crate::base::{Result, ensure};

/// The forward walk: xor esi,esi ; sub esp,8 ; push esi ; lea eax,[position] ; push eax ; call walk ;
/// mov ebx,[position] ; add esp,10h ; jmp read
const FORWARD: &str = "31 F6 83 EC 08 56 8D 44 24 ?? 50 E8 ?? ?? ?? ?? 8B 5C 24 ?? 83 C4 10 E9";
/// Its `mov ebx`.
const AFTER: usize = 16;
/// After the backward walk: add esp,10h ; test al,al ; je return_0 ; mov ebx,[position] ; jmp read
const TEST: &str = "83 C4 10 84 C0 74 ?? 8B 5C 24 ?? EB";

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let forward = core.find_unique(FORWARD, "text2ascii_char walk")?;
    let test = core.find_unique_in(forward - 0x80, 0x80, TEST, "text2ascii_char walk result")?;
    // The forward walk reads the position before popping its arguments, the test after.
    ensure!(core.u8_at(forward + AFTER + 3)? == core.u8_at(test + 10)?.wrapping_add(0x10), "another position slot");
    let mut s = Stub::new();
    s.jmp8(test);
    core.write_stub(forward + AFTER, 2, &s)?;
    Ok(core.report(&[forward]))
}
