//! `callcatch`, Windows: the call by proc path goes through `trysearch`'s stub.

use super::super::trysearch;
use crate::base::feature::Ctx;
use crate::base::{Result, bail};

/// The call by proc path of `call(obj, path)(args)`: push 0 ; push [args] ; push 12h (flags, `waitfor = 0`'s) ;
/// push usr ; push usr ; call call_proc
const PATH_CALL: &str = "6A 00 FF B5 ?? ?? ?? ?? 6A 12 FF 70 0C FF 70 08 E8";
const CALL: usize = 16;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let call = core.find_unique(PATH_CALL, "call by proc path")? + CALL;
    if trysearch::hook(cx)?.is_none() {
        bail!("BYOND's search goes past every call");
    }
    trysearch::pass_on(cx)?;
    core.retarget(call + 1, trysearch::call_stub(core.call_target(call)?, 11)?)?;
    Ok(core.report(&[call]))
}
