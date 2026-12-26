//! `newslash`, Windows: the signatures, and [`parse`] for `new`'s call to the path parser.

use super::check;
use crate::base::Result;
use crate::base::code::Foreign;
use crate::base::image::Image;

/// The path parser (cdecl: the path's code vector, filled from the current token on).
type Parse = unsafe extern "C" fn(usize);

/// In the expression parser, `new`'s type after its first token: lea eax,[edi+18h] ; push eax ; call parse ;
/// add esp,4 ; mov byte [edi+30h],4 ; cmp dword [token],4 (`{`) ; jne
pub(super) const SITE: &str = "8D 47 18 50 E8 ?? ?? ?? ?? 83 C4 04 C6 47 30 04 83 3D ?? ?? ?? ?? 04 75";
pub(super) const SITE_CALL: usize = 4;
pub(super) const SITE_TOKEN: usize = 18;
/// In the path parser: je ; push <`bad number`> ; call error ; add esp,4
pub(super) const REPORT: &str = "74 0D 68 ?? ?? ?? ?? E8 ?? ?? ?? ?? 83 C4 04";
pub(super) const REPORT_MESSAGE: usize = 3;
/// And the `/` test: cmp edi,<`/`> ; jne ; test bh,bh ; jne
pub(super) const SLASH_TEST: &str = "81 FF ?? ?? 00 00 75 ?? 84 FF 0F 85";

/// `/` is stored as code 2 just after the test: mov dword [eax+ecx*4],2
pub(super) fn check_slash_code(core: &Image, test: usize) -> Result<()> {
    core.find_unique_in(test, 0x40, "C7 04 88 02 00 00 00", "path slash code")?;
    Ok(())
}

pub(super) static PARSE: Foreign<Parse> = Foreign::new();

/// The path parser, then [`check`].
///
/// # Safety
/// BYOND's call: a live vector.
pub(super) unsafe extern "C" fn parse(path: usize) {
    // SAFETY: as the caller's; the parser was set at install.
    unsafe {
        PARSE.get()(path);
        check(path);
    }
}
