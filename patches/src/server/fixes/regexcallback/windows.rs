//! `regexcallback`, Windows: the constructor call of the callback's result builder first switches `Replace()`'s pattern
//! register (ebx) to its copy.

use super::{ID, TYPE, before_callback};
use crate::base::Result;
use crate::base::code::Stub;
use crate::base::feature::Ctx;

/// cmp [callback],0FFFFh ; je text ; lea ecx,[builder] ; call constructor ; xor edi,edi ; mov byte [ebp-4],2 ;
/// xor esi,esi (the groups follow).
const SITE: &str = "81 BD ?? ?? ?? ?? FF FF 00 00 0F 84 ?? ?? ?? ?? 8D 8D ?? ?? ?? ?? E8 ?? ?? ?? ?? 33 FF C6 45 FC \
                    02 33 F6";
const CALL: usize = 22;
/// The groups: mov ecx,[ebx+esi*4] ; test ecx,ecx ; je ; mov eax,[ebx+esi*4+28h].
const GROUPS: &str = "8B 0C B3 85 C9 74 ?? 8B 44 B3 28";
/// The callback's call: push 0 ; push 0 ; push edi ; lea edx,[args] ; push edx ; push [src id] ; push [src type] ;
/// push 0 ; push [callback] ; push 12h ; push eax ; push ecx ; call.
const CALLBACK: &str = "6A 00 6A 00 57 8D 55 ?? 52 FF B5 ?? ?? ?? ?? FF B5 ?? ?? ?? ?? 6A 00 FF B5 ?? ?? ?? ?? 6A 12 \
                        50 51 E8";

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let at = core.find_unique(SITE, "regex Replace() callback")?;
    core.find_unique_in(at, 0x40, GROUPS, "regex Replace() groups")?;
    let call = core.find_unique_in(at, 0x180, CALLBACK, "regex Replace() callback call")?;
    let mut stub = Stub::new();
    stub.bytes(&[0x51]) // push ecx
        .bytes_u32(&[0x8D, 0x85], core.u32_at(call + ID)?, &[0x50]) // lea eax,[src id] ; push eax
        .bytes_u32(&[0x8D, 0x85], core.u32_at(call + TYPE)?, &[0x50]) // lea eax,[src type] ; push eax
        .bytes(&[0x55, 0x53]) // push ebp ; push ebx
        .call(before_callback as unsafe extern "C" fn(*const u32, usize, *mut u32, *mut u32) -> *const u32)
        .bytes(&[0x83, 0xC4, 0x10, 0x8B, 0xD8, 0x59]) // add esp,10h ; mov ebx,eax ; pop ecx
        .jmp(core.call_target(at + CALL)?);
    super::prepare(cx)?;
    core.retarget(at + CALL + 1, stub.exec()?)?;
    Ok(core.report(&[at]))
}
