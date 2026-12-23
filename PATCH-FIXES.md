# How BYOND could fix these

Each dmfast patch works around a slow spot in BYOND. Fixing them in BYOND would be simpler and faster than patching from outside.

Most of the problems are one of three kinds:

- **Searching from the start every time.** Finding a free slot or a matching item by checking every entry from the beginning. This gets slower as the table grows, so over a whole compile it's slower still.
- **Growing by one.** Making an array one entry (or ten) bigger each time it fills up, so it gets copied over and over. Growing it by a fraction of its size instead (dmfast uses 2× for most tables, 1.125× for sorted maps) fixes this ([geometric expansion](https://en.wikipedia.org/wiki/Dynamic_array#Geometric_expansion_and_amortized_cost)).
- **Lookup trees that never get balanced.** Binary search trees fed mostly sorted input turn into long chains. A hash table or a balanced binary tree fixes this.

## Estimated wins

**Saves** is how much slower things get when only that fix is taken away and all the others stay in, on tgstation (Windows). MB is how much more peak memory the fix uses. `map_cpu` numbers are with ~50 players.

**% of fast** is the saving as a share of our fully-patched time. Some patches overlap, so taking one away can look cheaper than it is.

## Compiler - given stock time of 30 s

| Area | Saves | % of fast | What's slow | Fix |
|---|---|---|---|---|
| Directory listings (Linux) | 12.2 s | 490% | Matching file names case-insensitively lists every directory on the way, then opens each entry to see whether it's a directory. | Cache each listing until the directory changes, and take the file type from the listing. |
| String table | 18.2 s | 430% | Adding a string scans for a free slot from the start, and the table grows 10 slots at a time. | Start from the lowest slot that might be free. Double the table when full. |
| File reading and writing | 1.49 s | 35% | Files are read and written a character at a time through locking calls, and the `.dmb` writer asks the OS for the file position before every string. | Use the non-locking calls (one thread uses these files) or read and write in blocks. Track the position yourself. |
| Memory allocator | 0.69 s | 16% | The system allocator takes a lock on every call. | Use a faster allocator, such as [mimalloc](https://github.com/microsoft/mimalloc), with a heap per thread, for small blocks; keep large ones on the system heap, which doesn't round them up. |
| Name resolution | 0.61 s, +3 MB | 15% | Resolving a name checks every child of every enclosing scope, including scopes that don't declare it. | Keep a set of the names each scope declares, and skip scopes without the name. |
| Other id tables | 0.68 s | 16% | They scan for a free slot from the start, like the string table. | Start from the lowest slot that might be free. Growing by 10 is fine here: these tables stay small. |
| File lookups (Windows) | 0.61 s, +18 MB | 14% | The same file existence and attribute questions go to the OS over and over. | Cache the answers for the compile, and clear the cache when the compiler writes a file. |
| Identifier tree rebuilds | 0.54 s | 13% | The identifier tree is rebuilt from scratch every 256 inserts. | Rebuild less often, or replace the tree with a hash table. |
| Parent lookup | 0.52 s | 12% | Finding a type's parent scans its children (up to ~1,400) every time. | Store the parent on the type, or cache it until the children change. |
| Character checks (Windows) | 0.32 s | 8% | Checks like "is this a letter" look up the locale on every call. | Use a 128-entry [lookup table](https://en.wikipedia.org/wiki/Lookup_table) for ASCII. |
| Id lists | 0.33 s, +10 MB | 8% | Id lists are found through a tree that only rebalances at depth 256. | Use a hash table keyed by the list's contents. |
| Pair lists | 0.30 s | 8% | Finding a pair list checks every stored list, and storage grows one entry at a time. | Use a hash table. Double the storage when full. |
| Resource lookup | 0.19 s | 5% | Finding a resource by file name compares it with each resource in turn. | Use a hash table from file name to resource. |
| Exit | 0.18 s | 5% | After saving, the compiler frees every object one at a time before exiting. | Exit once the `.dmb` is saved; the OS frees everything at once. |
| Progress check | up to 0.25 s | up to 4% | The progress thread polls every 250 ms, so a finished compile can idle up to 0.25 s. | Poll every 10 ms, or signal the thread when the compile finishes. |
| Identifier lookup | ~0.13 s | ~3% | Identifier and path lookups walk a tree, comparing strings at each step, though most find an existing entry. | Use a hash table. |
| String lookup | ~0.1 s, +26 MB | ~3% | Finding an existing string walks an unbalanced tree, comparing strings at each step. | Use a hash table from string to id. |
| Child lookup | ~0.1 s | ~2% | Finding a child by name scans all of the type's children. | Give types with many children a name-to-child index. |
| Proto lookup | ~0.1 s, +13 MB | ~2% | Lookups walk a tree comparing whole key arrays, though most find an existing entry. | Put a hash table in front of the tree. |
| `.dmb` write buffer | ~0.1 s | ~1% | The `.dmb` is written in 4 KB pieces. | Use a 1 MB buffer. |
| Compile passes | ~0.1 s | ~1% | Every pass visits every node, including finished leaves that have nothing left to do. | Skip finished nodes that have no children. |
| Id arrays | ~0.1 s | ~1% | Appending to an id array grows it by exactly one entry. | Double the capacity when full. |

## DreamDaemon - given stock time of 7 s until world/New

| Area | Saves | % of fast | What's slow | Fix |
|---|---|---|---|---|
| Sorted maps | 2.42 s, +6 MB | 210% | Each insert into a small sorted map reallocates it to exactly one more entry, and merging two maps inserts entries one at a time, shifting and reallocating each time. | Grow the array geometrically when full. Merge both sorted arrays in one pass ([merge algorithm](https://en.wikipedia.org/wiki/Merge_algorithm)) into an array of the exact size. |
| `.dmb` reading | 1.16 s | 100% | The `.dmb` is read a byte at a time through locking calls, and the reader asks the OS for the file position before every string. | Read whole values, or the whole file, at once. Track the position yourself. |
| Proc table | 1.04 s | 91% | While the world loads, each proc it registers is compared with every proc already in the table. | Use a hash table. |
| String lookup | 0.23 s, +5 MB | 20% | Every string lookup walks an unbalanced tree. | Use a hash table. |
| Type proc tables | 0.21 s, −475 MB | 26% | Every type gets its own copy of the table of procs callable on it by name: its own names plus its parent's whole table (on tg ~460 MB). | Keep only the names a type defines and look the rest up in its parents' tables, remembering the answers and misses. |
| Var list merge (Linux) | ~0.1 s | ~7% | Each type's var list is built by inserting its parent's vars one at a time, each at the place a binary search over the list so far finds, though the parent's list is already in that order (Windows has the same insert loop). | Copy the parent's list, then merge in the type's own vars; or check the last entry before searching. |
| CRC-32 checksum | 0.07 s | 6% | The checksum is computed one byte per step. | Process eight bytes per step ([slicing-by-8](https://en.wikipedia.org/wiki/Computation_of_cyclic_redundancy_checks#Byte-slicing_using_multiple_tables)); same result. |
| Var list inheritance (Windows) | 0.04 s | 4% | A type with no vars of its own rebuilds its parent's var list and gets the same list back. | Reuse the parent's list. |
| Memory allocator | 0.04 s, +8 MB | 3% | Same as the compiler. | Same as the compiler. |
| .dmi keywords (Windows) | 0.03 s | 3% | Comparing .dmi metadata keywords makes locale lookups for every character. | Use 256-entry lookup tables. |
| String table load (Windows) | ~0.02 s | ~2% | After the load, a rebuild re-checks every entry's checksum (always passing) and relinks the tree the load just built. | Skip the re-check after a fresh load. With a hash table for string lookups, skip the relink too. |

### In-round

| Area | Saves | What's slow | Fix |
|---|---|---|---|
| `icon_states()` lists | `icon_states()` - 1.3x | Each state name goes in with `L[name] = null`, and every key the list doesn't have yet is first searched for in the whole list: quadratic in the number of states. | The builder's list only gets keys through that set, so a key the tree misses is new. |
| Icon state copy | `getFlatIcon` - 2.5x | Drawing one state from a .dmi copies the whole file's icon, and copying each frame first makes a zeroed buffer of the world's icon size, then frees it to share the source frame's pixels. | Copy only the state being drawn. |
| Turf contents | ~16% `map_cpu` | For each player, map sending visits every turf in view and finds its contents through a hash chain, then each object through an id table: a chain of cache misses per turf, one turf at a time. | Prefetch the next turfs' contents while handling the current one, or keep each turf's contents next to the turf. |
| Map sending | ~12% `map_cpu` | Every tick, for every player, map sending clears a "seen" mark on each object that player knows about by following a list in id order, which jumps all over memory. | Clear the marks in memory order, or use a tick counter instead of a mark that needs clearing. |
| Unchanged objects | ~10% `map_cpu` | For each object a player already sees, map sending builds and destroys a full temporary record (with an exception frame) just to look the object up, even when nothing changed. | Look the object up first; only build the record when it is new or changed. |
| Message pools | ~1-2% `map_cpu` | Every tick, each map thread that sends anything allocates a new pool of 256 messages (~270 KB) and constructs all of them, and the main thread destroys and frees it after sending. | Keep each thread's pool from tick to tick; its messages already go back to its free list. |
| Reference counting (Linux) | ~18% in-round | The functions that add and drop a value's reference read their 8-byte argument in one load, but callers wrote it as two 4-byte halves, so the CPU stalls on every call. | Read the argument as two halves (as the Windows build does), or pass values by pointer. |
| Reference counting (Windows) | ~10% in-round | The functions that add and drop a value's reference set up an exception frame and stack cookie before switching on the value's type, though for null, numbers, and 32 other types the case does nothing, and for 28 more it only calls one helper. | Check the type at the call, or in a small function without the frame, and enter the full function only for the types that need it. |
| Var reads (Linux) | ~7% in-round | Reading a variable by name (`a.b`) reads the 8-byte value in one load right after the caller wrote it as two 4-byte halves, the same stall as reference counting. | Read the value as two halves, or pass it by pointer. |
| Turf var lookup | ~2.5% in-round (12 z-levels) | Turf var records share at most 65,536 hash buckets (the lookup masks to 16 bits), so on a big multi-z map each chain holds one record per z-level. New records go to the front and each new z-level reverses every chain, so the station level ends up last. | Use the full hash mask, or a per-turf array instead of the hash. |
| Var lookups (Windows) | ~1.2% in-round | Reading a var by name (`a.b`) that the object hasn't changed computes its type and searches the type's initial values, then its declarations, on every read. | Look each name up once per type: a per-type hash table, or a var slot resolved at compile time. |
| Truth tests (Linux) | ~1.1% in-round | `if(x)`, `!x`, `&&`, and `\|\|` test a number by loading it onto the x87 stack and comparing it with zero. | Test its bits: a number is false exactly when `bits & 0x7FFFFFFF` is 0. Or compare with SSE, as the Windows build does. |
| Proc lookups by name | ~4% on proc calls | Calling a proc by name binary-searches the type's sorted array of proc names; on a type with hundreds of procs most steps miss the cache. | A hash table per type, or resolve the proc's slot when the code is compiled. |
| Value returns (Windows) | ~2% on proc calls | Small functions that build a value to return write its type byte into a stack slot and read the slot back as 4 bytes. The CPU can't forward a 4-byte load from a 1-byte store, so every call waits for the store. | Build the value in registers (`movzx` the type into `eax`), or zero the slot first. |
| `view()`/`range()` | ~N× with N objs/turf | Each atom added to the result is first searched for in the whole list built so far: quadratic in the number of atoms in range. | Keep a hash set of the list being built (or mark atoms while building). |

## Memory

Most of these speedups trade some memory for speed. Measured on Windows with large SS13 codebases:

| | Stock peak (private) | dmfast peak (private) |
|---|---|---|
| Compile | 433 MB | 483 MB |
| Daemon - world load<br>(small codebase) | 358 MB | 370 MB |
| Daemon - world load<br>(large codebase) | 690 MB | 710 MB |

Most of the compiler's extra is the lookup tables the speedups add. You can always disable individual patches, though keep in mind some overlap.