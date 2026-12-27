//! `offline`, Windows: `SocketLib::GetSocketAddress` hooked at its entry, and the port list and shutdown signatures.

use std::ffi::{c_char, c_void};

use super::{Found, HUB, PORT, hub, instead_of_fetch};
use crate::base::Result;
use crate::base::code::Foreign;
use crate::base::feature::Ctx;

type Lookup = unsafe extern "thiscall" fn(*mut c_void, *const c_char, *const c_char, Found, *mut c_void) -> i32;

static ORIGINAL: Foreign<Lookup> = Foreign::new();

/// Its entry: `push ebp ; mov ebp,esp ; sub esp,24h`.
const ENTRY: &str = "55 8B EC 83 EC ??";
const ENTRY_LEN: usize = 6;

/// # Safety
/// As `SocketLib::GetSocketAddress`.
unsafe extern "thiscall" fn lookup(
    lib: *mut c_void,
    host: *const c_char,
    service: *const c_char,
    found: Found,
    data: *mut c_void,
) -> i32 {
    // SAFETY: the caller's arguments; a failed lookup calls back with null and returns -1, as the original's does.
    unsafe {
        if !hub(host) {
            return ORIGINAL.get()(lib, host, service, found, data);
        }
        found(std::ptr::null_mut(), data);
    }
    -1
}

/// The hub port list fetch, `thiscall (server, force)`: its frame and security cookie ; mov edi,ecx ;
/// cmp byte [force],0 ; je ; mov byte [edi+wanted],1 ; cmp byte [edi+fetching],0
pub(super) const PORTS: &str = "55 8B EC 6A FF 68 ?? ?? ?? ?? 64 A1 00 00 00 00 50 83 EC ?? 56 57 A1 ?? ?? ?? ?? 33 C5 \
                                50 8D 45 F4 64 A3 00 00 00 00 8B F9 80 7D 08 00 74 07 C6 87 ?? ?? 00 00 01 80 BF ?? \
                                ?? 00 00 00";

/// `thiscall (server, host, port, params)`.
type Connect = unsafe extern "thiscall" fn(*mut c_void, *const c_char, *const c_char, *const c_char);

pub(super) static CONNECT: Foreign<Connect> = Foreign::new();

/// The hub connection's start: its frame ; mov esi,ecx ; mov eax,[server+socket] ; cmp eax,-1 ; je ; closes it ;
/// mov eax,[server+lookup] ; cmp eax,-1 ; je
pub(super) const CONNECT_SIG: &str = "55 8B EC 53 56 8B F1 57 8B 46 08 83 F8 FF 74 ?? 50 B9 ?? ?? ?? ?? E8 ?? ?? ?? \
                                      ?? C7 46 08 FF FF FF FF 8B 86 ?? ?? 00 00 83 F8 FF 74";

/// In the port list fetch's place.
///
/// # Safety
/// As the fetch: `server` is BYOND's hub connection.
pub(super) unsafe extern "thiscall" fn connect_instead(server: *mut c_void, wanted: u8) {
    // SAFETY: the fetch's hub connection (caller), and C strings.
    instead_of_fetch(wanted, || unsafe { CONNECT.get()(server, HUB.as_ptr(), PORT.as_ptr(), std::ptr::null()) });
}

/// In shutdown's retry timer: call unsent ; test al,al ; jne ; call all_clear ; test al,al ; jne ; mov eax,[tries] ;
/// inc eax ; mov [tries],eax ; cmp eax,20 ; jg
pub(super) const RETRY: &str =
    "E8 ?? ?? ?? ?? 84 C0 75 ?? E8 ?? ?? ?? ?? 84 C0 75 ?? A1 ?? ?? ?? ?? 40 A3 ?? ?? ?? ?? 83 F8 14 7F";
/// The unsent hub message check: mov ecx,<hub connection> ; jmp
pub(super) const UNSENT: &str = "B9 ?? ?? ?? ?? E9";

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let f = core.export(c"?GetSocketAddress@SocketLib@@QAEJPBD0P6AXPAUsockaddr_in@@PAX@Z2@Z")?;
    core.require(f, ENTRY, "GetSocketAddress entry")?;
    ORIGINAL.set(core.hook(f, ENTRY_LEN, lookup as Lookup)?);
    Ok(core.report(&[f]))
}
