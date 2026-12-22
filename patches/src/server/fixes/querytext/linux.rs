//! `querytext`, Linux: the read of the list's first item goes to the empty text's exit unless it gets a text.

use super::TEXT;
use crate::base::Result;
use crate::base::code::{Cond, Stub};
use crate::base::feature::Ctx;

/// In `Add()`, its list of the text and params: mov edx,eax ; mov eax,[walk] ; call next ; sub esp,4 ;
/// mov ebx,[strings] ; push 6 ; push [item data] ; push [item type] ; call text_of ; mov eax,[ebx+eax*4] ;
/// add esp,10h ; mov esi,[eax] ; test esi,esi ; je ; cmp byte [esi],0 ; je (empty text)
const SITE: &str = "89 C2 8B 85 ?? ?? ?? ?? E8 ?? ?? ?? ?? 83 EC 04 8B 1D ?? ?? ?? ?? 6A 06 FF B5 ?? ?? ?? ?? \
                    FF B5 ?? ?? ?? ?? E8 ?? ?? ?? ?? 8B 04 83 83 C4 10 8B 30 85 F6 0F 84 ?? ?? ?? ?? 80 3E 00 0F 84";
const NEXT: usize = 8;
/// The last `je`'s rel32.
const EMPTY: usize = 62;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let at = core.find_unique(SITE, "database query text")?;
    let next = core.call_target(at + NEXT)?;
    let empty = core.rel32(at + EMPTY)?;
    // In place of next (eax = walk, edx = item), which returns whether there was an item.
    let mut s = Stub::new();
    let none = s.label();
    s.bytes(&[0x52]) // push edx
        .bytes(&[0x83, 0xEC, 0x08]) // sub esp,8
        .call(next) // call next
        .bytes(&[0x83, 0xC4, 0x08]) // add esp,8
        .bytes(&[0x5A]) // pop edx
        .bytes(&[0x84, 0xC0]) // test al,al
        .jcc8(Cond::Zero, none) // jz none
        .bytes(&[0x80, 0x3A, TEXT]) // cmp byte [edx],6
        .jcc8(Cond::NotEqual, none) // jne none
        .bytes(&[0xC3]) // ret
        .bind(none)
        .bytes(&[0x83, 0xC4, 0x04]) // add esp,4 (the return address)
        .jmp(empty); // jmp empty
    core.retarget(at + NEXT + 1, s.exec()?)?;
    Ok(core.report(&[at]))
}
