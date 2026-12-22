//! `spawncatch`, Windows: `spawn`'s call of the frame copy calls [`copy_without_try`].

use super::{COPY, TRY_AT, copy_without_try};
use crate::base::Result;
use crate::base::feature::Ctx;

/// `spawn`'s copy of the frame: cmp byte [eax+10h],22h ; je ; push esi ; push ecx (the frame) ; call copy ;
/// mov esi,eax ; add esp,4 ; mov [esi+delay],edi ; test edi,edi ; jns ; or byte [esi+4],14h ; push esi ; call run
const SPAWN_COPY: &str = "80 78 10 22 74 ?? 56 51 E8 ?? ?? ?? ?? 8B F0 83 C4 04 89 BE ?? 00 00 00 85 FF 79 ?? 80 4E \
                          04 14 56 E8";
const CALL: usize = 8;
/// In the copy, after the frame's own bytes: rep movsd ; mov edi,[ebp-x] ; mov esi,[edx+try]
const COPY_TRY: &str = "F3 A5 8B 7D ?? 8B 72 ??";
const TRY: usize = 7;
/// How far into the copy that is.
const COPY_SPAN: usize = 0x100;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let call = core.find_unique(SPAWN_COPY, "spawn's frame copy")? + CALL;
    let copy = core.call_target(call)?;
    let at = core.find_unique_in(copy, COPY_SPAN, COPY_TRY, "frame copy's try blocks")?;
    let try_at = usize::from(core.u8_at(at + TRY)?);
    core.retarget(call + 1, copy_without_try as extern "C" fn(usize) -> usize)?;
    COPY.set(copy);
    TRY_AT.commit(cx, try_at);
    Ok(core.report(&[call]))
}
