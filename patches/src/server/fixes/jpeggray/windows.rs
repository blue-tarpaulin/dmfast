//! `jpeggray`, Windows: the `neg al ; sbb al,al` that makes a gray pixel 0 or 0xFF becomes NOPs.

use crate::base::Result;
use crate::base::feature::Ctx;

/// The reader's gray pixel loop: mov al,[ecx] ; lea ecx,[ecx+1] ; neg al ; sbb al,al ; inc edx ; mov [esi+1],al ;
/// mov [esi+2],al ; mov [esi],al ; mov byte [esi+3],0FFh ; add esi,4
const LOOP: &str = "8A 01 8D 49 01 F6 D8 1A C0 42 88 46 01 88 46 02 88 06 C6 46 03 FF 83 C6 04";
const NEG: usize = 5;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let at = core.find_unique(LOOP, "JPEG read's gray pixels")? + NEG;
    core.write_code(at, &[0x90; 4])?;
    Ok(core.report(&[at]))
}
