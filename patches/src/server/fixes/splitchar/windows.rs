//! `splitchar`, Windows: Start's offset is added once, and a failed walk to End goes on with End at the string's end.

use crate::base::code::{Cond, Stub};
use crate::base::feature::Ctx;
use crate::base::image::Image;
use crate::base::{Result, ensure};

/// By regex, without and with an End: mov ebx,[start_of_string] ; .. ; add ebx,esi (Start's offset) ; mov [..],ebx
const TWICE: [&str; 2] = ["8B 5D EC 8B 45 18 03 DE 89 5D EC E9", "8B 5D EC 8D 04 0B 03 DE 89 5D EC EB"];
/// By regex, End not reached: test al,al ; jne found ; mov byte [has_end],0 ; (split without an End)
const REGEX_PAST: &str = "84 C0 75 ?? C6 45 1B 00 8B 5D EC";
/// By text, End not reached: xor al,al ; mov [has_end],al ; (split without an End)
const TEXT_PAST: &str = "32 C0 88 45 17 8B 55 EC";
/// By text on older builds, the same shape as by regex.
const OLD_TEXT_PAST: &str = "84 C0 75 ?? C6 45 17 00 8B 45";
/// The walks reached End: mov ecx,[walked] ; sub ecx,[start] ; cmp ecx,esi (Start's offset) ; jle empty_list
const FOUND: &str = "8B 4D F0 2B ?? 3B CE 0F 8E";
/// Where each keeps the string's length: mov esi,[string+18h] ; mov eax,[string] ; .. ; mov [length],esi ; test esi,esi
const REGEX_LENGTH: &str = "8B 77 18 8B 07 89 45 ?? 89 45 ?? 89 75 ?? 85 F6";
const TEXT_LENGTH: &str = "8B ?? 18 8B ?? 89 45 ?? 89 75 ?? 85 F6";

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let mut sites = Vec::with_capacity(4);
    for twice in TWICE {
        let at = core.find_unique(twice, "splittext_char by regex: Start")?;
        core.write_code(at + 6, &[0x90, 0x90])?;
        sites.push(at);
    }

    let regex = core.find_unique(REGEX_PAST, "splittext_char by regex: End not reached")?;
    past_end(core, regex, REGEX_LENGTH)?;
    sites.push(regex);

    if let &[text] = core.find_all(TEXT_PAST)?.as_slice() {
        // mov ecx,[length] ; jmp the compare after a walk that reached End
        let found = core.find_unique_in(text, 0xA0, FOUND, "splittext_char: End reached")?;
        let mut s = Stub::new();
        s.bytes(&[0x8B, 0x4D, length(core, text, TEXT_LENGTH)?]).jmp8(found + 5);
        core.write_stub(text, 5, &s)?;
        sites.push(text);
    } else {
        let text = core.find_unique(OLD_TEXT_PAST, "splittext_char: End not reached")?;
        past_end(core, text, TEXT_LENGTH)?;
        sites.push(text);
    }
    Ok(core.report(&sites))
}

/// The stack slot (from ebp) `splittext_char` keeps the length in, read from `signature` before `at`.
fn length(core: &Image, at: usize, signature: &str) -> Result<u8> {
    let load = core.find_unique_in(at - 0x140, 0x140, signature, "splittext_char length")?;
    // The operand of the last `mov [length],esi`, before `test esi,esi`.
    let test = signature.split(' ').count() - 2;
    core.u8_at(load + test - 1)
}

/// `at`: test al,al ; jne found ; mov byte [has_end],0, which a second walk's `je` also reaches. Both take End as the
/// string's length instead.
fn past_end(core: &Image, at: usize, signature: &str) -> Result<()> {
    let found = core.rel8(at + 3)?;
    core.require(found, FOUND, "splittext_char: End reached")?;
    ensure!(core.u8_at(found - 2)? == 0x74, "splittext_char: no second walk to End");
    ensure!(core.rel8(found - 1)? == at + 4, "splittext_char: second walk to End goes elsewhere");
    let mut s = Stub::new();
    s.bytes(&[0x84, 0xC0]) // test al,al
        .jcc(Cond::NotZero, found)
        .bytes(&[0x8B, 0x4D, length(core, at, signature)?]) // mov ecx,[length]
        .jmp(found + 5);
    core.untouched(&[(at, 8)])?;
    core.jump(at, 8, s.exec()?)?;
    // The second walk's `je` goes to the start of the rewrite (al is 0 there too).
    core.write_code(found - 1, &[at.wrapping_sub(found) as u8])
}
