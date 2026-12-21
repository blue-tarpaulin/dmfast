//! `jpegsize`, Linux: the reader's "no pixels asked for" jump to its finish goes through a stub that only destroys
//! the decompression, if the image has one or three components.

use crate::base::Result;
use crate::base::code::{Cond, Stub};
use crate::base::feature::Ctx;

/// After the start and the size is stored: mov esi,[pixels] ; test esi,esi ; je finish ; mov ebx,[width] ;
/// test ebx,ebx ; je finish ; ... ; call malloc ; ... ; call alloc_sarray (the row) ; mov edx,[components] ; ... ;
/// cmp edx,1 ; je gray ; cmp edx,3 ; jne other
const READ: &str = "8B B4 24 ?? ?? 00 00 85 F6 0F 84 ?? ?? ?? ?? 8B 9C 24 ?? ?? 00 00 85 DB 0F 84 ?? ?? ?? ?? \
                    8B 9C 24 ?? ?? 00 00 83 EC 0C 0F AF C3 C1 E0 02 50 E8 ?? ?? ?? ?? 8B B4 24 ?? ?? 00 00 83 C4 10 \
                    89 06 6A 01 0F AF 9C 24 ?? ?? 00 00 53 6A 01 8D B4 24 ?? ?? 00 00 56 8B 84 24 ?? ?? 00 00 \
                    FF 50 08 8B 94 24 ?? ?? 00 00 89 C7 8B 84 24 ?? ?? 00 00 83 C4 10 8B 18 8B 84 24 ?? ?? 00 00 \
                    83 FA 01 0F 84 ?? ?? ?? ?? 83 FA 03 0F 85";
/// Its `je finish` for no pixels.
const NO_PIXELS_JE: usize = 9;
/// The components' stack offset, read with `PUSHED` bytes of arguments on the stack.
const COMPONENTS: usize = 98;
const PUSHED: u32 = 0x10;
/// finish: sub esp,0Ch ; lea ebx,[cinfo] ; push ebx ; call jpeg_finish_decompress ; mov [esp],ebx ;
/// call jpeg_destroy_decompress ; add esp,10h ; mov [ok],1
const FINISH: &str = "83 EC 0C 8D 9C 24 ?? ?? 00 00 53 E8 ?? ?? ?? ?? 89 1C 24 E8 ?? ?? ?? ?? 83 C4 10 \
                      C7 44 24 ?? 01 00 00 00";
/// Its `lea`'s offset, and its `mov [esp],ebx`.
const CINFO: usize = 6;
const DESTROY: usize = 16;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let read = core.find_unique(READ, "JPEG read")?;
    let je = read + NO_PIXELS_JE;
    let finish = core.jcc_at(je, Cond::Equal)?.target;
    core.require(finish, FINISH, "JPEG read's finish")?;
    let components = core.u32_at(read + COMPONENTS)? - PUSHED;
    let cinfo = core.u32_at(finish + CINFO)?;
    let mut s = Stub::new();
    let skip = s.label();
    for n in [3, 1] {
        s.bytes_u32(&[0x83, 0xBC, 0x24], components, &[n]) // cmp dword [components],n
            .jcc8(Cond::Equal, skip);
    }
    let stub = s
        .jmp(finish)
        .bind(skip)
        .bytes(&[0x83, 0xEC, 0x0C]) // sub esp,0Ch
        .bytes_u32(&[0x8D, 0x9C, 0x24], cinfo, &[]) // lea ebx,[cinfo]
        .bytes(&[0x53]) // push ebx
        .jmp(finish + DESTROY)
        .exec()?;
    core.retarget(je + 2, stub)?;
    Ok(core.report(&[je]))
}
