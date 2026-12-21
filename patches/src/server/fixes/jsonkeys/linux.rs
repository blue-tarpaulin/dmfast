//! `jsonkeys`, Linux: the list encoder's write of a number key (cdecl) goes through [`quoted`].

use std::ffi::c_char;

use crate::base::code::Foreign;
use crate::base::feature::Ctx;
use crate::base::sync::Installed;
use crate::base::{Result, ensure};

/// A number key: cmp al,2Ah (number) ; jne ; test byte [ebx+2Ch],2 (a flag that forbids it) ; jne error ; sub esp,8 ;
/// push [ebp+key] ; push ebx (the editor) ; call operator<<(float)
const SITE: &str = "3C 2A 75 ?? F6 43 2C 02 0F 85 ?? ?? ?? ?? 83 EC 08 FF 75 ?? 53 E8";
const CALL: usize = 21;

/// `StringEditor::operator<<`, which returns the editor.
type Number = unsafe extern "C" fn(usize, f32) -> usize;
type Text = unsafe extern "C" fn(usize, *const c_char) -> usize;

struct Found {
    number: Foreign<Number>,
    text: Foreign<Text>,
}

static FOUND: Installed<Found> = Installed::new();

/// Writes the key `value` to `editor` as a string.
///
/// # Safety
/// BYOND's call: `editor` is the encoder's `StringEditor`.
unsafe extern "C" fn quoted(editor: usize, value: f32) -> usize {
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
    let number = core.export(c"_ZN12StringEditorlsEf")?;
    let text = core.export(c"_ZN12StringEditorlsEPKc")?;
    let call = core.find_unique(SITE, "json_encode's number key")? + CALL;
    ensure!(core.call_target(call)? == number, "json_encode's number key: another writer");
    FOUND.commit(cx, Found { number: Foreign::at(number), text: Foreign::at(text) });
    core.retarget(call + 1, quoted as Number)?;
    Ok(core.report(&[call]))
}
