//! `importfile`, Linux: the parser's file record resolves its path through [`resolve_stub`].

use std::arch::naked_asm;

use crate::base::Result;
use crate::base::code::Addr;
use crate::base::feature::Ctx;

/// A file record's real path: mov eax,[compiler] ; add esp,0Ch ; lea esi,[ebp-x] ; sub eax,-80h (its cache of
/// directory listings) ; push eax ; mov eax,[ebp+0Ch] ; push [eax] (the name) ; push esi (the result) ;
/// call resolve
const RECORD: &str = "A1 ?? ?? ?? ?? 83 C4 0C 8D 75 ?? 83 E8 80 50 8B 45 0C FF 30 56 E8";
const RESOLVE_CALL: usize = 21;
/// The cache's offset in the compiler, so the cache passed when there is no compiler.
const NO_COMPILER: u32 = 0x80;

/// BYOND's resolver: (result, name, cache or null); it pops the result's address itself.
static RESOLVE: Addr = Addr::new();

/// [`RESOLVE`], with no cache where there's no compiler to hold one.
#[unsafe(naked)]
unsafe extern "C" fn resolve_stub() {
    naked_asm!(
        "cmp dword ptr [esp + 12], {no_compiler}",
        "jne 2f",
        "mov dword ptr [esp + 12], 0",
        "2:",
        "jmp dword ptr [{resolve}]",
        no_compiler = const NO_COMPILER,
        resolve = sym RESOLVE,
    )
}

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let call = core.find_unique(RECORD, "parser's file record")? + RESOLVE_CALL;
    RESOLVE.set(core.call_target(call)?);
    core.retarget(call + 1, resolve_stub as *const ())?;
    Ok(core.report(&[call]))
}
