//! `inputop`, Windows: the null first arg is written through a pointer to the arg array.

use super::point_at;
use crate::base::Result;
use crate::base::feature::Ctx;

/// mov eax,[ebp+stale] ; mov esi,[context] ; [push 50h ;] push 2 ; mov dword [eax],0 ; mov dword [eax+4],0 (the
/// first arg's null) ; ... (the second arg) ; lea eax,[ebp+args] (the arg array), and where that `lea` is; 516.1690
/// pushes the extra 50h.
const ROUTES: [(&str, usize); 2] = [
    (
        "8B 85 ?? ?? ?? ?? 8B 35 ?? ?? ?? ?? 6A 02 C7 00 00 00 00 00 C7 40 04 00 00 00 00 0F B7 56 ?? 8B 4E ?? 8B 44 \
         D1 F8 8B 4C D1 FC 89 85 ?? ?? ?? ?? 8D 85",
        48,
    ),
    (
        "8B 85 ?? ?? ?? ?? 8B 35 ?? ?? ?? ?? 6A 50 6A 02 C7 00 00 00 00 00 C7 40 04 00 00 00 00 0F B7 56 ?? 8B 4E ?? \
         8B 44 D1 F8 8B 4C D1 FC 89 85 ?? ?? ?? ?? 8D 85",
        50,
    ),
];

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    for (ida, lea) in ROUTES {
        let hits = core.find_all(ida)?;
        if !hits.is_empty() {
            let at = hits.unique("overloaded input: first arg")?;
            return point_at(core, at, at + lea + 2);
        }
    }
    crate::base::bail!("overloaded input: first arg: not found")
}
