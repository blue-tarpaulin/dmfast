//! `replacecatch`, Linux: the two replacement calls (a regex's and a text's) are made between `trysearch`'s stubs,
//! which raise a passed-on error as if the call had thrown it.

use super::super::trysearch::{self, Site, after_call, before_call, movable};
use crate::base::Result;
use crate::base::feature::Ctx;

/// The regex replacement's call of the proc: push 12h (flags, `waitfor = 0`'s) ; push [eax+4] ; push [eax] (usr) ;
/// lea eax,[ebp-x] ; push eax (the result) ; call
const REGEX_CALL: &str = "6A 12 FF 70 04 FF 30 8D 85 ?? ?? ?? ?? 50 E8";
const REGEX_AT: usize = 14;
/// The text replacement's (regparm): push [src] ; push [src] ; mov ecx,edx ; mov edx,eax ; mov eax,esi ; push 0 ;
/// push [x] ; push 12h ; call. 515's passes no 0.
const TEXT_CALL: &str = "FF 35 ?? ?? ?? ?? FF 35 ?? ?? ?? ?? 89 D1 89 C2 89 F0 6A 00 FF B5 ?? ?? ?? ?? 6A 12 E8";
const TEXT_AT: usize = 28;
const TEXT_CALL_515: &str = "FF 35 ?? ?? ?? ?? FF 35 ?? ?? ?? ?? 89 D1 89 C2 89 F0 FF B5 ?? ?? ?? ?? 6A 12 E8";
const TEXT_AT_515: usize = 26;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let regex = core.find_unique(REGEX_CALL, "regex replacement's call")? + REGEX_AT;
    let (ida, at) =
        if core.probe_all(TEXT_CALL)?.is_empty() { (TEXT_CALL_515, TEXT_AT_515) } else { (TEXT_CALL, TEXT_AT) };
    let text = core.find_unique(ida, "text replacement's call")? + at;
    trysearch::hook(cx)?;
    trysearch::pass_on(cx)?;
    // Each call, and the stack it pops.
    for (call, popped) in [(regex, 4), (text, 0)] {
        let moved = movable(core, call + 5)?;
        core.rely(call, 5 + moved)?;
        let site = Site { at: call, target: core.rel32(call + 1)?, moved, popped };
        core.retarget(call + 1, before_call(&site)?)?;
        core.jump(call + 5, moved, after_call(core, &site, true)?)?;
    }
    Ok(core.report(&[regex, text]))
}
