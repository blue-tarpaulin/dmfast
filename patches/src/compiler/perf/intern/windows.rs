//! `internidx` and `rebuild`, Windows: byondcore's intern (thiscall) jumps at entry to [`intern_stub`], and each of
//! its inlined rebuild checks to a stub asking [`should_rebuild`].

use std::arch::naked_asm;

use super::{COUNT, init_index, init_rebuild, lookup, record, root_offset, should_rebuild};
use crate::base::code::{Addr, Cond, Stub, trampoline};
use crate::base::feature::Ctx;
use crate::base::{Result, ensure};

/// The intern: SEH prologue, then mov [ebp-10h],ecx ; mov esi,[ecx+root] ; lea eax,[ecx+root] ; mov ecx,[ebp+8] ;
/// mov ebx,eax ; mov [ebp-14h],eax ; test esi,esi ; je (the tree root's offset varies by build)
const INTERN: &str = "55 8B EC 6A FF 68 ?? ?? ?? ?? 64 A1 00 00 00 00 50 83 EC 1C 53 56 57 A1 ?? ?? ?? ?? 33 C5 50 \
                      8D 45 F4 64 A3 00 00 00 00 89 4D F0 8B B1 ?? ?? 00 00 8D 81 ?? ?? 00 00 8B 4D 08 8B D8 \
                      89 45 EC 85 F6 74";
/// The intern's two reads of the tree root's offset.
const ROOT_READ: usize = 45;
const ROOT_LEA: usize = 51;
/// The moved entry: push ebp ; mov ebp,esp ; push -1 ; push handler.
const ENTRY: usize = 10;

/// After an insert: inc dword [ebx+count] ; cmp byte [ebx+count],0 ; jne skip ; xor ebx,ebx (the rebuild). Inlined in
/// the intern and in the keyword table's setup.
const CHECK: &str = "FF 83 ?? ?? 00 00 80 BB ?? ?? 00 00 00 0F 85 ?? ?? ?? ?? 33 DB";
/// The two offsets of the count in it.
const COUNT_INC: usize = 2;
const COUNT_CMP: usize = 8;
/// The replaced `cmp ; jne`, followed by the rebuild.
const CMP: usize = 6;
const JNE: usize = 13;
const CHECK_END: usize = 19;

/// BYOND's intern: its moved entry, then the rest.
static ORIGINAL: Addr = Addr::new();

/// Replaces the intern (thiscall: ecx = table, [esp+4] = string; returns the id, pops 4). BYOND's runs from asm, so
/// no Rust frame is on the stack if it throws.
///
/// # Safety
/// Only jumped to from the intern's entry.
#[unsafe(naked)]
unsafe extern "C" fn intern_stub() {
    naked_asm!(
        "push ecx",
        "push dword ptr [esp + 8]",
        "push ecx",
        "call {lookup}",
        "add esp, 8",
        "pop ecx",
        "test eax, eax",
        "jz 2f",
        "ret 4",
        "2:",
        // [esp] = ret, [esp+4] = string
        "push ecx",
        "push dword ptr [esp + 8]",
        "call dword ptr [{original}]",
        "pop ecx",
        // [esp] = ret, [esp+4] = string
        "push eax",
        "push eax",
        "push dword ptr [esp + 12]",
        "push ecx",
        "call {record}",
        "add esp, 12",
        "pop eax",
        "ret 4",
        lookup = sym lookup,
        original = sym ORIGINAL,
        record = sym record,
    )
}

/// The intern, and the offset of its table's tree root. Shared, as `internidx` moves the entry both find it by.
fn intern(cx: &Ctx) -> Result<(usize, usize)> {
    cx.shared("identifier intern", |cx| {
        let core = cx.core();
        let f = core.find_unique(INTERN, "identifier intern")?;
        Ok((f, root_offset(core.u32_at(f + ROOT_READ)?, core.u32_at(f + ROOT_LEA)?)?))
    })
    .copied()
}

pub(super) fn install_index(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let (f, root) = intern(cx)?;
    // Not `Image::hook`: the moved `push handler` is an absolute address with a relocation (copied as loaded).
    ORIGINAL.set(trampoline(core.bytes(f, ENTRY)?, f + ENTRY)?);
    init_index(root)?;
    core.jump(f, ENTRY, intern_stub as unsafe extern "C" fn())?;
    Ok(core.report(&[f]))
}

/// Replaces `cmp byte [ebx+count],0 ; jne skip` (ebx = table) keeping every register: rebuild (fall through to
/// `rebuild`) when [`should_rebuild`] says so, else `skip`.
fn rebuild_stub(count: usize, skip: usize, rebuild: usize) -> Result<usize> {
    Stub::new()
        .bytes(&[0x50]) // push eax
        .bytes(&[0x51]) // push ecx
        .bytes(&[0x52]) // push edx
        .bytes_u32(&[0xFF, 0xB3], count as u32, &[]) // push dword [ebx+count]
        .call(should_rebuild as extern "C" fn(u32) -> u32)
        .bytes(&[0x83, 0xC4, 0x04]) // add esp,4
        .bytes(&[0x85, 0xC0]) // test eax,eax
        .bytes(&[0x5A]) // pop edx
        .bytes(&[0x59]) // pop ecx
        .bytes(&[0x58]) // pop eax (pops keep the flags)
        .jcc(Cond::Zero, skip)
        .jmp(rebuild)
        .exec()
}

pub(super) fn install_rebuild(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let count = intern(cx)?.1 + COUNT;
    let sites = core.find_all(CHECK)?;
    ensure!((1..=2).contains(&sites.len()), "intern rebuild check: expected 1-2, found {}", sites.len());
    for &m in &sites {
        ensure!(
            core.u32_at(m + COUNT_INC)? as usize == count && core.u32_at(m + COUNT_CMP)? as usize == count,
            "intern rebuild check: not the intern table's count"
        );
    }
    let k = init_rebuild(cx);
    for &m in &sites {
        let skip = core.jcc_at(m + JNE, Cond::NotEqual)?.target;
        core.jump(m + CMP, CHECK_END - CMP, rebuild_stub(count, skip, m + CHECK_END)?)?;
    }
    Ok(format!("{}, K={k}", core.report(sites.as_slice())))
}
