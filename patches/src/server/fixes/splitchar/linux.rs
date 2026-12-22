//! `splitchar`, Linux: Start's offset is added once, and a failed walk to End goes on with End at the string's end.

use crate::base::code::{Cond, Stub};
use crate::base::feature::Ctx;
use crate::base::{Result, ensure};

/// By regex, without an End or after it: mov byte [has_end],0 ; mov eax,[start_of_string] ; add eax,esi (Start's
/// offset) ; mov [search_from],eax ; jmp
const TWICE: &str = "C6 45 ?? 00 8B 45 ?? 01 F0 89 45 ?? E9";
/// By regex, each walk to End: test al,al ; je no_end ; mov .. ; mov eax,[walked] ; sub eax,[..]
const REGEX_WALKS: [&str; 2] =
    ["84 C0 0F 84 ?? ?? ?? ?? 8B 4D B8 8B 45 D0 2B 01", "84 C0 0F 84 ?? ?? ?? ?? 8B 55 B8 8B 45 D0 2B 02"];
/// End reached, by regex: cmp esi(Start's offset),eax ; jge empty_list ; add eax,[start_of_string] ; mov [end],eax
const REGEX_FOUND: &str = "39 C6 0F 8D ?? ?? ?? ?? 03 45 ?? 89 45 ?? E9";
/// By text, the walks to End: add esp,10h ; test al,al ; je no_end ; mov reg,[text] ; mov eax,[walked] ;
/// sub eax,[reg] ; jmp
const TEXT_WALK: &str = "83 C4 10 84 C0 74 ?? 8B ?? ?? 8B 45 D0 2B ?? EB";
/// End reached, by text: cmp [Start's offset],eax ; jge empty_list ; add eax,esi
const TEXT_FOUND: &str = "39 45 ?? 0F 8D ?? ?? ?? ?? 01 F0";
/// Where each keeps the string's length: mov eax,[string+18h] ; .. ; mov [length],eax
const REGEX_LENGTH: &str = "8B 0E 8B 46 18 89 4D ?? 89 45 A8";
const TEXT_LENGTH: &str = "8B ?? 18 8B ?? 89 45 ?? 85 C0 75";

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let twice = core.find_unique(TWICE, "splittext_char by regex: Start")?;
    core.write_code(twice + 7, &[0x90, 0x90])?;

    // By regex: both walks' `je` go to a stub that takes End as the string's length.
    let found = core.find_unique(REGEX_FOUND, "splittext_char by regex: End reached")?;
    core.find_unique_in(twice - 0x400, 0x400, REGEX_LENGTH, "splittext_char by regex: length")?;
    let mut s = Stub::new();
    s.bytes(&[0x8B, 0x45, 0xA8]) // mov eax,[ebp-58h]
        .jmp(found);
    let past = s.exec()?;
    let mut sites = vec![twice];
    for walk in REGEX_WALKS {
        let at = core.find_unique(walk, "splittext_char by regex: walk to End")?;
        ensure!(core.rel32(at + 4)? == twice, "splittext_char by regex: walk to End goes elsewhere");
        core.retarget(at + 4, past)?;
        sites.push(at);
    }

    // By text: the walk's `add esp`, `test`, and `je` become a jump to a stub.
    let at = core.find_unique(TEXT_WALK, "splittext_char: walk to End")?;
    let found = core.find_unique_in(at, 0x60, TEXT_FOUND, "splittext_char: End reached")?;
    let load = core.find_unique_in(at - 0x100, 0x100, TEXT_LENGTH, "splittext_char length")?;
    let length = core.u8_at(load + 7)?;
    let mut s = Stub::new();
    let past = s.label();
    s.bytes(&[0x83, 0xC4, 0x10]) // add esp,10h
        .bytes(&[0x84, 0xC0]) // test al,al
        .jcc8(Cond::Zero, past)
        .jmp(at + 7)
        .bind(past)
        .bytes(&[0x8B, 0x45, length]) // mov eax,[length]
        .jmp(found);
    core.untouched(&[(at, 7)])?;
    core.jump(at, 7, s.exec()?)?;
    sites.push(at);
    Ok(core.report(&sites))
}
