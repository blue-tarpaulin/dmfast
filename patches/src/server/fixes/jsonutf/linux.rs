//! `jsonutf`, Linux: the branch to the UTF-8 decode becomes a jump to the plain copy.

use crate::base::Result;
use crate::base::feature::Ctx;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    // test bl,bl ; jns copy ; [mov [esp+40h],edx ;] sub esp,8 ; lea eax,[esp+24h] ; push eax ; push edx|ecx ; call decode_utf8
    let hits = core.find_all("84 DB 0F 89 ?? ?? ?? ?? 83 EC 08 8D 44 24 24 50 52 E8")?;
    let hits = if hits.is_empty() {
        core.find_all("84 DB 0F 89 ?? ?? ?? ?? 89 54 24 40 83 EC 08 8D 44 24 24 50 51 E8")?
    } else {
        hits
    };
    let at = hits.unique("AddJsonEncodedUtf8 UTF-8 branch")?;
    // jns copy -> jmp copy
    core.jump(at + 2, 6, core.rel32(at + 4)?)?;
    Ok(core.report(&[at]))
}
