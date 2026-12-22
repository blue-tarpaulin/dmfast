//! `querytext`, Windows: the read of the list's first item goes to the empty text's exit unless it gets a text.

use super::TEXT;
use crate::base::Result;
use crate::base::code::{Cond, Stub};
use crate::base::feature::Ctx;

/// In `Add()`, its list of the text and params: push 0 ; lea eax,[item] ; push eax ; lea eax,[walk] ; push eax ;
/// call next ; push 6 ; push [item data] ; push [item type] ; call text_of ; mov ecx,[strings] ; add esp,24h ;
/// mov eax,[ecx+eax*4] ; mov esi,[eax] ; test esi,esi ; je ; cmp byte [esi],0 ; je (empty text)
const SITE: &str = "6A 00 8D 45 ?? 50 8D 45 ?? 50 E8 ?? ?? ?? ?? 6A 06 FF 75 ?? FF 75 ?? E8 ?? ?? ?? ?? \
                    8B 0D ?? ?? ?? ?? 83 C4 24 8B 04 81 8B 30 85 F6 0F 84 ?? ?? ?? ?? 80 3E 00 0F 84";
const NEXT: usize = 10;
/// The last `je`'s rel32.
const EMPTY: usize = 55;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let at = core.find_unique(SITE, "database query text")?;
    let next = core.call_target(at + NEXT)?;
    let empty = core.rel32(at + EMPTY)?;
    // In place of next(walk, item, 0), which returns whether there was an item.
    let mut s = Stub::new();
    let none = s.label();
    s.bytes(&[0xFF, 0x74, 0x24, 0x0C]) // push [esp+0Ch]
        .bytes(&[0xFF, 0x74, 0x24, 0x0C]) // push [esp+0Ch]
        .bytes(&[0xFF, 0x74, 0x24, 0x0C]) // push [esp+0Ch]
        .call(next) // call next
        .bytes(&[0x83, 0xC4, 0x0C]) // add esp,0Ch
        .bytes(&[0x84, 0xC0]) // test al,al
        .jcc8(Cond::Zero, none) // jz none
        .bytes(&[0x8B, 0x44, 0x24, 0x08]) // mov eax,[esp+8]
        .bytes(&[0x80, 0x38, TEXT]) // cmp byte [eax],6
        .jcc8(Cond::NotEqual, none) // jne none
        .bytes(&[0xC3]) // ret
        .bind(none)
        .bytes(&[0x83, 0xC4, 0x1C]) // add esp,1Ch (the return address, and the walk's and next's args)
        .jmp(empty); // jmp empty
    core.retarget(at + NEXT + 1, s.exec()?)?;
    Ok(core.report(&[at]))
}
