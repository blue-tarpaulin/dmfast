//! `newleak`, Windows: `new` runs inside a guard holding its args, which its New() calls let go.

use crate::base::feature::Ctx;
use crate::base::{Result, ensure};
use crate::server::fixes::unwind;

/// `new(result, args, count, flag)`: push ebp ; mov ebp,esp ; mov eax,[running] ; sub esp,x ; test eax,eax ; je ;
/// mov eax,[eax] ; add eax,8 ; jmp ; mov eax,offset null ; cmp byte [flag],0 ; mov ecx,[eax] ; push esi ; ...
const NEW: &str = "55 8B EC A1 ?? ?? ?? ?? 83 EC ?? 85 C0 74 07 8B 00 83 C0 08 EB 05 B8 ?? ?? ?? ?? 80 3D ?? ?? ?? ?? \
                   00 8B 08 56 89 4D FC";
const NEW_SPAN: usize = 0x800;
/// Its end for a datum: the call of New() with the args, by flag (arglist or not).
const NEW_CALLS: &str = "6A 00 6A 00 0F B7 C0 50 53 FF 77 04 FF 37 6A 03 74 ?? 6A 0E 56 52 E8 ?? ?? ?? ?? 83 C4 28 5B \
                         5F 5E 8B E5 5D C3 6A 06 56 52 E8";
const NEW_CALL: [usize; 2] = [22, 41];
/// An alist's construction, which takes the args: ... call ref ; add esp,0Ch ; push eax ; call construct
const ALIST: &str = "51 50 53 6A 55 FF 77 04 FF 37 E8 ?? ?? ?? ?? 83 C4 0C 50 E8";
const ALIST_CALL: usize = 19;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let new = core.find_unique(NEW, "new")?;
    let calls = core.find_unique_in(new, NEW_SPAN, NEW_CALLS, "new's New() calls")?;
    let alist = core.find_unique_in(new, NEW_SPAN, ALIST, "new's alist construction")? + ALIST_CALL;
    let sites = [calls + NEW_CALL[0], calls + NEW_CALL[1], alist];
    let proc_call = core.call_target(sites[0])?;
    ensure!(
        core.call_target(sites[1])? == proc_call
            && core.calls_in(new, NEW_SPAN, proc_call)?.len() == 2
            && core.calls_in(new, NEW_SPAN, core.call_target(alist)?)?.len() == 1,
        "new: its calls that take the args are not as expected"
    );
    unwind::release_args(core)?;
    for site in sites {
        unwind::disarm(core, site)?;
    }
    unwind::guard_new(core, new)?;
    Ok(core.report(&[new]))
}
