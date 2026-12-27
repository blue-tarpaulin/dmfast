//! `offline`, Linux: `SocketLib::GetSocketAddress` hooked at its entry, and the port list and shutdown signatures.

use std::ffi::{c_char, c_long, c_void};

use super::{Found, HUB, PORT, hub, instead_of_fetch};
use crate::base::Result;
use crate::base::code::Foreign;
use crate::base::feature::Ctx;

type Lookup = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, Found, *mut c_void) -> c_long;

static ORIGINAL: Foreign<Lookup> = Foreign::new();

/// Its entry: `push esi ; push ebx ; sub esp,4`.
const ENTRY: &str = "56 53 83 EC 04";
const ENTRY_LEN: usize = 5;

/// # Safety
/// As `SocketLib::GetSocketAddress`.
unsafe extern "C" fn lookup(
    lib: *mut c_void,
    host: *const c_char,
    service: *const c_char,
    found: Found,
    data: *mut c_void,
) -> c_long {
    // SAFETY: the caller's arguments; a failed lookup calls back with null and returns -1, as the original's does.
    unsafe {
        if !hub(host) {
            return ORIGINAL.get()(lib, host, service, found, data);
        }
        found(std::ptr::null_mut(), data);
    }
    -1
}

/// The hub port list fetch, `(server, force)`: push ebp ; mov ebp,esp ; push edi ; push esi ; push ebx ; sub esp,0Ch ;
/// cmp byte [force],0 ; mov ebx,[server] ; je ; mov byte [ebx+wanted],1 ; cmp byte [ebx+fetching],0 ; je
pub(super) const PORTS: &str = "55 89 E5 57 56 53 83 EC 0C 80 7D 0C 00 8B 5D 08 74 07 C6 83 ?? ?? 00 00 01 80 BB ?? \
                                ?? 00 00 00 74";

/// `(server, host, port, params)`, cdecl.
type Connect = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, *const c_char);

pub(super) static CONNECT: Foreign<Connect> = Foreign::new();

/// The hub connection's start: its frame ; loads its 4 arguments ; mov eax,[server+socket] ; cmp eax,-1 ; je
pub(super) const CONNECT_SIG: &str =
    "55 57 56 53 83 EC 0C 8B 5C 24 20 8B 7C 24 24 8B 6C 24 28 8B 74 24 2C 8B 43 08 83 F8 FF 74";

/// In the port list fetch's place.
///
/// # Safety
/// As the fetch: `server` is BYOND's hub connection.
pub(super) unsafe extern "C" fn connect_instead(server: *mut c_void, wanted: u8) {
    // SAFETY: the fetch's hub connection (caller), and C strings.
    instead_of_fetch(wanted, || unsafe { CONNECT.get()(server, HUB.as_ptr(), PORT.as_ptr(), std::ptr::null()) });
}

/// In shutdown's retry timer: call unsent ; test al,al ; je ; mov eax,[tries] ; add eax,1 ; mov [tries],eax ;
/// cmp eax,20 ; jle
pub(super) const RETRY: &str = "E8 ?? ?? ?? ?? 84 C0 74 ?? A1 ?? ?? ?? ?? 83 C0 01 A3 ?? ?? ?? ?? 83 F8 14 7E";
/// The unsent hub message check: sub esp,n ; push <hub connection> ; call ; add esp,n+4 ; ret
pub(super) const UNSENT: &str = "83 EC ?? 68 ?? ?? ?? ?? E8 ?? ?? ?? ?? 83 C4 ?? C3";

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let f = core.export(c"_ZN9SocketLib16GetSocketAddressEPKcS1_PFvP11sockaddr_inPvES4_")?;
    core.require(f, ENTRY, "GetSocketAddress entry")?;
    ORIGINAL.set(core.hook(f, ENTRY_LEN, lookup as Lookup)?);
    Ok(core.report(&[f]))
}
