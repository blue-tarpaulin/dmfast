//! `unwind`, Linux: each wrapper's unwind information names a personality, which releases on the cleanup pass.

use std::arch::naked_asm;
use std::ffi::c_void;

use super::{GUARD, Guard, enter, enter_new, leave, record, release_held};
use crate::base::Result;
use crate::base::code::Foreign;
use crate::base::image::Image;

/// The argument release loop: push esi ; push ebx ; sub esp,14h ; mov eax,[count] ; mov esi,[array] ; test eax,eax ;
/// je done ; lea ebx,[eax-1] ; (loop:) load the slot ; zero it ; call release ; add esp,10h ; cmp ebx,-1 ; jne loop
const RELEASE_ARGS: &str = "56 53 83 EC 14 8B 44 24 24 8B 74 24 20 85 C0 74 ?? 8D 58 FF";
/// The loop's end, after the release call: add esp,10h ; cmp ebx,-1 ; jne
const LOOP_END: &[u8] = &[0x83, 0xC4, 0x10, 0x83, 0xFB, 0xFF, 0x75];
const LOOP_SPAN: usize = 0x60;

pub(super) fn release_args(core: &Image) -> Result<usize> {
    core.find_unique(RELEASE_ARGS, "argument release")
}

pub(super) fn release_value(core: &Image, args: usize) -> Result<usize> {
    let code = core.haystack(args, LOOP_SPAN)?;
    let end = code.windows(LOOP_END.len()).position(|w| w == LOOP_END).ok_or("argument release: no loop end")?;
    let call = end.checked_sub(5).filter(|&c| code[c] == 0xE8).ok_or("argument release: no release call")?;
    let rel = i32::from_le_bytes([code[call + 1], code[call + 2], code[call + 3], code[call + 4]]);
    Ok((args + end).wrapping_add(rel as usize))
}

/// BYOND's copy of a value as a new list: (result address, type, data, 1, 0, 0), popping the result's address.
pub(super) type CopyFn = unsafe extern "C" fn();

pub(super) static COPY: Foreign<CopyFn> = Foreign::new();

/// Record the copy at `out`.
extern "C" fn record_copy(out: *const [u32; 2]) {
    // SAFETY: the copy's result, which BYOND just wrote.
    let [ty, data] = unsafe { *out };
    record(ty, data);
}

/// The copy a list operator makes, held by its guard; with unwind information for errors the copy raises.
#[unsafe(naked)]
pub(super) unsafe extern "C" fn tracked_copy() {
    naked_asm!(
        ".cfi_startproc",
        "push ebp",
        ".cfi_def_cfa_offset 8",
        ".cfi_offset ebp, -8",
        "mov ebp, esp",
        ".cfi_def_cfa_register ebp",
        "push dword ptr [ebp+28]",
        "push dword ptr [ebp+24]",
        "push dword ptr [ebp+20]",
        "push dword ptr [ebp+16]",
        "push dword ptr [ebp+12]",
        "push dword ptr [ebp+8]",
        "call dword ptr [{copy}]", // pops the result's address
        "add esp, 20",
        "sub esp, 12",
        "push dword ptr [ebp+8]",
        "call {record}",
        "mov eax, [ebp+8]",
        "mov esp, ebp",
        "pop ebp",
        ".cfi_def_cfa esp, 4",
        "ret 4",
        ".cfi_endproc",
        copy = sym COPY,
        record = sym record_copy,
    )
}

unsafe extern "C" {
    fn _Unwind_GetGR(context: *mut c_void, index: i32) -> usize;
}

/// The wrappers' frame below ebp: the original at -4, eax and edx at -8 and -12, then the guard.
const FRAME: usize = 12 + GUARD;
// At the calls, esp is 16-byte aligned: ebp is 8 below a multiple of 16.
const _: () = assert!(FRAME % 16 == 8);
/// ebp's DWARF number on i386.
const EBP: i32 = 5;
const CLEANUP_PHASE: i32 = 2;
const CONTINUE_UNWIND: i32 = 8;

/// The personality of the wrappers' frames: on the cleanup pass, release what the frame's guard holds. Never handles
/// the exception.
///
/// # Safety
/// Called by the unwinder for a wrapper's frame.
unsafe extern "C" fn personality(
    _version: i32,
    actions: i32,
    _class: u64,
    _exception: *mut c_void,
    context: *mut c_void,
) -> i32 {
    if actions & CLEANUP_PHASE != 0 {
        // SAFETY: the context of a wrapper's frame, whose ebp holds the guard below it.
        unsafe { release_held((_Unwind_GetGR(context, EBP) - FRAME) as *mut Guard) };
    }
    CONTINUE_UNWIND
}

/// Wraps a list operator (two args in eax and edx, up to 4 dwords on the stack, result in eax), jumped to with
/// ecx = the original.
#[unsafe(naked)]
pub(super) unsafe extern "C" fn guard_operator() {
    naked_asm!(
        ".cfi_startproc",
        ".cfi_personality 0x1b, {personality}", // pc-relative
        "push ebp",
        ".cfi_def_cfa_offset 8",
        ".cfi_offset ebp, -8",
        "mov ebp, esp",
        ".cfi_def_cfa_register ebp",
        "sub esp, {frame}",
        "mov [ebp-4], ecx",
        "mov [ebp-8], eax",
        "mov [ebp-12], edx",
        "lea eax, [ebp-{frame}]",
        "sub esp, 12",
        "push eax",
        "call {enter}",
        "add esp, 16",
        "push dword ptr [ebp+20]",
        "push dword ptr [ebp+16]",
        "push dword ptr [ebp+12]",
        "push dword ptr [ebp+8]",
        "mov eax, [ebp-8]",
        "mov edx, [ebp-12]",
        "call dword ptr [ebp-4]",
        "add esp, 16",
        "mov [ebp-8], eax",
        "mov [ebp-12], edx",
        "lea eax, [ebp-{frame}]",
        "sub esp, 12",
        "push eax",
        "call {leave}",
        "mov eax, [ebp-8]",
        "mov edx, [ebp-12]",
        "mov esp, ebp",
        "pop ebp",
        ".cfi_def_cfa esp, 4",
        "ret",
        ".cfi_endproc",
        personality = sym personality,
        enter = sym enter,
        leave = sym leave,
        frame = const FRAME,
    )
}

/// Wraps `new` (cdecl: result, args, count, flag), jumped to with ecx = the original.
#[unsafe(naked)]
pub(super) unsafe extern "C" fn guard_new() {
    naked_asm!(
        ".cfi_startproc",
        ".cfi_personality 0x1b, {personality}", // pc-relative
        "push ebp",
        ".cfi_def_cfa_offset 8",
        ".cfi_offset ebp, -8",
        "mov ebp, esp",
        ".cfi_def_cfa_register ebp",
        "sub esp, {frame}",
        "mov [ebp-4], ecx",
        "lea eax, [ebp-{frame}]",
        "sub esp, 4",
        "push dword ptr [ebp+16]",
        "push dword ptr [ebp+12]",
        "push eax",
        "call {enter}",
        "add esp, 16",
        "push dword ptr [ebp+20]",
        "push dword ptr [ebp+16]",
        "push dword ptr [ebp+12]",
        "push dword ptr [ebp+8]",
        "call dword ptr [ebp-4]",
        "add esp, 16",
        "mov [ebp-8], eax",
        "mov [ebp-12], edx",
        "lea eax, [ebp-{frame}]",
        "sub esp, 12",
        "push eax",
        "call {release}",
        "mov eax, [ebp-8]",
        "mov edx, [ebp-12]",
        "mov esp, ebp",
        "pop ebp",
        ".cfi_def_cfa esp, 4",
        "ret",
        ".cfi_endproc",
        personality = sym personality,
        enter = sym enter_new,
        release = sym release_held,
        frame = const FRAME,
    )
}
