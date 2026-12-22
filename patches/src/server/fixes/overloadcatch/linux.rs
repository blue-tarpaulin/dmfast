//! `overloadcatch`, Linux: each overload call (BYOND's overload call, mostly inlined, around call_proc) goes through
//! `trysearch`'s stubs, which raise a passed-on error as if the call had thrown it.

use super::super::trysearch::{self, Site, after_call, before_call, movable};
use crate::base::feature::Ctx;
use crate::base::{Result, bail, ensure};

/// `new`'s call of New(), which calls call_proc: push 0Bh ; call call_proc ; mov esi,[running] ; movq xmm0,[ebp-x] ;
/// add esp,20h
const NEW_CALL: &str = "6A 0B E8 ?? ?? ?? ?? 8B 35 ?? ?? ?? ?? F3 0F 7E 85 ?? ?? ?? ?? 83 C4 20";
/// An overload call inlined from BYOND's overload call: call call_proc (regparm, or cdecl with the result's address
/// on the stack, which it pops) ; mov eax,[running] (or esi) ; add esp,args ; test eax,eax ; je done ;
/// mov eax,[eax] ; cmp byte [eax+10h],22h (the check that the caller wasn't deleted meanwhile). The last is `[]`'s.
const INLINED: [(&str, u8); 5] = [
    ("E8 ?? ?? ?? ?? A1 ?? ?? ?? ?? 83 C4 20 85 C0 74 ?? 8B 00 80 78 10 22", 0),
    ("E8 ?? ?? ?? ?? 8B 35 ?? ?? ?? ?? 83 C4 20 85 F6 74 ?? 8B 06 80 78 10 22", 0),
    ("E8 ?? ?? ?? ?? A1 ?? ?? ?? ?? 83 C4 2C 85 C0 74 ?? 8B 00 80 78 10 22", 4),
    ("E8 ?? ?? ?? ?? 8B 35 ?? ?? ?? ?? 83 C4 2C 85 F6 74 ?? 8B 06 80 78 10 22", 4),
    ("E8 ?? ?? ?? ?? A1 ?? ?? ?? ?? 83 C4 20 85 C0 0F 84 ?? ?? ?? ?? 8B 00 80 78 10 22", 0),
];
/// An inlined overload call that passes its arguments in an array: call the call_proc under call_proc (cdecl with
/// the result's address on the stack, which it pops; regparm before 516.1660) ; ... ; the array's release ; ... ;
/// the caller-deleted check. `[]=`'s (516.1660 on, then before), and the unary overloads' in builds without BYOND's
/// own overload call (516.1689).
const ARRAY: [(&str, u8); 3] = [
    (
        "E8 ?? ?? ?? ?? F3 0F 7E 45 ?? 83 C4 28 53 6A 10 68 ?? ?? ?? ?? 66 0F D6 45 ?? E8 ?? ?? ?? ?? F3 0F 7E 45 ?? 83 \
         C4 10 66 0F D6 45 ?? A1 ?? ?? ?? ?? 85 C0 0F 84 ?? ?? ?? ?? 8B 00 80 78 10 22",
        4,
    ),
    (
        "E8 ?? ?? ?? ?? 83 EC 04 F3 0F 7E 85 ?? ?? ?? ?? 53 6A 10 68 ?? ?? ?? ?? 66 0F D6 85 ?? ?? ?? ?? E8 ?? ?? ?? ?? \
         F3 0F 7E 85 ?? ?? ?? ?? 83 C4 10 66 0F D6 85 ?? ?? ?? ?? A1 ?? ?? ?? ?? 85 C0 0F 84 ?? ?? ?? ?? 8B 00 80 78 10 \
         22",
        0,
    ),
    (
        "E8 ?? ?? ?? ?? 83 C4 28 F3 0F 7E 85 ?? ?? ?? ?? 53 6A 00 68 ?? ?? ?? ?? 0F 29 85 ?? ?? ?? ?? E8 ?? ?? ?? ?? F3 \
         0F 7E ?? ?? ?? ?? ?? 8B 35 ?? ?? ?? ?? 83 C4 10 66 0F D6 ?? ?? ?? ?? ?? 85 F6 74 ?? 8B 06 80 78 10 22",
        4,
    ),
];
/// BYOND's overload call where it isn't inlined (516.1648-1688; regparm like call_proc): its entry, and the
/// `waitfor = 0` flag it sets (or reg,10h) at most `WRAPPER_FLAG` bytes in. 516.1660-1688: push edi ;
/// movd xmm0,edx ; movd xmm1,ecx ; push esi ; punpckldq xmm0,xmm1 ; mov esi,eax ; push ebx ; sub esp,x ; ... ;
/// or ebx,10h. 516.1648-1659: push ebp ; movd xmm0,edx ; movd xmm1,ecx ; push edi ; punpckldq xmm0,xmm1 ; push esi ;
/// push ebx ; mov ebx,eax ; sub esp,x ; ... ; mov eax,ebp ; sub esp,10h ; or eax,10h.
const WRAPPERS: [(&str, &str); 2] = [
    (
        "57 66 0F 6E C2 66 0F 6E C9 56 66 0F 62 C1 89 C6 53 83 EC ?? 0F 29 44 24 08 F3 0F 7E 44 24 ?? 8B 5C 24 ?? 0F 29 \
         44 24 18",
        "83 CB 10",
    ),
    (
        "55 66 0F 6E C2 66 0F 6E C9 57 66 0F 62 C1 56 53 89 C3 81 EC ?? ?? ?? ?? 0F 29 44 24 08 8B AC 24 ?? ?? ?? ?? F3 0F \
         7E 84 24 ?? ?? ?? ?? 8B BC 24 ?? ?? ?? ?? 0F 29 44 24 18",
        "89 E8 83 EC 10 83 C8 10",
    ),
];
const WRAPPER_FLAG: usize = 0x90;
/// A stand-in `try` around `operator""`'s overload call (which keeps its errors): mov edx,[eax+try] ;
/// mov [ebp-x],edx ; lea edx,[ebp-y] ; mov [eax+try],edx
const STAND_IN: &str = "8B 50 ?? 89 55 ?? 8D 55 ?? 89 50";
const STAND_IN_TRY: usize = 2;
/// How far after a stand-in `try` its overload call is.
const STAND_IN_SPAN: usize = 0x60;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let Some(search) = trysearch::hook(cx)? else { bail!("BYOND's search goes past every call") };
    trysearch::pass_on(cx)?;
    // Not relied on: `callleak` retargets the call; its target is read as shipped.
    let new = core.probe_all(NEW_CALL)?;
    let [new] = new.as_slice()[..] else { bail!("new's New() call: {} matches", new.len()) };
    let field = core.haystack(new + 3, 4)?;
    let call_proc = (new + 7).wrapping_add(i32::from_le_bytes([field[0], field[1], field[2], field[3]]) as usize);

    // The overload calls: the inlined ones (call_proc's regparm calls, the cdecl call_proc's, and those of the
    // call_proc under them) and the calls of BYOND's own where it isn't inlined, except `operator""`'s, inside a
    // stand-in `try`, and calls other features patch.
    let stand_in = core.find_unique(STAND_IN, "operator\"\" call's stand-in try")?;
    ensure!(usize::from(core.u8_at(stand_in + STAND_IN_TRY)?) == search.try_at, "operator\"\" call: another try slot");
    let text = stand_in..stand_in + STAND_IN_SPAN;
    let mut candidates = vec![];
    let mut cdecl = None;
    for (ida, popped) in INLINED {
        for &at in core.probe_all(ida)?.iter() {
            let target = core.rel32(at + 1)?;
            if popped == 0 {
                ensure!(target == call_proc, "overload call: another call_proc");
            } else {
                ensure!(*cdecl.get_or_insert(target) == target, "overload call: another cdecl call_proc");
            }
            candidates.push((at, ida.split_whitespace().count(), target, popped));
        }
    }
    let mut under = None;
    for (ida, popped) in ARRAY {
        for &at in core.probe_all(ida)?.iter() {
            let target = core.rel32(at + 1)?;
            ensure!(*under.get_or_insert(target) == target, "overload call: another call_proc under call_proc");
            candidates.push((at, ida.split_whitespace().count(), target, popped));
        }
    }
    for (entry, flag) in WRAPPERS {
        for &wrapper in core.probe_all(entry)?.iter() {
            core.require(wrapper, entry, "overload call")?;
            core.find_unique_in(wrapper, WRAPPER_FLAG, flag, "overload call: waitfor = 0 flag")?;
            for &at in core.probe_calls_to(wrapper)?.iter() {
                candidates.push((at, 5, wrapper, 0));
            }
        }
    }
    let mut sites = vec![];
    for (at, len, target, popped) in candidates {
        if text.contains(&at) {
            continue;
        }
        let moved = movable(core, at + 5)?;
        if core.claimed(at, 5 + moved) {
            continue;
        }
        core.rely(at, len.max(5 + moved))?;
        sites.push(Site { at, target, moved, popped });
    }
    ensure!(!sites.is_empty(), "no overload calls");
    for site in &sites {
        core.retarget(site.at + 1, before_call(site)?)?;
        core.jump(site.at + 5, site.moved, after_call(core, site, true)?)?;
    }
    Ok(format!("{} overload calls", sites.len()))
}
