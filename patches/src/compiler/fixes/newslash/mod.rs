//! `newslash`: a `[` after a `/` in `new`'s type path (`new /obj/item/[name]`) is a compile error.
//!
//! DM doesn't build paths from text. The compiler drops that `/` and reads `(new /obj/item)[name]`: it makes an
//! `/obj/item`, then indexes it, a runtime error for most types. Outside `new`, the same path is already an error.
//!
//! `new`'s call to the path parser is retargeted: after it, a path ending in `/` with `[` next is reported through
//! BYOND's own compile error function. Nothing else changes, so a project without this compiles as before. Without
//! the `/`, `new T[x]` is left alone: it indexes the new object, which `operator[]` can use.

use std::ffi::{CStr, c_char};

use crate::base::Result;
use crate::base::code::{Foreign, read};
use crate::base::feature::{Ctx, Feature, Hosts, Tier, install};
use crate::base::sync::Installed;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as os;
#[cfg(windows)]
use windows as os;

pub static NEWSLASH: Feature = Feature::fix(
    Hosts::COMPILER,
    "newslash",
    "[ after a / in new's type path is an error",
    Tier::Extended,
    install!(windows: install, linux: install),
);

/// The token type of `[`, and the code of `/` in a parsed path (pinned by each platform's signature).
const BRACKET: u32 = 6;
const SLASH: u32 = 2;
const MESSAGE: &CStr = c"[ can't follow / in a type path (use text2path() to build one from text)";

/// BYOND's compile error function at the current source position (cdecl: format, ...).
type ErrorFn = unsafe extern "C" fn(*const c_char);

/// What install found: the error function and the current token, whose first word is its type.
struct Found {
    error: Foreign<ErrorFn>,
    token: usize,
}

static FOUND: Installed<Found> = Installed::new();

/// Reports `new`'s type path if it ends in `/` and `[` follows. `path` is its code vector (pointer, capacity,
/// count). `extern "C"` for the Linux stub.
///
/// # Safety
/// `path` is the live vector the path parser just filled.
unsafe extern "C" fn check(path: usize) {
    let found = FOUND.get();
    // SAFETY: the token and a live vector (caller); the error function was found at install.
    unsafe {
        let len = read::<u32>(path + 8) as usize;
        if read::<u32>(found.token) == BRACKET
            && len > 0
            && read::<u32>(read::<u32>(path) as usize + 4 * (len - 1)) == SLASH
        {
            found.error.get()(MESSAGE.as_ptr());
        }
    }
}

fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let site = core.find_unique(os::SITE, "new type path")?;
    let parser = core.call_target(site + os::SITE_CALL)?;
    // The parser's `bad number` report gives the error function.
    let report = core.find_unique_in(parser, 0x400, os::REPORT, "path error report")?;
    core.expect(core.ptr_at(report + os::REPORT_MESSAGE)?, b"bad number\0", "unexpected path error message")?;
    let error = Foreign::at(core.call_target(report + os::REPORT_MESSAGE + 4)?);
    os::check_slash_code(core, core.find_unique_in(parser, 0x400, os::SLASH_TEST, "path slash test")?)?;
    os::PARSE.set(parser);
    FOUND.commit(cx, Found { error, token: core.ptr_at(site + os::SITE_TOKEN)? });
    core.retarget(site + os::SITE_CALL + 1, os::parse as *const ())?;
    Ok(core.report(&[site + os::SITE_CALL]))
}
