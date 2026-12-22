//! `regexcallback`, Linux: the constructor call of the callback's result builder first switches `Replace()`'s pattern
//! register (edi) to its copy.

use super::{ID, TYPE, before_callback};
use crate::base::Result;
use crate::base::code::Stub;
use crate::base::feature::Ctx;

/// cmp [callback],0FFFFh ; mov ebx,1 ; je text ; sub esp,0Ch ; lea eax,[builder] ; push eax ; call constructor.
const SITE: &str = "81 BD ?? ?? ?? ?? FF FF 00 00 BB 01 00 00 00 0F 84 ?? ?? ?? ?? 83 EC 0C 8D 45 ?? 50 E8";
const CALL: usize = 28;
/// The groups: mov eax,[edi+ebx*4-4] ; lea esi,[ebx-1] ; test eax,eax ; je ; mov edx,[edi+ebx*4+24h].
const GROUPS: &str = "8B 44 9F FC 8D 73 FF 85 C0 74 ?? 8B 54 9F 24";
/// The callback's call: lea edx,[args] ; push 0 ; push 0 ; push ecx ; push edx ; push [src id] ; push [src type] ;
/// push 0 ; push [callback] ; push 12h ; push [eax+4] ; push [eax].
const CALLBACK: &str = "8D 55 ?? 6A 00 6A 00 51 52 FF B5 ?? ?? ?? ?? FF B5 ?? ?? ?? ?? 6A 00 FF B5 ?? ?? ?? ?? 6A 12 \
                        FF 70 04 FF 30";

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let at = core.find_unique(SITE, "regex Replace() callback")?;
    core.find_unique_in(at, 0xC0, GROUPS, "regex Replace() groups")?;
    let call = core.find_unique_in(at, 0x180, CALLBACK, "regex Replace() callback call")?;
    let mut stub = Stub::new();
    stub.bytes(&[0x83, 0xEC, 0x0C]) // sub esp,0Ch
        .bytes_u32(&[0x8D, 0x85], core.u32_at(call + ID)?, &[0x50]) // lea eax,[src id] ; push eax
        .bytes_u32(&[0x8D, 0x85], core.u32_at(call + TYPE)?, &[0x50]) // lea eax,[src type] ; push eax
        .bytes(&[0x55, 0x57]) // push ebp ; push edi
        .call(before_callback as unsafe extern "C" fn(*const u32, usize, *mut u32, *mut u32) -> *const u32)
        .bytes(&[0x8B, 0xF8, 0x83, 0xC4, 0x1C]) // mov edi,eax ; add esp,1Ch
        .jmp(core.call_target(at + CALL)?);
    super::prepare(cx)?;
    core.retarget(at + CALL + 1, stub.exec()?)?;
    Ok(core.report(&[at]))
}
