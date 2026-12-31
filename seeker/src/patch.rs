//! A DreamSeeker patch as written, before it is placed in a module: where it goes, its body's bytes, and what each of
//! the body's address fields points at, by name or pattern (resolved when it is applied).

use dmfast_format::selection::{by_tier, has, left_out};

/// The file a patch goes into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Module {
    Seeker,
    Core,
    Win,
}

impl Module {
    /// dreamseeker.exe comes first, because the DLLs' gates check for its identity after patching.
    pub const ALL: [Module; 3] = [Module::Seeker, Module::Core, Module::Win];

    pub fn file(self) -> &'static str {
        match self {
            Module::Seeker => "dreamseeker.exe",
            Module::Core => "byondcore.dll",
            Module::Win => "byondwin.dll",
        }
    }
}

/// How safe a patch is to turn on, as for dmfast's bug fixes.
pub use dmfast_format::selection::Tier;

/// A place in the DLL's code or data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// An export, by its (decorated) name.
    Export(String),
    /// The single match of an IDA-style pattern (`??` wildcards) in the DLL's code, plus an offset.
    Pattern(String, i32),
    /// The one function that starts with `prefix` (IDA-style), is `len` bytes long, and whose bytes hash to `hash`
    /// ([`fnv1a`](dmfast_format::fingerprint::fnv1a), skipping relocated addresses and branches out of it): a whole function
    /// checked without keeping its bytes.
    Fingerprint { prefix: String, len: u32, hash: u64 },
}

/// What a body's 4-byte field points at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ref {
    /// An offset in the code (a function or a label).
    Body(u32),
    /// An offset in the patch's own data.
    Data(u32),
    /// An offset in the patch's read-only constants (an `Abs32` field).
    Const(u32),
    /// The instruction after the site.
    Resume,
    /// The site's original instructions from this offset (an instruction start), then the instruction after the site.
    Original(u32),
    /// A function in the same DLL.
    Code(Place),
    /// BYOND's data in the same DLL (an `Abs32` field).
    Global(Place),
    /// The DLL's existing import slot for `dll!name` (an `Abs32` field, as in `call dword ptr [slot]`).
    Import { dll: String, name: String },
    /// The Direct3D helper's `dmf_com` (a `Rel32` field, `com.rs`).
    Com,
    /// The Direct3D helper's `dmf_com_tail` (a `Rel32` field).
    ComTail,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fixup {
    /// The field's offset in the body.
    pub at: u32,
    pub field: dmfast_format::manifest::Field,
    pub target: Ref,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    /// Its folder (`patches-private/client/<key>/`), which a fix selection names it by; several patches may share one.
    pub key: String,
    pub tier: Tier,
    /// The first build of each version with BYOND's own fix (`version * 10000 + build`), at most one per version: it
    /// isn't applied to that version from there on. A version not listed doesn't have the fix.
    pub fixed_in: Vec<u32>,
    /// The first build it applies to (`version * 10000 + build`); none: any build before [`fixed_in`](Self::fixed_in).
    pub since: Option<u32>,
    pub name: String,
    /// What it fixes, for the audit's report.
    pub about: String,
    pub module: Module,
    /// Where it hooks: these `displace` bytes (whole instructions; a relative branch only to the site's end) become a
    /// `jmp` to its gate.
    pub site: Place,
    pub displace: u32,
    /// IDA patterns that must each match once in dreamseeker.exe's code: the client code the patch depends on. A BYOND
    /// build that changes that code (to fix the bug there, say) gets no patch.
    pub exe: Vec<String>,
    /// IDA patterns that must each match once in the patched module's own code: BYOND code the body relies on but
    /// doesn't branch to (a field another function keeps, say), so a build that changes it gets no patch.
    pub needs: Vec<String>,
    /// Files in BYOND's `bin` the patch depends on, by name and [`fnv1a`](dmfast_format::fingerprint::fnv1a) hash. If
    /// one differs (a newer FMOD, say), the patch isn't applied.
    pub files: Vec<(String, u64)>,
    /// Its code: the functions its entry reaches, in order. Entered at `entry` in DreamSeeker in place of the site's
    /// instructions, with every register and flag as at the site.
    pub body: Vec<u8>,
    pub entry: u32,
    pub fixups: Vec<Fixup>,
    /// Bytes of zero-filled data it owns.
    pub data: u32,
    /// Read-only data it uses (strings, tables), in the module's data section.
    pub consts: Vec<u8>,
    /// The addresses in [`consts`](Self::consts): each field's offset there, and the offset there it points at.
    pub const_fixups: Vec<(u32, u32)>,
}

impl Patch {
    /// Whether it's for BYOND `build`: not before [`since`](Self::since), and without BYOND's own fix.
    pub fn applies_to(&self, build: u32) -> bool {
        self.since.is_none_or(|since| build >= since)
            && !self.fixed_in.iter().any(|&fixed| fixed / 10000 == build / 10000 && build >= fixed)
    }

    /// Whether a fix selection (tiers, keys, `-key` to leave one out; empty: none) turns it on.
    pub fn wanted(&self, entries: &[String]) -> bool {
        !left_out(entries, &self.key) && (has(entries, &self.key) || by_tier(entries, self.tier))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_to_builds() {
        let mut p = patch("echo", Tier::Safe);
        assert!(p.applies_to(516_1690), "no fix listed");
        p.fixed_in = vec![516_1690];
        assert!(p.applies_to(516_1689) && !p.applies_to(516_1690) && !p.applies_to(516_1693));
        assert!(p.applies_to(517_1688), "a 516 fix isn't in a later version that doesn't list one");
        p.fixed_in.push(517_1700);
        assert!(p.applies_to(517_1699) && !p.applies_to(517_1700));
        p.since = Some(517_1688);
        assert!(!p.applies_to(516_1689) && !p.applies_to(517_1687) && p.applies_to(517_1688));
    }

    fn patch(key: &str, tier: Tier) -> Patch {
        Patch {
            key: key.into(),
            tier,
            fixed_in: Vec::new(),
            since: None,
            name: key.into(),
            about: String::new(),
            module: Module::Core,
            site: Place::Export(String::new()),
            displace: 5,
            exe: Vec::new(),
            needs: Vec::new(),
            files: Vec::new(),
            body: Vec::new(),
            entry: 0,
            fixups: Vec::new(),
            data: 0,
            consts: Vec::new(),
            const_fixups: Vec::new(),
        }
    }

    #[test]
    fn selection() {
        let on = |p: &Patch, sel: &str| {
            p.wanted(&sel.split(',').filter(|s| !s.is_empty()).map(String::from).collect::<Vec<_>>())
        };
        let (safe, ext) = (patch("welcome", Tier::Safe), patch("rsc", Tier::Extended));
        assert!(!on(&safe, "") && !on(&ext, ""), "nothing is on unless selected");
        assert!(on(&safe, "safe") && !on(&ext, "safe"));
        assert!(on(&safe, "extended") && on(&ext, "extended") && on(&ext, "breaking"));
        assert!(on(&ext, "rsc") && !on(&safe, "rsc"));
        assert!(!on(&safe, "extended,-welcome") && on(&ext, "extended,-welcome"));
    }
}
