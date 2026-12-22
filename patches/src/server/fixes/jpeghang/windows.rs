//! `jpeghang`, Windows: byondcore's import of `jpeg_std_error` goes through [`std_error`], which replaces the message
//! box `output_message`.

use std::ffi::{CStr, c_char};

use crate::base::Result;
use crate::base::code::Foreign;
use crate::base::feature::Ctx;

/// libjpeg 6b's `jpeg_error_mgr`, up to the fields used here.
#[repr(C)]
struct ErrorMgr {
    error_exit: usize,
    emit_message: usize,
    output_message: unsafe extern "C" fn(*mut Common),
    format_message: unsafe extern "C" fn(*mut Common, *mut c_char),
}

/// The start of a compression or decompression struct (`j_common_ptr`).
#[repr(C)]
struct Common {
    err: *mut ErrorMgr,
}

/// libjpeg's `JMSG_LENGTH_MAX`.
const MESSAGE: usize = 200;

type StdError = unsafe extern "C" fn(*mut ErrorMgr) -> *mut ErrorMgr;

static STD_ERROR: Foreign<StdError> = Foreign::new();

/// libjpeg's `output_message` as built without message boxes.
///
/// # Safety
/// libjpeg's call, with its own struct.
unsafe extern "C" fn print(cinfo: *mut Common) {
    let mut text = [0u8; MESSAGE];
    // SAFETY: libjpeg's struct and formatter, which writes a NUL-terminated message of at most `MESSAGE` bytes.
    unsafe { ((*(*cinfo).err).format_message)(cinfo, text.as_mut_ptr().cast()) };
    if let Ok(text) = CStr::from_bytes_until_nul(&text) {
        eprintln!("{}", text.to_string_lossy());
    }
}

/// `jpeg_std_error`, then our `output_message`.
///
/// # Safety
/// BYOND's call: `err` is the error manager it is setting up.
unsafe extern "C" fn std_error(err: *mut ErrorMgr) -> *mut ErrorMgr {
    // SAFETY: the original function (install), which fills in and returns `err`.
    unsafe {
        let err = STD_ERROR.get()(err);
        (*err).output_message = print;
        err
    }
}

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let slot = core.iat_slot("jpeg_std_error")?;
    STD_ERROR.set(core.ptr_at(slot)?);
    core.write_data(slot, &(std_error as StdError as usize as u32).to_le_bytes())?;
    Ok(core.report(&[slot]))
}
