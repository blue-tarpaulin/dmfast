//! `charspan`, Windows: `edi`, the string's start the count begins at, becomes the Start position.

use crate::base::feature::Ctx;
use crate::base::{Result, bail};

/// mov edx,[set] ; add ecx,edi (Start's position) ; cmp byte [edx+1Ch],2 ; mov eax,[edx] ; push eax ; push ecx ; jne
const SPAN: &str = "8B 55 F8 03 CF 80 7A 1C 02 8B 02 50 51 75";
/// After the span: cmp byte [is_char],0 ; je ; add eax,edi ; push eax ; push edi ; call count_chars
const COUNT: &str = "80 7D 14 00 74 ?? 03 C7 50 57 E8";

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let spans = core.find_all(SPAN)?;
    let &[first, second] = spans.as_slice() else {
        bail!("spantext and nonspantext: expected 2 matches, found {}", spans.len());
    };
    for at in [first, second] {
        core.find_unique_in(at, 0x60, COUNT, "span character count")?;
        core.write_code(at + 3, &[0x03, 0xF9])?; // add edi,ecx
        core.write_code(at + 12, &[0x57])?; // push edi
    }
    Ok(core.report(&[first, second]))
}
