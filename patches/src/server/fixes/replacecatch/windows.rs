//! `replacecatch`, Windows: the two replacement calls (a regex's and a text's) go through `trysearch`'s stub, which
//! raises a passed-on error where they return.

use super::super::trysearch;
use crate::base::feature::Ctx;
use crate::base::{Result, ensure};

/// The regex replacement's call of the proc: push 0 ; push [count] ; push 12h (flags, `waitfor = 0`'s) ; push usr ;
/// push usr ; call
const REGEX_CALL: &str = "6A 00 FF B5 ?? ?? ?? ?? 6A 12 50 51 E8";
const REGEX_AT: usize = 12;
/// The text replacement's: push 0 ; push [x] ; mov eax,[eax] ; push 12h ; mov [ebp-x],edi ; push usr ; push usr ; call
const TEXT_CALL: &str = "6A 00 FF 75 ?? 8B 00 6A 12 89 7D ?? FF 70 0C FF 70 08 E8";
const TEXT_AT: usize = 18;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let regex = core.find_unique(REGEX_CALL, "regex replacement's call")? + REGEX_AT;
    let text = core.find_unique(TEXT_CALL, "text replacement's call")? + TEXT_AT;
    let target = core.call_target(regex)?;
    ensure!(core.call_target(text)? == target, "replacement calls: different targets");
    trysearch::hook(cx)?;
    trysearch::pass_on(cx)?;
    let stub = trysearch::call_stub(target, 11)?;
    for call in [regex, text] {
        core.retarget(call + 1, stub)?;
    }
    Ok(core.report(&[regex, text]))
}
