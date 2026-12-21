//! `errorcall`, Linux: the runtime error handler's call of `world/Error` goes through [`call_error`].

use std::arch::naked_asm;

use crate::base::code::Addr;
use crate::base::feature::Ctx;
use crate::base::{Result, ensure};

/// The call of `world/Error` and what follows it: push 16h ; call call_proc ; sub word [depth],32h (the headroom's
/// end) ; add esp,14h ; push ebx ; call release ; mov eax,[running] ; add esp,10h ; (clear the in-error flag) ;
/// mov eax,[ending] ; test eax,eax ; je ran_on ; sub eax,1 ; mov [ending],eax
const SITE: &str = "6A 16 E8 ?? ?? ?? ?? 66 83 2D ?? ?? ?? ?? 32 83 C4 14 53 E8 ?? ?? ?? ?? A1 ?? ?? ?? ?? 83 C4 10 \
                    ?? ?? ?? ?? A1 ?? ?? ?? ?? 85 C0 0F 84 ?? ?? ?? ?? 83 E8 01 A3";
const CALL: usize = 2;
/// The count's address in the `mov` that reads it and the one that writes it back.
const ENDING: usize = 37;
const ENDING_STORE: usize = 53;

/// The count of procs to end, and BYOND's proc call.
static ENDING_COUNT: Addr = Addr::new();
static CALL_PROC: Addr = Addr::new();

/// In place of the call of `world/Error`, BYOND's regparm proc call (the value's address in eax, two arguments in edx
/// and ecx, eight on the stack): the call with no procs to end, then the count it had, or the one set during the call
/// if larger.
#[unsafe(naked)]
unsafe extern "C" fn call_error() {
    naked_asm!(
        ".cfi_startproc",
        "push ebp",
        ".cfi_def_cfa_offset 8",
        ".cfi_offset ebp, -8",
        "mov ebp, esp",
        ".cfi_def_cfa_register ebp",
        "push eax",
        "mov eax, dword ptr [{ending}]",
        "push dword ptr [eax]",
        "mov dword ptr [eax], 0",
        "push dword ptr [ebp + 36]",
        "push dword ptr [ebp + 32]",
        "push dword ptr [ebp + 28]",
        "push dword ptr [ebp + 24]",
        "push dword ptr [ebp + 20]",
        "push dword ptr [ebp + 16]",
        "push dword ptr [ebp + 12]",
        "push dword ptr [ebp + 8]",
        "mov eax, dword ptr [ebp - 4]",
        "call dword ptr [{call}]",
        "add esp, 32",
        "pop ecx",
        "mov edx, dword ptr [{ending}]",
        "cmp dword ptr [edx], ecx",
        "jae 2f",
        "mov dword ptr [edx], ecx",
        "2:",
        "leave",
        ".cfi_def_cfa esp, 4",
        "ret",
        ".cfi_endproc",
        ending = sym ENDING_COUNT,
        call = sym CALL_PROC,
    )
}

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let site = core.find_unique(SITE, "world/Error call")?;
    let ending = core.u32_at(site + ENDING)?;
    ensure!(core.u32_at(site + ENDING_STORE)? == ending, "world/Error call: not the count of procs to end");
    ENDING_COUNT.set(ending as usize);
    CALL_PROC.set(core.call_target(site + CALL)?);
    core.retarget(site + CALL + 1, call_error as *const ())?;
    Ok(core.report(&[site + CALL]))
}
