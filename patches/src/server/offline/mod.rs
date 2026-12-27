//! `offline`: DreamDaemon's `-offline` keeps it from contacting BYOND. DreamDaemon looks the hub up on its main thread
//! before the world starts, and again later, which stalls startup on a slow or missing network. It also fetches the
//! hub's port list over HTTP, on a thread of its own. Shutting down, it waits a second or more for its goodbye to reach
//! the hub.
//!
//! The socket library's address lookup (`SocketLib::GetSocketAddress`) fails at once for the hub's names, as it does
//! for a name that doesn't resolve, so the hub connection gives up without a lookup or a connection. Other lookups
//! (`world.Export()` and the like) are untouched.
//!
//! The port list fetch has a lookup of its own, so its calls connect to the hub by name instead, as their callers do
//! with a hub address they already have. That lookup fails like any other, and whatever waits on the hub
//! (`world.GetScores()` and the like) is told it can't be reached. A failure here comes back at once, though, and BYOND
//! may answer it by reconnecting, which fetches again: a fetch from inside such a connect does nothing, as when one is
//! already under way.
//!
//! With the fetch's thread never started, DreamDaemon can exit at once (on Linux, exiting while that thread starts can
//! crash): shutdown's calls to its check for an unsent hub message (only shutdown has any) are pointed at a plain no.
//!
//! The flag leaves the command line only once the lookup and the fetch are handled; if they can't be, DreamDaemon
//! refuses the unknown option instead of starting online.

use std::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::base::Result;
use crate::base::args;
use crate::base::driver::Counts;
use crate::base::feature::{Ctx, Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as os;
#[cfg(windows)]
use windows as os;

pub static OFFLINE: Feature = Feature::fix(
    Hosts::SERVER,
    "offline",
    "-offline: don't contact BYOND",
    Tier::Safe,
    install!(windows: install, linux: install),
)
.default_on()
.offered_if(|_| args::has(FLAG))
.finish(take_flag);

const FLAG: &str = "-offline";

/// The lookup's callback: the address, or null if the name didn't resolve.
type Found = unsafe extern "C" fn(*mut c_void, *mut c_void);

/// Where the port list fetch's callers are sent: the hub's name, which the lookup fails, and any port.
const HUB: &CStr = c"hub.byond.com";
const PORT: &CStr = c"6001";

/// Makes the connect that stands in for a fetch, if the fetch's caller wanted one once it had the list, and this isn't
/// a fetch from inside such a connect.
fn instead_of_fetch(wanted: u8, connect: impl FnOnce()) {
    static CONNECTING: AtomicBool = AtomicBool::new(false);
    if wanted != 0 && !CONNECTING.swap(true, Relaxed) {
        connect();
        CONNECTING.store(false, Relaxed);
    }
}

fn take_flag(_: Counts) {
    // SAFETY: `finish` runs at install time, before DreamDaemon reads its command line.
    unsafe { args::remove(FLAG) }
}

fn install(cx: &Ctx) -> Result<String> {
    // The lookup hook and the port list are musts: the flag only leaves the command line with both. Not waiting is a
    // part of its own.
    let core = cx.core();
    let ports = core.find_unique(os::PORTS, "hub port list fetch")?;
    os::CONNECT.set(core.find_unique(os::CONNECT_SIG, "hub connect")?);
    let lookup = os::install(cx)?;
    let fetches = core.redirect_calls(ports, os::connect_instead as *const ())?;
    let mut parts = cx.parts();
    parts.part(|| Ok(lookup));
    parts.part(|| Ok(format!("no port list fetch {}", core.report(&fetches))));
    parts.part(|| no_wait(cx));
    parts.finish()
}

/// Shutdown looks every second, 20 times at most, for a hub message still to be sent. Offline it never is sent.
fn no_wait(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let retry = core.find_unique(os::RETRY, "shutdown's retry timer")?;
    let unsent = core.follow_call(retry, os::UNSENT, "unsent hub message check")?;
    let sites = core.redirect_calls(unsent, none_unsent as *const ())?;
    Ok(format!("no shutdown wait {}", core.report(&sites)))
}

extern "C" fn none_unsent() -> bool {
    false
}

/// Whether `host` (null or a C string) is the BYOND hub's: `byond.com` or a name under it.
///
/// # Safety
/// `host` is null or a C string.
unsafe fn hub(host: *const c_char) -> bool {
    if host.is_null() {
        return false;
    }
    // SAFETY: a C string (caller).
    let host = unsafe { CStr::from_ptr(host) }.to_bytes();
    let under = host.len().checked_sub(b".byond.com".len()).map(|i| &host[i..]);
    host.eq_ignore_ascii_case(b"byond.com") || under.is_some_and(|s| s.eq_ignore_ascii_case(b".byond.com"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_byond_names_are_the_hub() {
        // SAFETY: C strings.
        unsafe {
            assert!(hub(c"hub.byond.com".as_ptr()) && hub(c"BYOND.com".as_ptr()));
            assert!(!hub(c"notbyond.com".as_ptr()) && !hub(c"127.0.0.1".as_ptr()) && !hub(std::ptr::null()));
        }
    }
}
