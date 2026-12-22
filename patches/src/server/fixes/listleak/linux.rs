//! `listleak`, Linux: the builtin call record's landing pad releases the args; each list operator runs inside a guard
//! holding its copies.

use crate::base::code::Stub;
use crate::base::feature::{Ctx, Parts};
use crate::base::image::Image;
use crate::base::{Result, bail, ensure};
use crate::server::fixes::unwind;

/// The builtin proc dispatcher's call record, linked on a chain: mov [ebp+prev],eax ; lea eax,[ebp+record] ;
/// mov [chain],eax ; mov [ebp+record],vtable
const RECORD: &str = "89 85 ?? ?? FF FF 8D 85 ?? ?? FF FF A3 ?? ?? ?? ?? C7 85 ?? ?? FF FF";
const RECORD_PREV: usize = 2;
const RECORD_CHAIN: usize = 13;
/// Its landing pad, all the unwinding does: sub esp,0Ch ; mov edx,[ebp+prev] ; push eax (the exception) ;
/// mov [chain],edx ; call _Unwind_Resume
const PAD: &str = "83 EC 0C 8B 95 ?? ?? FF FF 50 89 15 ?? ?? ?? ?? E8";
const PAD_LOAD: usize = 3;
const PAD_PREV: usize = 5;
const PAD_CHAIN: usize = 12;
/// The dispatcher's end: push argc ; push argv ; call release ; ...
const EPILOGUE: &str = "FF 75 1C FF 75 18 E8 ?? ?? ?? ?? 8B 4D 20 83 C4 10 85 C9";
const EPILOGUE_CALL: usize = 6;

/// In the landing pad, release the args as the dispatcher's end does.
pub(super) fn builtins(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let rec = core.find_unique(RECORD, "builtin call record")?;
    let pad = core.find_unique(PAD, "builtin call record's landing pad")?;
    let end = core.find_unique(EPILOGUE, "builtin dispatcher's end")?;
    ensure!(
        core.u32_at(rec + RECORD_PREV)? == core.u32_at(pad + PAD_PREV)?
            && core.ptr_at(rec + RECORD_CHAIN)? == core.ptr_at(pad + PAD_CHAIN)?,
        "builtin call record: another landing pad"
    );
    let release = unwind::release_args(core)?;
    ensure!(core.call_target(end + EPILOGUE_CALL)? == release, "builtin dispatcher: another argument release");
    let site = pad + PAD_LOAD;
    core.untouched(&[(site, 6)])?;
    let stub = Stub::new()
        .bytes(&[0x50]) // push eax
        .bytes(&[0x83, 0xEC, 0x08]) // sub esp,8 (alignment)
        .bytes(&[0xFF, 0x75, 0x1C]) // push dword [ebp+1Ch] (argc)
        .bytes(&[0xFF, 0x75, 0x18]) // push dword [ebp+18h] (argv)
        .call(release)
        .bytes(&[0x83, 0xC4, 0x10]) // add esp,16
        .bytes(&[0x58]) // pop eax
        .bytes(core.bytes(site, 6)?) // mov edx,[ebp+prev]
        .jmp(site + 6)
        .exec()?;
    core.jump(site, 6, stub)?;
    Ok(format!("builtin procs {}", core.report(&[pad])))
}

/// An operator: its name, its entry by build (pattern, and the length to move), how far its code goes, and the
/// copies it makes there.
type Operator = (&'static str, &'static [(&'static str, usize)], usize, usize);

/// Assignment, `|=`, `-=`, `^=`, and `&=`. The append `^=` and `Add()` use for a list releases its own copy.
const OPERATORS: [Operator; 5] = [
    (
        "list assignment",
        &[(
            "55 66 0F 6E CA 66 0F 6E C0 57 66 0F 62 C1 56 66 0F 6F C8 66 0F 7E C6 53 66 0F 73 D1 20 89 F1 66 0F 7E CB \
             83 EC",
            5,
        )],
        0x140,
        1,
    ),
    ("|=", &[("55 89 D5 57 89 C7 56 53 83 EC ?? F3 0F 7E 84 24 ?? ?? ?? ?? 88 44 24 ?? 89 54 24", 6)], 0x100, 1),
    (
        "-=",
        &[
            ("55 57 56 89 D6 53 89 C3 83 EC ?? F3 0F 7E 44 24 ?? 88 44 24 27", 5),
            // through 516.1673
            ("55 89 C5 57 89 D7 56 53 83 EC ?? F3 0F 7E 44 24 ?? 88 44 24 27", 6),
        ],
        0x100,
        1,
    ),
    ("^=", &[("55 57 89 D7 56 89 C6 53 83 EC ?? F3 0F 7E 44 24 ?? 0F 29 44 24 10", 5)], 0x100, 2),
    (
        "&=",
        &[
            ("55 57 56 89 D6 53 89 C3 83 EC ?? F3 0F 7E 44 24 ?? 88 44 24 37", 5),
            // through 516.1673
            ("55 57 56 89 D6 53 89 C3 83 EC ?? F3 0F 7E 84 24 ?? ?? ?? ?? 88 44 24 37", 5),
        ],
        0x100,
        2,
    ),
];
/// The list assignment's copy, in its loop: push 0 ; push 0 ; push 1 ; push [value] ; push [value] ; push ebp (the
/// result) ; call copy
const ASSIGN_COPY: &str = "6A 00 6A 00 6A 01 FF 74 24 ?? FF 74 24 ?? 55 E8";
const ASSIGN_COPY_CALL: usize = 15;

/// The operator's entry, in whichever form this build has, and the length to move.
fn entry(core: &Image, name: &str, forms: &[(&str, usize)]) -> Result<(usize, usize)> {
    let mut hits = vec![];
    for &(ida, len) in forms {
        hits.extend(core.find_all(ida)?.iter().map(|&f| (f, len)));
    }
    let [one] = hits[..] else { bail!("{name}: expected 1 match, found {}", hits.len()) };
    Ok(one)
}

/// Guard the operator at `f`, tracking the first `copies` copies in its `span` bytes.
fn guard(core: &Image, f: usize, len: usize, span: usize, copies: usize, copy: usize) -> Result<()> {
    let calls = core.calls_in(f, span, copy)?;
    let Some(sites) = calls.as_slice().get(..copies) else { bail!("expected {copies} copies, found {}", calls.len()) };
    unwind::guard_operator(core, f, len, copy, sites)
}

pub(super) fn operators(cx: &Ctx, parts: &mut Parts<'_>) {
    let core = cx.core();
    let mut copy = None;
    for (name, forms, span, copies) in OPERATORS {
        parts.part(|| {
            let (f, len) = entry(core, name, forms)?;
            let at = match copy {
                Some(at) => at,
                None => {
                    let c = core.find_unique_in(f, span, ASSIGN_COPY, "list assignment's copy")?;
                    let at = core.call_target(c + ASSIGN_COPY_CALL)?;
                    unwind::release_value(core)?;
                    copy = Some(at);
                    at
                }
            };
            guard(core, f, len, span, copies, at)?;
            Ok(format!("{name} {}", core.report(&[f])))
        });
    }
}
