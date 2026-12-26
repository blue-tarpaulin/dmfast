//! `newslash`, Linux: the signatures, and [`parse`] for `new`'s call to the path parser.

use std::arch::naked_asm;

use super::check;
use crate::base::Result;
use crate::base::code::Addr;
use crate::base::image::Image;

/// In the expression parser, `new`'s type after its first token: lea eax,[ebx+18h] ; call parse (eax: the path's code
/// vector) ; mov eax,[token] ; mov byte [ebx+30h],4 ; cmp eax,4 (`{`) ; je
pub(super) const SITE: &str = "8D 43 18 E8 ?? ?? ?? ?? A1 ?? ?? ?? ?? C6 43 30 04 83 F8 04 0F 84";
pub(super) const SITE_CALL: usize = 3;
pub(super) const SITE_TOKEN: usize = 9;
/// In the path parser: sub esp,0Ch ; push <`bad number`> ; call error ; add esp,10h ; jmp
pub(super) const REPORT: &str = "83 EC 0C 68 ?? ?? ?? ?? E8 ?? ?? ?? ?? 83 C4 10 EB";
pub(super) const REPORT_MESSAGE: usize = 4;
/// And the `/` test: cmp eax,<`/`> ; je store ; cmp eax,5 ; je
pub(super) const SLASH_TEST: &str = "3D ?? 00 00 00 74 ?? 83 F8 05";

/// `/` is stored as code 2 where the test's `je` goes: mov eax,esi ; test al,al ; jne ; sub esp,8 ; push 2 ;
/// push ebx ; call append
pub(super) fn check_slash_code(core: &Image, test: usize) -> Result<()> {
    let store = core.branch_at(test + 5)?.target;
    core.require(store, "89 F0 84 C0 0F 85 ?? ?? ?? ?? 83 EC 08 6A 02 53 E8", "path slash code")
}

pub(super) static PARSE: Addr = Addr::new();

/// The path parser (eax: the path's code vector), then [`check`] on it, with both calls 16-byte aligned.
///
/// # Safety
/// Only called by the compiler, in place of its call to the path parser.
#[unsafe(naked)]
pub(super) unsafe extern "C" fn parse() {
    naked_asm!(
        "sub esp, 8",
        "push eax",
        "call dword ptr [{parse}]",
        "call {check}",
        "add esp, 12",
        "ret",
        parse = sym PARSE,
        check = sym check,
    )
}
