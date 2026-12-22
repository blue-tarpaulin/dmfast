//! `unwind`, Windows: each wrapper registers an SEH frame (listed in SafeSEH), whose handler releases on unwinding.

use std::arch::naked_asm;

use super::{GUARD, Guard, enter, enter_new, leave, record, release_held};
use crate::base::Result;
use crate::base::code::{self, Foreign};
use crate::base::image::Image;

/// The argument release loop: push ebp ; mov ebp,esp ; push esi ; mov esi,[ebp+0Ch] (count) ; test esi,esi ; je done ;
/// push edi ; mov edi,[ebp+8] (array) ; (loop:) ... push type ; dec esi ; push data ; zero the slot ; call release
const RELEASE_ARGS: &str = "55 8B EC 56 8B 75 0C 85 F6 74 ?? 57 8B 7D 08 90 8B 44 F7 FC 4E 50 8B 0C F7 51 C7 04 F7 00 \
                            00 00 00 C7 44 F7 04 00 00 00 00 E8";
/// Its release call.
const RELEASE_CALL: usize = 41;

pub(super) fn release_args(core: &Image) -> Result<usize> {
    core.find_unique(RELEASE_ARGS, "argument release")
}

pub(super) fn release_value(core: &Image, args: usize) -> Result<usize> {
    let call = core.haystack(args + RELEASE_CALL, 5)?;
    Ok((args + RELEASE_CALL + 5).wrapping_add(i32::from_le_bytes([call[1], call[2], call[3], call[4]]) as usize))
}

/// BYOND's copy of a value as a new list (cdecl, result in edx:eax).
pub(super) type CopyFn = unsafe extern "C" fn(u32, u32, u32, u32, u32) -> u64;

pub(super) static COPY: Foreign<CopyFn> = Foreign::new();

/// The copy a list operator makes, held by its guard.
pub(super) extern "C" fn tracked_copy(ty: u32, data: u32, a: u32, b: u32, c: u32) -> u64 {
    // SAFETY: BYOND's copy, with the arguments its caller passed. An error it raises unwinds this frame by SEH.
    let v = unsafe { COPY.get()(ty, data, a, b, c) };
    record(v as u32, (v >> 32) as u32);
    v
}

/// The SEH handler of the wrappers' frames: on the unwinding pass, release what the guard after the registration
/// holds. Never handles the exception.
///
/// # Safety
/// Called by Windows' exception dispatch with the exception record and the wrapper's registration.
unsafe extern "C" fn handler(exception: *const u32, frame: usize, _context: usize, _dispatcher: usize) -> u32 {
    // EXCEPTION_UNWINDING | EXCEPTION_EXIT_UNWIND, in ExceptionFlags.
    // SAFETY: the exception record, and the guard 8 bytes above the registration (the wrappers' layout).
    unsafe {
        if code::read::<u32>(exception as usize + 4) & 0x6 != 0 {
            release_held((frame + 8) as *mut Guard);
        }
    }
    1 // ExceptionContinueSearch
}

/// The wrapper's frame below ebp: the original at -4, eax and edx at -8 and -12, the guard, then the SEH
/// registration.
const FRAME: usize = 12 + GUARD;

/// Wraps a list operator (cdecl, up to 5 dwords of arguments, result in edx:eax), jumped to with ecx = the original.
#[unsafe(naked)]
pub(super) unsafe extern "C" fn guard_operator() {
    naked_asm!(
        ".safeseh {handler}",
        "push ebp",
        "mov ebp, esp",
        "sub esp, {frame}",
        "mov [ebp-4], ecx",
        "lea ecx, [{handler}]",
        "push ecx",
        "push dword ptr fs:[0]",
        "mov fs:[0], esp",
        "lea eax, [ebp-{frame}]",
        "push eax",
        "call {enter}",
        "add esp, 4",
        "push dword ptr [ebp+24]",
        "push dword ptr [ebp+20]",
        "push dword ptr [ebp+16]",
        "push dword ptr [ebp+12]",
        "push dword ptr [ebp+8]",
        "call dword ptr [ebp-4]",
        "add esp, 20",
        "mov [ebp-8], eax",
        "mov [ebp-12], edx",
        "lea eax, [ebp-{frame}]",
        "push eax",
        "call {leave}",
        "add esp, 4",
        "mov ecx, [ebp-{frame}-8]",
        "mov fs:[0], ecx",
        "mov eax, [ebp-8]",
        "mov edx, [ebp-12]",
        "mov esp, ebp",
        "pop ebp",
        "ret",
        handler = sym handler,
        enter = sym enter,
        leave = sym leave,
        frame = const FRAME,
    )
}

/// Wraps `new` (cdecl: result, args, count, flag), jumped to with ecx = the original.
#[unsafe(naked)]
pub(super) unsafe extern "C" fn guard_new() {
    naked_asm!(
        ".safeseh {handler}",
        "push ebp",
        "mov ebp, esp",
        "sub esp, {frame}",
        "mov [ebp-4], ecx",
        "lea ecx, [{handler}]",
        "push ecx",
        "push dword ptr fs:[0]",
        "mov fs:[0], esp",
        "push dword ptr [ebp+16]",
        "push dword ptr [ebp+12]",
        "lea eax, [ebp-{frame}]",
        "push eax",
        "call {enter}",
        "add esp, 12",
        "push dword ptr [ebp+20]",
        "push dword ptr [ebp+16]",
        "push dword ptr [ebp+12]",
        "push dword ptr [ebp+8]",
        "call dword ptr [ebp-4]",
        "add esp, 16",
        "mov [ebp-8], eax",
        "mov [ebp-12], edx",
        "lea eax, [ebp-{frame}]",
        "push eax",
        "call {release}",
        "add esp, 4",
        "mov ecx, [ebp-{frame}-8]",
        "mov fs:[0], ecx",
        "mov eax, [ebp-8]",
        "mov edx, [ebp-12]",
        "mov esp, ebp",
        "pop ebp",
        "ret",
        handler = sym handler,
        enter = sym enter_new,
        release = sym release_held,
        frame = const FRAME,
    )
}
