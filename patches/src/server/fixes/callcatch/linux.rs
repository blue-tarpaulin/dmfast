//! `callcatch`, Linux: the call by proc path is made between `trysearch`'s stubs. BYOND raises the error itself, from
//! its check after the call.

use super::super::trysearch::{self, Site, after_call, before_call, movable};
use crate::base::feature::Ctx;
use crate::base::{Result, bail};

/// The call by proc path of `call(obj, path)(args)`, 516.1660 on: push [x] ; push 12h (flags, `waitfor = 0`'s) ;
/// mov eax,[edx] ; push [eax+0Ch] ; push [eax+8] (usr) ; push edi (the result) ; call call_proc
const PATH_CALL: &str = "FF B5 ?? ?? ?? ?? 6A 12 8B 02 FF 70 0C FF 70 08 57 E8";
const CALL: usize = 17;
/// Before 516.1660, call_proc is inlined: mov ecx,12h ; mov [ebp-x],eax ; mov [ebp-y],cx ; movq [ebp-z],xmm1
const INLINED: &str = "B9 12 00 00 00 89 85 ?? ?? ?? ?? 66 89 8D ?? ?? ?? ?? 66 0F D6 8D ?? ?? ?? ??";
/// ... and then runs the new frame: mov edx,eax ; mov eax,edi (the result) ; mov dword [ebp-x],0 ; call
const RUN: &str = "89 C2 89 F8 C7 85 ?? ?? ?? ?? 00 00 00 00 E8";
const RUN_CALL: usize = 14;
/// How far after the flags the frame is run.
const RUN_SPAN: usize = 0xC0;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    // The call, and the stack it pops.
    let (call, popped) = if core.probe_all(PATH_CALL)?.is_empty() {
        let flags = core.find_unique(INLINED, "call by proc path")?;
        (core.find_unique_in(flags, RUN_SPAN, RUN, "call by proc path: frame run")? + RUN_CALL, 0)
    } else {
        (core.find_unique(PATH_CALL, "call by proc path")? + CALL, 4)
    };
    if trysearch::hook(cx)?.is_none() {
        bail!("BYOND's search goes past every call");
    }
    let moved = movable(core, call + 5)?;
    core.rely(call, 5 + moved)?;
    let site = Site { at: call, target: core.rel32(call + 1)?, moved, popped };
    core.retarget(call + 1, before_call(&site)?)?;
    core.jump(call + 5, moved, after_call(core, &site, false)?)?;
    Ok(core.report(&[call]))
}
