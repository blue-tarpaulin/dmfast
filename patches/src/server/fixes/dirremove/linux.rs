//! `dirremove`, Linux: the remove by path's lookup call goes through [`lookup_stub`].

use std::arch::naked_asm;

use super::{FOUND, Found, find};
use crate::base::Result;
use crate::base::code::{Cond, Foreign};
use crate::base::feature::Ctx;

/// The remove by path (cdecl: savefile, string id): push [ebp+0Ch] (the id) ; call string ; add esp,10h ;
/// push [ebp+0Ch] ; push [eax] ; push edi (the savefile) ; push esi (the path) ; call set_path ; pop edx ; pop ecx ;
/// push edi ; push esi ; call lookup
const REMOVE: &str = "FF 75 0C E8 ?? ?? ?? ?? 83 C4 10 FF 75 0C FF 30 57 56 E8 ?? ?? ?? ?? 5A 59 57 56 E8";
const STRING_CALL: usize = 3;
const LOOKUP_CALL: usize = 27;
/// The name of `dir[i]`: mov eax,[ebx+8] (the current directory) ; test eax,eax ; je ; mov eax,[eax+40h] ;
/// test eax,eax ; je ; ... ; (loop:) mov edx,[eax+20h] (the node) ; test byte [edx+38h],1 ; jne next ; cmp esi,ecx ;
/// je found ; add ecx,1 ; (next:) mov eax,[eax+0Ch] ; test eax,eax ; jne loop
const ENTRIES: &str = "8B 43 08 85 C0 74 ?? 8B 40 40 85 C0 74 ?? ?? ?? ?? ?? ?? ?? ?? 8B 50 20 F6 42 38 01 75 ?? 39 CE \
                       74 ?? 83 C1 01 8B 40 0C 85 C0 75";
const ENTRIES_FOUND_JE: usize = 32;
/// found: mov eax,[edx+28h] (the node's name)
const NAME: &str = "8B 42 28";

/// In place of the lookup (cdecl: path, savefile): [`find`] with the name the remove was given, its second argument.
/// The stack stays 16-byte aligned at the call.
#[unsafe(naked)]
unsafe extern "C" fn lookup_stub() {
    naked_asm!(
        "push dword ptr [ebp + 12]",
        "push dword ptr [esp + 12]",
        "push dword ptr [esp + 12]",
        "call {find}",
        "add esp, 12",
        "ret",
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
