# Changelog

Write changes under `## Unreleased`. Before tagging a release, rename that heading to the version; the release notes include that section's text as is.

## Unreleased

- **`internidx` (Windows compiler):** applies again; it was always turned off by a false conflict with `rebuild`.

## 8.4.0

- **`-offline` (DreamDaemon):** no longer fetches the hub's port list from byond.com at startup, which the flag had missed.
- **`-offline` (DreamDaemon):** shutting down no longer waits a second or more for a message to the hub that is never sent.
- **`outputleak` (safe, Linux):** a runtime error during `..()`'s output in an `operator<<` overload no longer crashes DreamDaemon.
- **DreamSeeker (client patch `verbpanel`):** verb panels refresh about 30% faster on codebases with many verbs.
- **DreamSeeker (client patch `colormatrix`, extended, BYOND 517):** icons with only a color matrix are drawn straight to the map again, as in 516, instead of through two extra surfaces each, for about 40% less main-thread time per frame where half the objects are colored.

## 8.3.0

- **New fix:** `newslash` (extended): `new /obj/item/[name]` is a compile error instead of making an `/obj/item` and indexing it at runtime.
- **BYOND 516.1694:** adapts the Linux map patches (`turfvar`, `turfpf`) to the new build.
- **New fix:** `lumgender` (safe): a type with `luminosity` of 8 or more no longer changes its `gender`.
- **New fix:** `jsonkeys` (safe): `json_encode()` quotes number keys, so lists and alists with numbers as keys encode to valid JSON.
- **New fix:** `errorcall` (safe): procs called from `world/Error` while it handles a stack overflow now return to it (BYOND 516.1667 and later).
- **New fix:** `dirremove` (safe): removing `null`, `0`, or `""` from a savefile's `dir` no longer wipes the savefile.
- **New fix:** `importfile` (safe, Linux): `savefile.ImportText()` from a file no longer crashes DreamDaemon on BYOND 516.1690 and later.
- **New fix:** `jpegsize` (safe, Linux): `Width()` and `Height()` of a JPEG icon give its size instead of 0.
- **New fix:** `textrange` (safe): `_char` text procs given an End before the Start behave like the byte procs, and `splicetext()` and `splicetext_char()` swap the two positions.
- **New fix:** `charspan` (safe): `spantext_char()` and `nonspantext_char()` return the right length on non-ASCII text.
- **New fix:** `text2asciichar` (safe): `text2ascii_char()` past the end returns 0.
- **New fix:** `regexcallback` (safe): using a `/regex` inside its own `Replace()` callback no longer crashes DreamDaemon or garbles the result.
- **New fix:** `alistxor` (safe): `^` and `^=` on two alists no longer corrupt memory.
- **New fix:** `listleak` (safe): builtin procs and list assignments that raise a runtime error no longer leak their values.
- **New fix:** `newleak` (safe): a failed `new` no longer leaks its args.
- **New fix:** `callcatch` (extended): a `try` around `call(obj, /type/proc/path)()` now catches the called proc's errors.
- **New fix:** `replacecatch` (extended): a `try` around `Replace()` or `replacetext()` with a proc replacement now catches the proc's errors.
- **New fix:** `spawncatch` (safe): an error in a `spawn()` block no longer runs a `try` around the `spawn()`, which could hang DreamDaemon.
- **New fix:** `querytext` (safe): a `/database/query` whose text isn't text, such as `new /database/query(src, "text")`, no longer crashes DreamDaemon.
- **New fix:** `splitchar` (safe): `splittext_char()` on non-ASCII text takes Start and End as `splittext()` does, and a regex delimiter with a Start no longer crashes.
- **New fix:** `jpeggray` (safe): a grayscale JPEG icon keeps its shades of gray instead of turning every pixel but black into white.
- **New fix:** `jpeghang` (safe, Windows): a truncated or damaged JPEG no longer hangs DreamDaemon on a message box.
- **Fix change:** `dbbignum` (safe): also covers numbers such as 1.95 and 1.9375, which a database query stored as `NULL` or infinity.
- **New fix:** `jpegcrash` (safe, Windows): a CMYK JPEG, or one with a bad marker after its pixels, no longer crashes DreamDaemon.

## 8.2.4

- **BYOND 516.1693:** Marks relevant patches fixed as well as adapts patches to work with the new executables.

## 8.2.3

- **BYOND 516.1692:** Adapts the dependency guards to the new executables.

## 8.2.2

- **BYOND 516.1690 and 516.1691:** Marks relevant patches fixed as well as adapts patches to work with the new executables.
- **Patch change:** `seenclear` (Windows and Linux): answers the per-client unseen-record check by scanning pool memory order instead of following the record list.

## 8.2.1

- **New:** `dmfast-install-oss.exe`, we now release a build only using the open-source code, without the private patches.
- **Fix:** Fixed a typo in `--offline` back to the intended `-offline` to match the other DreamDaemon flags.

## 8.2.0

- **New feature:** `--offline` (DreamDaemon): `DreamDaemon game.dmb 5000 --offline` skips BYOND's hub connection for a faster startup time.
- **New patch:** `procshare` (DreamDaemon): each type's proc table keeps only the procs it defines, and calls by name look the rest up in its parents. ~475 MB less memory on tg (~34%) and ~20% faster world load.
- **New fix:** `mutableref` (safe): a `/mutable_appearance` keeps its look after its source is deleted, keeps `render_target` and `render_source` set at runtime, and no longer leaks the appearance it was made from.
- **New fix:** `filterleak` (safe): writing a var on a filter no longer leaks memory.
- **New fix:** `visleak` (safe, Windows): an image put in and taken out of `vis_contents` no longer leaks memory.
- **New fix:** `utf8leak` (safe): `html_decode()`, `url_decode()` and `params2list()` of text that isn't UTF-8 no longer leak memory.
- **New fix:** `overlayleak` (safe, Windows): using a `/mutable_appearance` whose overlays changed no longer leaks memory.
- **New fix:** `sha1leak` (safe): `sha1()` no longer leaks memory.
- **New fix:** `dbleak` (safe): `/database/query`'s `GetRowData()` and `Columns()` no longer leak their lists.
- **New fix:** `callleak` (safe): `call()` and `call_ext()` with `arglist()` or named args no longer leak their args. BYOND 516.1693 fixed `call_ext(lib, fn)`, but a `load_ext()` handle's long arglist still leaks, so the fix covers that.
- **New fix:** `overridetype` (extended): a subtype with the same name as a proc on its type (`/obj/door/open` and `/obj/door/open()`) is its own type instead of being merged into the proc or reported as a duplicate.
- **New fix:** `outputleak` (safe): `..()` in `operator<<` and `operator>>` overloads no longer leaks its args, including when `>>` fails with "bad input src".
- **New fix:** `inputop` (safe): `A >> x` with an `operator>>` overload no longer crashes DreamDaemon or corrupts memory.
- **New fix:** `shiftassign` (safe): `<<=` and `>>=` with a shift overload (`operator<<`, `operator<<=`, ...) store its result instead of leaving the var unchanged.
- **New fix:** `overloadcatch` (extended): a `try` around an operator catches errors thrown in its overload instead of sending them to `world/Error`.
- **New fix:** `await` (safe): `call_ext()` with await no longer leaves its library name or handle under its result, leaks its last arg, or breaks its `load_ext()` handle.
- **New client fix:** `minlayout` (safe): setting a control's size or position while the window is minimized no longer breaks the layout.

## 8.1.0

- **Fixed:** Fixed support for BYOND 516.1689.
- **Fixed:** dmfast works alongside auxtools 3 fully now and is checked in CI.
- **New:** dmfast installs itself about 4x faster (DreamDaemon ~190 ms -> ~50 ms), so worlds reach `world/New` ~10% sooner and compiles finish ~2% sooner.
- **New patch:** `childpos` (compiler): a node's position among its parent's children is found 8 at a time. ~1.5% faster compiles on Windows.
- **New patch:** `varmerge` (Linux): building each type's var list at load appends inherited vars in order instead of searching for each one's place. ~6% faster world load.
- **New patch:** `refskip` (Windows): reference counting skips BYOND's exception frame for the value types that need nothing or one helper call. ~10% less in-round CPU.
- **New patch:** `procname`: calling a proc by name remembers where each name was found in a type's proc table instead of searching it every time. ~4% faster proc calls.
- **New patch:** `valret` (Windows): BYOND's small functions that return a value no longer stall the CPU on every call. ~2% faster proc calls.
- **Patch fix:** `strtree` (Linux): DreamDaemon no longer aborts with "realloc(): invalid pointer" when it exits on a bad command-line option.
- **Patch change:** `filter` (compiler) now answers most name misses from a Bloom filter. ~1% faster compiles.
- **Patch change:** `profcpu` (extended, Linux): the profiler's clock makes ~95% fewer system calls. ~15% faster tgstation world load.

## 8.0.0

- **New:** `--client [which]` (Windows) patches DreamSeeker with opt-in client fixes: `safe` by default, or `--client extended`.
- **New:** `--audit` (Windows) checks DreamSeeker's patched DLLs against the stock ones in `bin/backup/`.
- **New:** `--no-compiler` leaves the compiler stock.
- **Changed:** `--no-runtime` is now `--no-server`, `--runtime` is gone, and `--uninstall` takes no other option.
- **Changed:** the installer keeps the stock programs in `bin/backup/` instead of as `<name>_orig`.
- **Changed:** the list initialization patch key `pairs` is now `listinit`.
- **Changed:** `jsonutf` is now in the `extended` tier since its output can differ from stock.
- **New client fix:** `rscdownload` (safe): fast `preload_rsc` downloads are no longer cancelled midway. Same bug as `httpexport`.
- **New client fix:** `particles` (safe): a set of more than 10,922 icon particles no longer writes past BYOND's index buffer, and particle drawing is much faster.
- **New client fix:** `voices` (safe): up to 128 sounds play at once instead of 32, so many effects no longer silence background sounds.
- **New client fix:** `chainmem` (safe): a long chain of runtime icons is drawn 13 links at a time, so DreamSeeker no longer holds every link in memory.
- **New client fix:** `commandlinks` (safe): fixes the 'dozen duplicate dreamseekers' issue.
- **New client fix:** `echostereo` (safe): a sound with `echo` or `environment` but no position keeps its stereo instead of being downmixed to mono.
- **New client fix:** `pitchretune` (safe): changing a playing sound's `pitch` no longer stutters.
- **New client patch:** `objsearch` (safe): much much faster verb panels.
- **New client fix:** `hiddenmap` (safe): a map control that isn't showing is no longer drawn while hidden, so animated icons on it no longer make movement on the main map stutter.
- **New client patch:** `drawbatch` (safe): map icons stay batched instead of a draw call each when icons with and without `PIXEL_SCALE` mix, for less client CPU per frame.
- **New client fix:** `soundpriority` (extended): a higher sound priority keeps its channel instead of being the first silenced.
- **New fix:** `filtername` (extended): adding a named filter to `filters` replaces the filter of that name instead of keeping both.
- **New fix:** `finalpath` (breaking): `final` before a proc or var in a type's path (`/foo/final/bar()`) is the `final` modifier instead of a type `/foo/final`.
- **New fix:** `httpexport` (safe, Windows): `world.Export()` of an `http://` URL no longer gets cut off or crashes DreamDaemon on a big or fast response.
- **New fix:** `iconchain` (extended): an icon rebuilt over and over from an atom's own runtime icon is stored as pixels every 13 rebuilds, so clients no longer load a chain of icons as long as the number of rebuilds (minutes, gigabytes, crashes).
- **New fix:** `varoverride` (safe): in a project with about 65,500 names, a child type's override of a var its parent sets at runtime (a `list()`, for example) is no longer ignored.
- **New patch:** `truth` (DreamDaemon, Linux): faster `if(x)`, `!x`, `&&`, and `||` on numbers. ~1% less CPU usage in-round.
- **New patch:** `varread` (DreamDaemon, Windows): faster reads of user-defined vars by name. ~1% less CPU usage in-round.
- **New patch:** `treeskip` (DreamDaemon): faster map sending by skipping a player's records that have no changes to send. ~2-5% less `map_cpu`.
- **New patch:** `msgpool` (DreamDaemon): map sending reuses its message pools instead of building and freeing one per map thread every tick.

## 7.0.0

- **Fixed:** dmfast's allocator (Windows) no longer tears itself down at process exit to prevent some edge cases.
- **Fixed:** `initvar` (Linux) now installs alongside the `getvar` patch.
- **Changed:** the fix selection accepts `experimental`, which turns on experimental fixes of the chosen tiers.
- **Changed:** the `DMFAST_STATS` summary line lists keys instead of bit masks.
- **Changed:** the proc-table index patch key `resids` is now `procs`.
- **Changed:** internal reordering and restructuring of the patch system.

## 6.3.0

- **New patch:** `argload` (DreamDaemon, Linux): faster reference counting. ~18% less CPU usage in-round.
- **New patch:** `seenclear` (DreamDaemon): faster map sending by clearing "seen" marks in memory order. ~12% less `map_cpu` with 50 players.
- **New patch:** `mapskip` (DreamDaemon): faster map sending by skipping objects a player already sees unchanged. ~10% less `map_cpu` with 50 players.
- **New patch:** `getvar` (DreamDaemon, Linux): faster var reads by avoiding the same CPU stall as `argload`. ~7% less CPU usage in-round.
- **New patch:** `turfvar` (DreamDaemon): faster turf var reads on multi-z maps by keeping each turf hash chain in z-level order. ~2.5% less CPU in-round on a 12-z map.
- **New patch:** `turfpf` (DreamDaemon): faster map sending by loading the next turfs' contents into cache ahead of time. ~16% less `map_cpu` with 50 players.
- **New patch:** `locidx` (DreamDaemon): faster `view()`/`range()` by indexing the list being built. ~N× faster with N objects/turf.
- **Internal:** dmfast's allocator (Linux) returns at once on `free(NULL)`, which BYOND does three times per proc return. ~3% faster small proc calls.
- **Internal:** dmfast's allocator (Linux) runs mimalloc's full-heap collect walk 100× less often. ~7% less CPU in heavy allocation churn.

## 6.2.0

- **New patch:** `iconcopy` (DreamDaemon, 516.1663+): drawing a state from a .dmi no longer makes and frees a zeroed pixel buffer for every frame of the file. `getFlatIcon` on a dressed human is 2.7× faster.
- **New patch:** `iconstates` (DreamDaemon, 516): `icon_states()` no longer scans its list once per state, which made it quadratic in the number of states. 1.3× faster.
- **New fix:** `profself` (safe): in the profiler, a proc stopped by "Maximum recursion level reached" or by a call with wrong arguments no longer gets a self CPU time far above its total CPU time, or a negative one.
- **New fix:** `profcpu` (extended, Linux): the profiler's CPU times count only the thread running procs.
- **New fix:** `iconwrap` (safe): a runtime `/icon` modified tens of thousands of times no longer freezes the server or breaks.

## 6.1.0

- **New fix:** `dbclose` (safe) backports BYOND 516.1670's `/database` fix to older builds, where reusing a closed database crashed stock BYOND and silently corrupted memory under dmfast's allocator.
- **Fixed:** `dm -o` and `dm -code_tree` could crash: they compile twice in one process, and the proto index still pointed into memory the first compile had freed.
- **Fixed:** the `pickweight` fix missed many picks whose last weight is 0, e.g. `pick(1;"a", 1;"b", 1;"c", 1;"d", 0;"e")` still crashed the world.
- **Fixed:** the `callref` fix now also covers the other failed `call()`s: a null, number or datum callee, `arglist()` or named arguments, and `call_ext()` libraries.
- **Fixed:** the `macrospace` fix broke `c ? MACRO:b`; a single `:` after a macro keeps its space again.
- **Fixed:** with `tick0`, the extra `/world/Tick` at time 0 saw a huge `world.tick_usage`.
- **Fixed:** on Linux, with `inodes`, a `readdir` entry could be overwritten by later reads of other directories on the same thread.
- **Fixed:** with the `tickinit` or `tick0` fix on, starting byond-tracy crashed DreamDaemon on the first tick.
- The DM test suite runs about 10× faster and finishes on Windows. A stock crash that dmfast hides fails the run unless it is a known BYOND bug fixed in later builds (then a warning).

## 6.0.1

- **Fixed:** on Linux, the `callref` fix broke `call("name")(...)`: every call by name failed with "bad proc".
- `num2sig` moves to the `breaking` tier: `num2text(N, 100)`, used to print ids exactly, became a 100-digit string.
- CI runs regression worlds (`tests/fixes/keep`) and the DM test suite (spacestation13/dm-test-suite) against stock BYOND and dmfast.

## 6.0.0

- **Opt-in bug fixes:** dmfast now carries 24 fixes for BYOND bugs, off unless you turn them on. 
  - For example, `dmfast-install --fixes safe`. `safe` or `extended` is recommended. See [BUGFIXES.md](BUGFIXES.md).
- **Guided install:** double-click the installer (or run it bare in a Linux term) to set it up step by step.

## 5.0.0

- **DreamDaemon is sped up by default.** The installer now patches DreamDaemon too; pass `--no-runtime` to leave it stock. `--runtime` is no longer needed (still accepted).
- **Less memory:** dmfast's allocator now uses mimalloc only for small blocks and the system heap for larger ones: about 100 MB less on a large world load, same speed. `mimalloc-redirect32.dll` is no longer installed; upgrading removes it.
- **Sorted maps:** the `sortmerge` key is gone; `DMFAST_DISABLE=sortmap` now turns off both the merge and the insert patch.
- **Removed:** DreamDaemon's `.dmb` read buffer, which measured no gain. The compiler's `dmbbuf` stays.

## NEXT MAJOR VERSION

- Rename the `resids` patch key to `procids`
