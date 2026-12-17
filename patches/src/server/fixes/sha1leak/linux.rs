//! `sha1leak`, Linux: `sha1()`'s hex calls go to [`super::add_hex`] where BYOND doesn't free the digest after them,
//! its file branch's `fclose` to [`close_stub`].

use super::{AddHex, CLOSER, Closer, DIGEST, Digest, close_stub};
use crate::base::code::Foreign;
use crate::base::feature::Ctx;
use crate::base::image::Image;
use crate::base::{Result, ensure};

/// One of `sha1()`'s two copies of the digest's hex: the pattern with its `call AddHex`'s offset, and its form
/// where BYOND frees the digest (from 516.1690), with its `call free`'s offset.
struct Site {
    leaks: &'static str,
    add_hex: usize,
    frees: Option<(&'static str, usize)>,
}

/// call finish ; (mov esi,[ebp-..]) ; add esp,0Ch ; push 14h ; push eax ; push the editor ; call AddHex, and in the
/// freeing form: call finish ; add esp,0Ch ; mov ebx,eax ; push 14h ; push eax ; push the editor ; call AddHex ;
/// mov [esp],ebx ; call free
const SITES: [Site; 2] = [
    Site { leaks: "E8 ?? ?? ?? ?? 8B B5 ?? ?? ?? ?? 83 C4 0C 6A 14 50 56 E8", add_hex: 18, frees: None },
    Site {
        leaks: "E8 ?? ?? ?? ?? 83 C4 0C 6A 14 50 FF B5 ?? ?? ?? ?? E8",
        add_hex: 17,
        frees: Some(("E8 ?? ?? ?? ?? 83 C4 0C 89 C3 6A 14 50 FF B5 ?? ?? ?? ?? E8 ?? ?? ?? ?? 89 1C 24 E8", 27)),
    },
];
/// The file branch (esi = the buffer, ebx = the file): push 1000h ; call malloc ; ... ; (read loop) ;
/// sub esp,0Ch ; push ebx ; call fclose ; jmp
const FILE: &str = "68 00 10 00 00 E8 ?? ?? ?? ?? 83 C4 10 89 C6 EB ?? 53 68 00 10 00 00 6A 01 56 E8 ?? ?? ?? ?? 83 C4 0C \
                    50 56 FF B5 ?? ?? ?? ?? E8 ?? ?? ?? ?? 83 C4 10 83 EC 0C 53 E8 ?? ?? ?? ?? 83 C4 10 85 C0 74 ?? 83 EC \
                    0C 53 E8 ?? ?? ?? ?? E9";
const FILE_CLOSE: usize = 70;

close_stub!("esi");

/// The `call AddHex` of each copy that leaks its digest. `Err` if none does.
fn leaking(core: &Image) -> Result<Vec<usize>> {
    let mut hex = Vec::new();
    for site in &SITES {
        let leaks = core.find_all(site.leaks)?;
        if !leaks.is_empty() {
            hex.push(leaks.unique("sha1(): digest")? + site.add_hex);
            continue;
        }
        let Some((frees, call)) = site.frees else { return Err("sha1(): digest: not found".into()) };
        let at = core.find_unique(frees, "sha1(): digest")?;
        ensure!(core.call_target(at + call)? == libc::free as *const () as usize, "sha1(): digest isn't freed by free");
    }
    ensure!(!hex.is_empty(), "digest (BYOND frees it)");
    Ok(hex)
}

fn digest(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let hex = leaking(core)?;
    let add_hex = core.call_target(hex[0])?;
    ensure!(
        hex.iter().all(|&h| core.call_target(h).is_ok_and(|t| t == add_hex)),
        "sha1(): copies hex with different functions"
    );
    DIGEST.commit(cx, Digest { add_hex: Foreign::at(add_hex), free: Foreign::at(libc::free as *const ()) });
    for &h in &hex {
        core.retarget(h + 1, super::add_hex as AddHex)?;
    }
    Ok(core.report(&hex))
}

fn file(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let file = core.find_unique(FILE, "sha1(): file")?;
    CLOSER.commit(
        cx,
        Closer {
            fclose: Foreign::at(core.call_target(file + FILE_CLOSE)?),
            free: Foreign::at(libc::free as *const ()),
        },
    );
    core.retarget(file + FILE_CLOSE + 1, close_stub as unsafe extern "C" fn())?;
    Ok(core.report(&[file]))
}

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let mut parts = cx.parts();
    parts.part(|| digest(cx));
    parts.part(|| file(cx));
    parts.finish()
}
