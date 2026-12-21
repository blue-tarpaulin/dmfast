//! `dirremove`, Windows: the remove by path's lookup call goes through [`lookup_stub`].

use std::arch::naked_asm;

use super::{FOUND, Found, find};
use crate::base::Result;
use crate::base::code::{Cond, Foreign};
use crate::base::feature::Ctx;

/// The remove by path (cdecl: savefile, string id): mov esi,[ebp+0Ch] (the id) ; push esi ; call string ;
/// add esp,4 ; lea ecx,[path] ; push esi ; push [eax] ; push edi (the savefile) ; call set_path ; push edi ;
/// lea ecx,[path] ; call lookup ; mov esi,eax ; test esi,esi ; je none ; push 0 ; push ebx
const REMOVE: &str = "8B 75 0C 56 E8 ?? ?? ?? ?? 83 C4 04 8D 4D ?? 56 FF 30 57 E8 ?? ?? ?? ?? 57 8D 4D ?? E8 ?? ?? ?? \
                      ?? 8B F0 85 F6 74 ?? 6A 00 53";
const STRING_CALL: usize = 4;
const LOOKUP_CALL: usize = 28;
/// `dir[i] = x`'s search for entry i: mov eax,[edi+8] (the current directory) ; add esp,4 ; mov [ebp-x],eax ;
/// test eax,eax ; je ; mov edi,[eax+40h] ; test edi,edi ; je ; ... ; (loop:) mov eax,[edi+20h] (the node) ;
/// mov [ebp-y],eax ; test byte [eax+38h],1 ; jne next ; cmp esi,ecx ; je found ; inc esi ; (next:)
/// mov edi,[edi+0Ch] ; test edi,edi ; jne loop
const ENTRIES: &str = "8B 47 08 83 C4 04 89 45 ?? 85 C0 74 ?? 8B 78 40 85 FF 74 ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? ?? \
                       8B 47 20 89 45 ?? F6 40 38 01 75 ?? 3B F1 74 ?? 46 8B 7F 0C 85 FF 75";
const ENTRIES_FOUND_JE: usize = 45;
/// found: lea ecx,[eax+28h] (the node's name)
const NAME: &str = "8D 48 28";

/// In place of the lookup (thiscall: path; the savefile on the stack): [`find`] with the name the remove was given,
/// its second argument.
#[unsafe(naked)]
unsafe extern "C" fn lookup_stub() {
    naked_asm!(
        "push dword ptr [ebp + 12]",
        "push dword ptr [esp + 8]",
        "push ecx",
        "call {find}",
        "add esp, 12",
        "ret 4",
        find = sym find,
    )
}

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let remove = core.find_unique(REMOVE, "savefile remove by path")?;
    let entries = core.find_unique(ENTRIES, "savefile dir's entries")?;
    let named = core.jcc_at(entries + ENTRIES_FOUND_JE, Cond::Equal)?.target;
    core.require(named, NAME, "savefile dir entry's name")?;
    let found = Found {
        lookup: Foreign::at(core.call_target(remove + LOOKUP_CALL)?),
        string: Foreign::at(core.call_target(remove + STRING_CALL)?),
    };
    FOUND.commit(cx, found);
    core.retarget(remove + LOOKUP_CALL + 1, lookup_stub as *const ())?;
    Ok(core.report(&[remove + LOOKUP_CALL]))
}
