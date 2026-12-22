//! `listleak`, Windows: the builtin call record's unwind funclet releases the args; each list operator runs inside a
//! guard holding its copies.

use crate::base::code::Stub;
use crate::base::feature::{Ctx, Parts};
use crate::base::image::Image;
use crate::base::{Result, bail, ensure};
use crate::server::fixes::unwind;

/// The builtin proc dispatcher's call record, linked on a chain: mov eax,[chain] ; xorps xmm0,xmm0 ;
/// mov [prev],eax ; lea eax,[record] ; movlpd ; movlpd ; mov [chain],eax ; mov [record],vtable
const RECORD: &str = "A1 ?? ?? ?? ?? 0F 57 C0 89 85 ?? ?? FF FF 8D 85 ?? ?? FF FF 66 0F 13 85 ?? ?? FF FF 66 0F 13 85 \
                      ?? ?? FF FF A3 ?? ?? ?? ?? C7 85";
const RECORD_CHAIN: usize = 1;
const RECORD_AT: usize = 16;
const RECORD_LINK: usize = 37;
const RECORD_VTABLE: usize = 43;
/// The record's argument array and count fields.
const ARGV: i32 = 0x18;
const ARGC: i32 = 0x1C;
/// How far after the record its fields are stored.
const STORES: usize = 0x100;
/// The dispatcher's prologue, with its exception handler.
const PROLOGUE: &str = "55 8B EC 6A FF 68";
const PROLOGUE_SPAN: usize = 0x400;
/// The handler stub's end: mov eax,FuncInfo ; jmp __CxxFrameHandler3
const HANDLER: &str = "B8 ?? ?? ?? ?? E9";
const FUNC_INFO: u32 = 0x1993_0522;
/// The record's destructor, all the unwinding does: mov eax,[ecx+14h] (prev) ; mov [ecx],vtable ; mov [chain],eax ;
/// ret
const UNLINK: &str = "8B 41 14 C7 01 ?? ?? ?? ?? A3 ?? ?? ?? ?? C3";
const UNLINK_CHAIN: usize = 10;

/// The unwind funclet of the dispatcher at `rec` that destroys the record at `ebp+at`: lea ecx,[ebp+at] ; jmp unlink
fn funclet(core: &Image, rec: usize, at: i32) -> Result<usize> {
    let hits = core.find_in(rec - PROLOGUE_SPAN, PROLOGUE_SPAN, PROLOGUE)?;
    let Some(&prologue) = hits.as_slice().last() else { bail!("builtin dispatcher: no prologue") };
    let handler = core.ptr_at(prologue + PROLOGUE.split(' ').count())?;
    let load = core.find_unique_in(handler, 0x40, HANDLER, "builtin dispatcher: handler")?;
    let info = core.ptr_at(load + 1)?;
    ensure!(core.u32_at(info)? == FUNC_INFO, "builtin dispatcher: not a FuncInfo");
    let (states, map) = (core.u32_at(info + 4)? as usize, core.ptr_at(info + 8)?);
    ensure!(states < 0x200, "builtin dispatcher: {states} unwind states");
    let mut lea = vec![0x8D, 0x8D];
    lea.extend_from_slice(&at.to_le_bytes());
    lea.push(0xE9);
    let mut found = None;
    for state in 0..states {
        let action = core.ptr_at(map + 8 * state + 4)?;
        if action != 0 && core.haystack(action, lea.len())? == lea {
            ensure!(found.replace(action).is_none(), "builtin dispatcher: two record funclets");
        }
    }
    let Some(action) = found else { bail!("builtin dispatcher: no record funclet") };
    core.rely(action, lea.len() + 4)?;
    Ok(action)
}

/// Before the record's destructor, release the args it lists.
pub(super) fn builtins(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let rec = core.find_unique(RECORD, "builtin call record")?;
    let chain = core.ptr_at(rec + RECORD_CHAIN)?;
    let at = core.u32_at(rec + RECORD_AT)? as i32;
    ensure!(
        core.ptr_at(rec + RECORD_LINK)? == chain && core.u32_at(rec + RECORD_VTABLE)? as i32 == at,
        "builtin call record: not as expected"
    );
    // The argument array and count, stored into the record: mov [ebp+field],reg
    for field in [at + ARGV, at + ARGC] {
        let [a, b, c, d] = field.to_le_bytes();
        let stores = core.find_in(rec, STORES, &format!("89 ?? {a:02X} {b:02X} {c:02X} {d:02X}"))?;
        ensure!(
            stores.iter().any(|&s| core.u8_at(s + 1).is_ok_and(|m| m & 0xC7 == 0x85)),
            "builtin call record: its args aren't stored"
        );
    }
    let action = funclet(core, rec, at)?;
    let unlink = core.rel32(action + 7)?;
    ensure!(
        core.is_at(unlink, UNLINK)? && core.ptr_at(unlink + UNLINK_CHAIN)? == chain,
        "builtin call record: another destructor"
    );
    let release = unwind::release_args(core)?;
    let stub = Stub::new()
        .bytes(&[0x51]) // push ecx
        .bytes(&[0xFF, 0x71, ARGC as u8]) // push dword [ecx+ARGC]
        .bytes(&[0xFF, 0x71, ARGV as u8]) // push dword [ecx+ARGV]
        .call(release)
        .bytes(&[0x83, 0xC4, 0x08]) // add esp,8
        .bytes(&[0x59]) // pop ecx
        .jmp(unlink)
        .exec()?;
    core.retarget(action + 7, stub)?;
    Ok(format!("builtin procs {}", core.report(&[action])))
}

/// The list assignment's loop over a copy of the value: copy(value, 1, 0, 0) ; len ; ...
const ASSIGN_BODY: &str = "6A 00 6A 00 6A 01 FF 75 14 FF 75 10 E8 ?? ?? ?? ?? 8B F8 8B C2 50 57 89 45 F8 E8";
const ASSIGN_COPY: usize = 12;
/// Its entry, at most this far before the loop: push ebp ; mov ebp,esp ; sub esp,8 ; push ebx ; mov ebx,[ebp+8] ;
/// movzx eax,bl
const ASSIGN: &str = "55 8B EC 83 EC 08 53 8B 5D 08 0F B6 C3";
const ASSIGN_SPAN: usize = 0x90;

/// The other operators' entries (`|=`, `-=`, `^=`, `&=`): name, pattern, the entry's length to move, how far their
/// code goes, and the copies they make there.
const OPERATORS: [(&str, &str, usize, usize, usize); 4] = [
    ("|=", "55 8B EC 8B 45 10 83 EC 1C 53 8B 5D 08 56 57 3A D8 0F 85 ?? ?? ?? ?? 80 FB 55 0F 85", 6, 0x1C0, 1),
    ("-=", "55 8B EC 8B 45 08 83 EC 08 8B 4D 10 53 56 32 DB 57 3A C1 0F 85 ?? ?? ?? ?? 3C 55 0F 85", 6, 0x200, 1),
    ("^=", "55 8B EC 51 8B 45 08 53 8B 5D 10 56 57 3A C3 0F 85 ?? ?? ?? ?? 3C 55 0F 85", 7, 0x1F0, 2),
    ("&=", "55 8B EC 83 EC 0C 53 8B 5D 08 56 57 3A 5D 10 0F 85 ?? ?? ?? ?? 80 FB 55 0F 85", 6, 0x270, 2),
];

/// Guard the operator at `f`, tracking the first `copies` copies in its `span` bytes.
fn guard(core: &Image, f: usize, len: usize, span: usize, copies: usize, copy: usize) -> Result<()> {
    let calls = core.calls_in(f, span, copy)?;
    let Some(sites) = calls.as_slice().get(..copies) else { bail!("expected {copies} copies, found {}", calls.len()) };
    unwind::guard_operator(core, f, len, copy, sites)
}

pub(super) fn operators(cx: &Ctx, parts: &mut Parts<'_>) {
    let core = cx.core();
    let mut copy = None;
    parts.part(|| {
        let body = core.find_unique(ASSIGN_BODY, "list assignment")?;
        let f = core.find_unique_in(body - ASSIGN_SPAN, ASSIGN_SPAN, ASSIGN, "list assignment's entry")?;
        let at = core.call_target(body + ASSIGN_COPY)?;
        unwind::release_value(core)?;
        guard(core, f, 6, 0x150, 1, at)?;
        copy = Some(at);
        Ok(format!("list assignment {}", core.report(&[f])))
    });
    let Some(copy) = copy else { return };
    for (name, ida, len, span, copies) in OPERATORS {
        parts.part(|| {
            let f = core.find_unique(ida, name)?;
            guard(core, f, len, span, copies, copy)?;
            Ok(format!("{name} {}", core.report(&[f])))
        });
    }
}
