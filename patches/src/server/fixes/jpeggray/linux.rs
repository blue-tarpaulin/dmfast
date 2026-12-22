//! `jpeggray`, Linux: the gray pixel loop's "black if 0, else white" becomes a copy of the component.

use crate::base::Result;
use crate::base::feature::Ctx;

/// The reader's gray pixel loop body: cmp byte [edx+eax],0 ; je black ; mov byte [ebx+1],0FFh ;
/// mov byte [ebx+2],0FFh ; mov byte [ebx],0FFh ; jmp alpha
const BODY: &str = "80 3C 02 00 74 DC C6 43 01 FF C6 43 02 FF C6 03 FF EB DA";
/// movzx ecx,byte [edx+eax] ; mov [ebx],cl ; mov [ebx+1],cl ; mov [ebx+2],cl ; jmp alpha (ecx is free here)
const COPY: [u8; 19] =
    [0x0F, 0xB6, 0x0C, 0x02, 0x88, 0x0B, 0x88, 0x4B, 0x01, 0x88, 0x4B, 0x02, 0xEB, 0xDF, 0x90, 0x90, 0x90, 0x90, 0x90];

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let at = core.find_unique(BODY, "JPEG read's gray pixels")?;
    core.untouched(&[(at, COPY.len())])?;
    core.write_code(at, &COPY)?;
    Ok(core.report(&[at]))
}
