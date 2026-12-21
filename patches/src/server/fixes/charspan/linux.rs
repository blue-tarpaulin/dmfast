//! `charspan`, Linux: the count begins at `ebp`, the Start position, instead of `ecx`, the string's start.

use crate::base::feature::Ctx;
use crate::base::{Result, bail, ensure};

/// The count: sub esp,8 ; add eax,ecx ; push eax ; push ecx ; call count_chars ; mov [esp+x],eax ; add esp,10h ; jmp
const COUNT: &str = "83 EC 08 01 C8 50 51 E8 ?? ?? ?? ?? 89 44 24 ?? 83 C4 10 E9";
/// The spans before it, by bytes and by UTF-8 characters: sub esp,8 ; push set ; push ebp (Start's position) ; call
const SPAN: &str = "83 EC 08 50 55 E8";
/// How far before the count its spans are.
const BACK: usize = 0xA0;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let counts = core.find_all(COUNT)?;
    let &[first, second] = counts.as_slice() else {
        bail!("spantext and nonspantext: expected 2 matches, found {}", counts.len());
    };
    for at in [first, second] {
        let spans = core.find_in(at - BACK, BACK, SPAN)?.len();
        ensure!(spans == 2, "span from Start: expected 2 calls, found {spans}");
        core.write_code(at + 3, &[0x01, 0xE8, 0x50, 0x55])?; // add eax,ebp ; push eax ; push ebp
    }
    Ok(core.report(&[first, second]))
}
