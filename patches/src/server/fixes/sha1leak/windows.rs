//! `sha1leak`, Windows: `sha1()`'s hex call goes to [`super::add_hex`] where BYOND doesn't free the digest after it,
//! its file branch's `fclose` to [`close_stub`].

use super::{AddHex, CLOSER, Closer, DIGEST, Digest, close_stub};
use crate::base::code::Foreign;
use crate::base::feature::Ctx;
use crate::base::{Result, ensure};

/// push 14h ; lea ecx,[ebp-6Ch] (the SHA-1 state) ; call finish ; push eax ; lea ecx,[ebp-84h] (the editor) ;
/// call AddHex
const LEAKS: &str = "6A 14 8D 4D 94 E8 ?? ?? ?? ?? 50 8D 8D 7C FF FF FF E8";
const LEAKS_HEX: usize = 17;
/// From 516.1690, with the free: lea ecx,[ebp-6Ch] ; call finish ; mov esi,eax ; lea ecx,[ebp-84h] ; push 14h ;
/// push esi ; call AddHex ; push esi ; call [free] ; add esp,4
const FREES: &str =
    "8D 4D 94 E8 ?? ?? ?? ?? 8B F0 8D 8D 7C FF FF FF 6A 14 56 E8 ?? ?? ?? ?? 56 FF 15 ?? ?? ?? ?? 83 C4 04";
const FREES_SLOT: usize = 27;
/// The file branch (edi = the buffer, esi = the file): push 1000h ; call [malloc] ; ... ; (read loop) ;
/// push esi ; call [fclose] ; add esp,4 ; jmp
const FILE: &str = "68 00 10 00 00 FF 15 ?? ?? ?? ?? 8B 1D ?? ?? ?? ?? 8B F8 56 FF D3 83 C4 08 85 C0 75 ?? 56 68 00 10 \
                    00 00 6A 01 57 FF 15 ?? ?? ?? ?? 83 C4 10 8D 4D 94 50 57 E8 ?? ?? ?? ?? 56 FF D3 83 C4 04 85 C0 74 \
                    ?? 56 FF 15 ?? ?? ?? ?? 83 C4 04 EB";
const FILE_CLOSE: usize = 68;

close_stub!("edi");

fn digest(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let leaks = core.find_all(LEAKS)?;
    if leaks.is_empty() {
        let at = core.find_unique(FREES, "sha1(): digest")?;
        ensure!(core.ptr_at(at + FREES_SLOT)? == core.iat_slot("free")?, "sha1(): digest isn't freed by free");
        return Err("digest (BYOND frees it)".into());
    }
    let digest = leaks.unique("sha1(): digest")?;
    DIGEST.commit(
        cx,
        Digest {
            add_hex: Foreign::at(core.call_target(digest + LEAKS_HEX)?),
            free: Foreign::at(core.live_ptr(core.iat_slot("free")?)?),
        },
    );
    core.retarget(digest + LEAKS_HEX + 1, super::add_hex as AddHex)?;
    Ok(core.report(&[digest]))
}

fn file(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let file = core.find_unique(FILE, "sha1(): file")?;
    let fclose = core.iat_slot("fclose")?;
    CLOSER.commit(
        cx,
        Closer {
            fclose: Foreign::at(core.live_ptr(fclose)?),
            free: Foreign::at(core.live_ptr(core.iat_slot("free")?)?),
        },
    );
    core.call_iat_to(file + FILE_CLOSE, fclose, close_stub as unsafe extern "C" fn())?;
    Ok(core.report(&[file]))
}

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let mut parts = cx.parts();
    parts.part(|| digest(cx));
    parts.part(|| file(cx));
    parts.finish()
}
