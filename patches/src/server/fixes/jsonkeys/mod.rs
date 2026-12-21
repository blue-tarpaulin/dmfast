//! `jsonkeys` (forum report 2459160): `json_encode()` quotes a number used as an object key:
//! `json_encode(list("a" = 1, 2))` gives `{"a":1,"2":null}`, not the invalid `{"a":1,2:null}`.
//!
//! The list encoder writes every other key as a JSON string, but a number key with the float writer it also uses for
//! values, unquoted. The fix wraps that one call in quotes, so the number keeps BYOND's formatting (`2.5`,
//! `1.23457e+08`, `inf`). Safe: only that call changes, and all it can write is a number.

use crate::base::feature::{Feature, Hosts, Tier, install};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub static JSONKEYS: Feature = Feature::fix(
    Hosts::SERVER,
    "jsonkeys",
    "json_encode quotes number keys",
    Tier::Safe,
    install!(windows: windows::install, linux: linux::install),
);
