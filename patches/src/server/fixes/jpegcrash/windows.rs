//! `jpegcrash`, Windows: the reader's success flag, returned after an error, is set only when no pixels were asked for.

use crate::base::Result;
use crate::base::feature::Ctx;

/// After the size is stored: mov esi,[pixels] ; mov [ok],1 ; test esi,esi ; je finish
const FLAG: &str = "8B B5 ?? ?? FF FF C7 85 ?? ?? FF FF 01 00 00 00 85 F6 0F 84";
/// Past the `mov esi`: the `mov [ok],1 ; test esi,esi` rewritten, and in it the flag's frame offset.
const SET: usize = 6;
const OK: usize = SET + 2;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let at = core.find_unique(FLAG, "JPEG read's success flag")?;
    let [a, b, c, d] = core.array(at + OK)?;
    // test esi,esi ; sete byte [ok] (0 until now; the je after still sees the test's flags) ; nop 3
    let code = [0x85, 0xF6, 0x0F, 0x94, 0x85, a, b, c, d, 0x90, 0x90, 0x90];
    core.untouched(&[(at + SET, code.len())])?;
    core.write_code(at + SET, &code)?;
    Ok(core.report(&[at + SET]))
}
