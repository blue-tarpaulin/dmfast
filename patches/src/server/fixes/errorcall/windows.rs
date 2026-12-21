//! `errorcall`, Windows: the runtime error handler's call of `world/Error` goes through [`call_error`].

use crate::base::code::{self, Foreign};
use crate::base::feature::Ctx;
use crate::base::sync::Installed;
use crate::base::{Result, ensure};

/// The call of `world/Error` and what follows it: push 16h ; push [eax+0Ch] ; push [eax+8] ; call call_proc ;
/// add word [depth],-32h (the headroom's end) ; push esi ; call release ; mov ecx,[running] ; add esp,30h ;
/// mov eax,[ending] ; (clear the in-error flag) ; test eax,eax ; je ran_on ; dec eax ; mov [ending],eax
const SITE: &str = "6A 16 FF 70 0C FF 70 08 E8 ?? ?? ?? ?? 66 83 05 ?? ?? ?? ?? CE 56 E8 ?? ?? ?? ?? 8B 0D ?? ?? ?? ?? \
                    83 C4 30 A1 ?? ?? ?? ?? ?? ?? ?? ?? 85 C0 74 ?? 48 A3";
const CALL: usize = 8;
/// The count's address in the `mov` that reads it and the one that writes it back.
const ENDING: usize = 37;
const ENDING_STORE: usize = 51;

/// BYOND's proc call as used here: cdecl with eleven arguments, the value in edx:eax.
type CallProc = unsafe extern "C-unwind" fn(u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32) -> u64;

struct Found {
    /// The count of procs to end.
    ending: usize,
    call: Foreign<CallProc>,
}

static FOUND: Installed<Found> = Installed::new();

/// In place of the call of `world/Error` (same arguments and result): the call with no procs to end, then the count
/// it had, or the one set during the call if larger.
unsafe extern "C-unwind" fn call_error(
    a: u32,
    b: u32,
    c: u32,
    d: u32,
    e: u32,
    f: u32,
    g: u32,
    h: u32,
    i: u32,
    j: u32,
    k: u32,
) -> u64 {
    let found = FOUND.get();
    // SAFETY: BYOND's count, found at install, used by its interpreter's thread, which is this one; the call is the
    // one the site made, with its arguments.
    unsafe {
        let ending = code::live_u32(found.ending);
        code::write::<u32>(found.ending, 0);
        let value = found.call.get()(a, b, c, d, e, f, g, h, i, j, k);
        code::write(found.ending, code::live_u32(found.ending).max(ending));
        value
    }
}

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let site = core.find_unique(SITE, "world/Error call")?;
    let ending = core.u32_at(site + ENDING)?;
    ensure!(core.u32_at(site + ENDING_STORE)? == ending, "world/Error call: not the count of procs to end");
    let call = Foreign::at(core.call_target(site + CALL)?);
    FOUND.commit(cx, Found { ending: ending as usize, call });
    core.retarget(site + CALL + 1, call_error as *const ())?;
    Ok(core.report(&[site + CALL]))
}
