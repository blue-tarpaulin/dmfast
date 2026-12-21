//! `jsonkeys`, Windows: the list encoder's write of a number key (thiscall) goes through [`quoted`].

use std::ffi::c_char;

use crate::base::code::Foreign;
use crate::base::feature::Ctx;
use crate::base::sync::Installed;
use crate::base::{Result, ensure};

/// A number key: test al,al (a flag that forbids it) ; je ; push "JSON encoding error" ; call error ; add esp,4 ;
/// movss xmm0,[ebp+key] ; push ecx ; mov ecx,ebx (the editor) ; movss [esp],xmm0 ; call operator<<(float)
const SITE: &str = "84 C0 74 0D 68 ?? ?? ?? ?? E8 ?? ?? ?? ?? 83 C4 04 F3 0F 10 45 ?? 51 8B CB F3 0F 11 04 24 E8";
const CALL: usize = 30;

/// `StringEditor::operator<<`, which returns the editor.
type Number = unsafe extern "thiscall" fn(usize, f32) -> usize;
type Text = unsafe extern "thiscall" fn(usize, *const c_char) -> usize;

struct Found {
    number: Foreign<Number>,
    text: Foreign<Text>,
}

static FOUND: Installed<Found> = Installed::new();

/// Writes the key `value` to `editor` as a string.
///
/// # Safety
/// BYOND's call: `editor` is the encoder's `StringEditor`.
unsafe extern "thiscall" fn quoted(editor: usize, value: f32) -> usize {
    let f = FOUND.get();
    // SAFETY: BYOND's editor (caller) and its own writers.
    unsafe {
        f.text.get()(editor, c"\"".as_ptr());
        f.number.get()(editor, value);
        f.text.get()(editor, c"\"".as_ptr())
    }
}

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let number = core.export(c"??6StringEditor@@QAEAAU0@M@Z")?;
    let text = core.export(c"??6StringEditor@@QAEAAU0@PBD@Z")?;
    let call = core.find_unique(SITE, "json_encode's number key")? + CALL;
    ensure!(core.call_target(call)? == number, "json_encode's number key: another writer");
    FOUND.commit(cx, Found { number: Foreign::at(number), text: Foreign::at(text) });
    core.retarget(call + 1, quoted as Number)?;
    Ok(core.report(&[call]))
}
