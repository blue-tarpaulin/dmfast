//! `textrange`, Linux: nine `jle`s past the walk from Start become `jmp`s, and `splicetext` swaps a reversed range.

use crate::base::code::{Cond, Stub};
use crate::base::feature::Ctx;
use crate::base::{Result, ensure};

/// Each `_char` proc's End: test Start's characters ; jle from_the_string's_start ; (walk on from Start's offset)
const WALKS: [(&str, &str); 9] = [
    ("85 D2 0F 8E ?? ?? ?? ?? 8B 7D ?? 8B 45 ?? 83 EC 08 88 4D ?? 01 F8 89 45 ?? 8B 45 08 29 D8 50", "copytext_char"),
    ("85 C9 0F 8E ?? ?? ?? ?? 01 F0 83 EC 08 89 44 24 ?? 8B 44 24 ?? 29 C8 50", "findtext_char"),
    (
        "85 ED 0F 8E ?? ?? ?? ?? 8B 44 24 ?? 89 54 24 ?? 83 EC 08 89 F3 01 C8 89 44 24 ?? 8B 44 24 ?? 2B 44 24 ??",
        "findlasttext_char",
    ),
    ("85 DB 0F 8E ?? ?? ?? ?? 03 85 ?? ?? ?? ?? 83 EC 08 89 45 ?? 89 F0 29 D8 50", "replacetext_char"),
    ("85 C9 0F 8E ?? ?? ?? ?? 83 EC 08 29 C8 01 FA 50 8D 45 ?? 50 89 55 ?? E8", "splicetext_char"),
    ("85 FF 0F 8E ?? ?? ?? ?? 8B 45 ?? 83 EC 08 01 F0 89 45 ?? 8B 45 0C 2B 45 08 50", "regex Find_char"),
    (
        "85 C0 0F 8E ?? ?? ?? ?? 8B 85 ?? ?? ?? ?? 03 85 ?? ?? ?? ?? 83 EC 08 89 45 ?? 8B 45 20 2B 45 1C 50",
        "regex Replace_char",
    ),
    ("85 ?? 0F 8E ?? ?? ?? ?? 83 EC 08 29 ?? 03 55 ?? 50 8D 45 ?? 50 89 55 ?? E8", "splittext_char"),
    ("85 C9 0F 8E ?? ?? ?? ?? 83 EC 08 29 C8 01 F2 50 8D 45 ?? 50 89 55 ?? E8", "splittext_char by regex"),
];
/// `splicetext`'s check: cmp edi(Start's offset),[ebp-40h](End's) ; jle join ; mov eax,[ebp+0Ch] (End) ;
/// test eax,eax ; je join
const CHECK: &str = "3B 7D C0 7E ?? 8B 45 0C 85 C0 74 ??";
/// join: mov eax,[esi+18h] ; test eax,eax ; je ; lea edx,[eax+edi] ; mov eax,[ebp+0Ch] ; test eax,eax ; je
const JOIN: &str = "8B 46 18 85 C0 0F 84 ?? ?? ?? ?? 8D 14 38 8B 45 0C 85 C0 74";

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let mut sites = Vec::with_capacity(WALKS.len() + 1);
    for (walk, what) in WALKS {
        let at = core.find_unique(walk, what)?;
        core.always_jump(at + 2)?;
        sites.push(at);
    }

    let check = core.find_unique(CHECK, "splicetext range check")?;
    let join = core.find_unique(JOIN, "splicetext range check passed")?;
    ensure!(core.rel8(check + 4)? == join, "splicetext range check goes elsewhere");
    // Every range goes on to the join, which swaps a reversed one. End 0 is the end of the string.
    let mut s = Stub::new();
    let run = s.label();
    s.bytes(&[0x83, 0x7D, 0x0C, 0x00]) // cmp dword [ebp+0Ch],0
        .jcc8(Cond::Equal, run) // je run
        .bytes(&[0x3B, 0x7D, 0xC0]) // cmp edi,[ebp-40h]
        .jcc8(Cond::LessOrEqual, run) // jle run
        .bytes(&[0x8B, 0x45, 0xC0]) // mov eax,[ebp-40h]
        .bytes(&[0x89, 0x7D, 0xC0]) // mov [ebp-40h],edi
        .bytes(&[0x89, 0xC7]) // mov edi,eax
        .bind(run)
        .bytes(core.bytes(join, 5)?) // run: mov eax,[esi+18h] ; test eax,eax
        .jmp(join + 5);
    core.always_jump(check + 3)?;
    core.untouched(&[(join, 5)])?;
    core.jump(join, 5, s.exec()?)?;
    sites.push(check);
    Ok(core.report(&sites))
}
