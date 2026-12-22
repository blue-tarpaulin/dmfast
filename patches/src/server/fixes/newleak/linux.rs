//! `newleak`, Linux: `new` runs inside a guard holding its args, which its New() call lets go.

use crate::base::feature::Ctx;
use crate::base::{Result, bail, ensure};
use crate::server::fixes::unwind;

/// Its call of New() with the args: push [..] ; push [..] ; push ebp ; call call_proc ; add esp,2Ch
const NEW_CALL: &str = "FF 74 24 ?? FF 74 24 ?? 55 E8 ?? ?? ?? ?? 83 C4 2C";
const NEW_CALL_AT: usize = 9;
/// `new(result, args, count, flag)`, at most this far before that call: push ebp ; push edi ; push esi ; push ebx ;
/// sub esp,5Ch ; mov eax,[running] ; then its four args
const NEW: &str = "55 57 56 53 83 EC 5C A1 ?? ?? ?? ?? 8B ?? 24 ?? 8B ?? 24 ?? 8B ?? 24 ?? 8B ?? 24";
const BEFORE: usize = 0x400;
const NEW_SPAN: usize = 0x880;
/// An alist's construction, which takes the args: movzx edx,dl ; push edx ; mov edx,eax ; mov eax,ebp ; push esi ;
/// call construct
const ALIST: &str = "0F B6 D2 52 89 C2 89 E8 56 E8 ?? ?? ?? ?? 83 C4 10";
const ALIST_CALL: usize = 9;
const ALIST_SPAN: usize = 0xA80;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let call = core.find_unique(NEW_CALL, "new's New() call")?;
    let hits = core.find_in(call - BEFORE, BEFORE, NEW)?;
    let Some(&new) = hits.as_slice().last() else { bail!("new: no entry") };
    let alist = core.find_unique_in(new, ALIST_SPAN, ALIST, "new's alist construction")? + ALIST_CALL;
    let sites = [call + NEW_CALL_AT, alist];
    let proc_call = core.call_target(sites[0])?;
    ensure!(core.calls_in(new, NEW_SPAN, proc_call)?.len() == 1, "new: more than one New() call");
    unwind::release_args(core)?;
    for site in sites {
        unwind::disarm(core, site)?;
    }
    unwind::guard_new(core, new)?;
    Ok(core.report(&[new]))
}
