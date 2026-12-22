//! `overloadcatch`, Windows: calls of BYOND's overload call go through `trysearch`'s stub, which raises a passed-on
//! error where the overload call raises its own abort.

use super::super::trysearch;
use crate::base::feature::Ctx;
use crate::base::{Result, bail, ensure};

/// BYOND's overload call (cdecl: usr, flags, proc, 0, src, args, count; returns the value in edx:eax), which adds
/// the `waitfor = 0` flag: push ebp ; mov ebp,esp ; sub esp,14h ; mov al,[ebp+10h] ; ... ; or al,10h ; ... ; call
const CALL: &str = "55 8B EC 83 EC 14 8A 45 10 6A 00 6A 00 FF 75 28 0C 10 FF 75 24 0F B6 C0 FF 75 20 FF 75 1C FF 75 18 \
                    FF 75 14 50 FF 75 0C FF 75 08 E8";
/// A stand-in `try` around a call (`operator""`'s, which keeps its errors): mov eax,[ecx+try] ;
/// mov [ebp-x],eax ; lea eax,[ebp-y] ; mov [ecx+try],eax
const STAND_IN: &str = "8B 41 ?? 89 45 ?? 8D 45 ?? 89 41";
/// How far before its overload call a stand-in `try` is.
const STAND_IN_SPAN: usize = 0x80;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let Some(search) = trysearch::hook(cx)? else { bail!("BYOND's search goes past every call") };
    trysearch::pass_on(cx)?;
    let call = core.find_unique(CALL, "overload call")?;
    let stand_ins = core.probe_all(STAND_IN)?;
    let mut text = vec![];
    let mut sites = vec![];
    for &site in core.probe_calls_to(call)?.iter() {
        if let Some(&at) = stand_ins.iter().find(|&&at| at < site && site - at < STAND_IN_SPAN) {
            // operator"": its stand-in `try` is the running frame's.
            ensure!(usize::from(core.u8_at(at + 2)?) == search.try_at, "operator\"\" call: another try slot");
            text.push(site);
        } else if !core.claimed(site, 5) {
            sites.push(site);
        }
    }
    ensure!(text.len() == 1, "operator\"\" call: {} candidates", text.len());
    ensure!(!sites.is_empty(), "no overload calls");
    let stub = trysearch::call_stub(call, 9)?;
    for &site in &sites {
        core.rely(site, 5)?;
        core.retarget(site + 1, stub)?;
    }
    Ok(format!("{} ({} overload calls)", core.report(&[call]), sites.len()))
}
