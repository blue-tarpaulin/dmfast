//! `textrange`, Windows: nine `jle`s past the walk from Start become `jmp`s, and `splicetext` swaps a reversed range.

use crate::base::code::{Cond, Stub};
use crate::base::feature::Ctx;
use crate::base::{Result, ensure};

/// Each `_char` proc's End: test Start's characters ; jle from_the_string's_start ; (walk on from Start's offset).
/// `splittext_char`'s two are apart.
const WALKS: [(&str, &str); 7] = [
    ("85 C9 7E ?? 8D 04 3B 2B F1 89 45 ?? 8D 45 ?? 56 50 E8", "copytext_char"),
    ("85 C9 7E ?? 03 C7 89 45 ?? 8B C6 2B C1 50 EB", "findtext_char"),
    ("85 DB 7E ?? 03 C2 2B F3 89 45 ?? 8D 45 ?? 56 50 E8", "findlasttext_char"),
    ("85 F6 7E ?? 03 C3 89 45 ?? 8B C1 2B C6 50 EB", "replacetext_char"),
    ("85 D2 7E ?? 03 C7 2B F2 89 45 ?? 8D 45 ?? 56 50 E8", "splicetext_char"),
    ("85 C9 7E ?? 03 C3 2B F1 89 45 ?? 8D 45 ?? 56 50 E8", "regex Find_char"),
    ("85 C9 7E ?? 8D 04 37 2B D1 89 45 ?? EB", "regex Replace_char"),
];
/// `splittext_char`, by text and by regex: the same shape, one's `jle` near on some builds and short on others.
const SPLIT: &str = "85 D2 7E ?? 03 C6 2B CA 89 45 ?? 8D 45 ?? 51 50 E8";
const SPLIT_NEAR: &str = "85 D2 0F 8E ?? ?? ?? ?? 03 C6 2B CA 89 45 ?? 8D 45 ?? 51 50 E8";
/// `splicetext`'s check: mov edx,[text] ; cmp esi(End's offset),edi(Start's) ; jge join ; push "bad text..."
const CHECK: &str = "8B 55 F0 3B F7 7D ?? 68";
/// Where it goes on: mov edx,[text] ; join: mov eax,[insert] ; mov ecx,[eax+18h] ; test ecx,ecx ; jne
const JOIN: &str = "8B 55 F0 8B 45 E4 8B 48 18 85 C9 75";
/// `splicetext`'s entry: mov esi,[ebp+14h] (End) ; mov [ebp-20h],esi
const END_ARG: &str = "8B 75 14 89 75 E0";

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let mut sites = Vec::with_capacity(WALKS.len() + 3);
    for (walk, what) in WALKS {
        sites.push(core.find_unique(walk, what)?);
    }
    let short = core.find_all(SPLIT)?;
    let near = core.find_all(SPLIT_NEAR)?;
    ensure!(short.len() + near.len() == 2, "splittext_char: expected 2 walks, found {}", short.len() + near.len());
    sites.extend(short.iter().chain(near.iter()));
    for &at in &sites {
        core.always_jump(at + 2)?;
    }

    let check = core.find_unique(CHECK, "splicetext range check")?;
    let join = core.find_unique(JOIN, "splicetext range check passed")? + 3;
    ensure!(core.rel8(check + 6)? == join, "splicetext range check goes elsewhere");
    core.find_unique_in(check - 0x200, 0x200, END_ARG, "splicetext End argument")?;
    // Every range goes on to the join, which swaps a reversed one. End 0 (the end of the string) leaves its offset 0.
    let mut s = Stub::new();
    let run = s.label();
    s.bytes(&[0x83, 0x7D, 0xE0, 0x00]) // cmp dword [ebp-20h],0
        .jcc8(Cond::Equal, run) // je run
        .bytes(&[0x3B, 0xF7]) // cmp esi,edi
        .jcc8(Cond::GreaterOrEqual, run) // jge run
        .bytes(&[0x87, 0xF7]) // xchg esi,edi
        .bind(run)
        .bytes(core.bytes(join, 6)?) // run: mov eax,[ebp-1Ch] ; mov ecx,[eax+18h]
        .jmp(join + 6);
    core.always_jump(check + 5)?;
    core.untouched(&[(join, 6)])?;
    core.jump(join, 6, s.exec()?)?;
    sites.push(check);
    Ok(core.report(&sites))
}
