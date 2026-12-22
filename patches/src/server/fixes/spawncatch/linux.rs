//! `spawncatch`, Linux: `spawn`'s call of the frame copy (regparm: the frame in eax) calls [`copy_stub`].

use std::arch::naked_asm;

use super::{COPY, TRY_AT, copy_without_try};
use crate::base::Result;
use crate::base::code::Addr;
use crate::base::feature::Ctx;

/// `spawn`'s copy of the frame: mov eax,esi (the frame) ; call copy ; mov [eax+delay],edi ; mov ebx,eax ;
/// test edi,edi ; js (run it now)
const SPAWN_COPY: &str = "89 F0 E8 ?? ?? ?? ?? 89 B8 ?? 00 00 00 89 C3 85 FF 0F 88";
const CALL: usize = 2;
/// In the copy, after the frame's own bytes: rep movsd ; mov esi,[esp+8] ; mov dword [eax+28h],0 ; lea edi,[eax+try] ;
/// mov dword [eax+2Ch],0 ; mov esi,[esi+try] ; mov [eax],ebp ; test esi,esi ; je
const COPY_TRY: &str = "F3 A5 8B 74 24 08 C7 40 28 00 00 00 00 8D 78 ?? C7 40 2C 00 00 00 00 8B 76 ?? 89 28 85 F6 74";
const TRY: usize = 25;
/// How far into the copy that is.
const COPY_SPAN: usize = 0x200;

/// BYOND's frame copy.
static COPY_FN: Addr = Addr::new();

/// In place of `spawn`'s call of the frame copy: [`copy_without_try`].
#[unsafe(naked)]
unsafe extern "C" fn copy_stub() {
    naked_asm!(
        "sub esp, 8",
        "push eax",
        "call {copy}",
        "add esp, 12",
        "ret",
        copy = sym copy_without_try,
    )
}

/// The frame copy, called as cdecl.
#[unsafe(naked)]
unsafe extern "C" fn copy_cdecl(_frame: usize) -> usize {
    naked_asm!("mov eax, dword ptr [esp + 4]", "jmp dword ptr [{copy}]", copy = sym COPY_FN)
}

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let call = core.find_unique(SPAWN_COPY, "spawn's frame copy")? + CALL;
    let copy = core.call_target(call)?;
    let at = core.find_unique_in(copy, COPY_SPAN, COPY_TRY, "frame copy's try blocks")?;
    let try_at = usize::from(core.u8_at(at + TRY)?);
    core.retarget(call + 1, copy_stub as unsafe extern "C" fn())?;
    COPY_FN.set(copy);
    COPY.set(copy_cdecl as unsafe extern "C" fn(usize) -> usize);
    TRY_AT.commit(cx, try_at);
    Ok(core.report(&[call]))
}
