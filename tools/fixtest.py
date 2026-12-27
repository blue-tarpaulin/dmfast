#!/usr/bin/env python3
"""Tests dmfast's opt-in bug fixes (BUGFIXES.md).

usage: fixtest.py [-s <stock bin dir>] <dmfast bin dir> [key...]

tests/fixes/<key>.dme must print <key>.expected with DMFAST_FIXES=<key> and =breaking, and not on stock. Each
tests/fixes/<key>-<name>.dme beside it is only compiled; its errors and warnings follow, as "dm <key>-<name>: ...".
tests/fixes/keep/*.dme must print the same on stock, safe and extended. A fix that didn't install is n/a, and so is
one whose test stock's compiler can't build (it needs a newer BYOND).
A leak fix also has tests/fixes/<key>.leak: an iteration count n, the world's "n" param for memory runs. Its peak
memory's growth from n to 2n iterations must shrink to under a quarter with DMFAST_FIXES=<key>; then stock may print
the expected output.
Stock defaults to the stock programs in backup/ beside dmfast. Exits non-zero on a failure.
"""
import argparse, contextlib, difflib, os, re, shutil, subprocess, sys, tempfile
from pathlib import Path

import byond

TESTS = byond.ROOT / "tests" / "fixes"
# What BYOND prints once a world is up (the hub login's "connected", after any progress dots, and "Logged in
# as" can come mid-run), and its date line.
NOISE = re.compile(r"^(dmfast|Webclient users can visit|http://www\.byond\.com/play/|Or this code can be embedded:"
                   r"|<iframe src=\"http://www\.byond\.com/play/|The BYOND hub reports that port [0-9]+ is not reachable"
                   r"|\.*connected$|Logged in as )"
                   r"|^((Mon|Tue|Wed|Thu|Fri|Sat|Sun) [A-Z][a-z]{2} [ 0-9]{2} [0-9:]{8} [0-9]{4})?\s*$")


def world(dm, dd, fixes, tests, key, work, flags=()):
    """(output as described above, dmfast's lines) of tests/<key>.dme built and run in a fresh dir."""
    t = work / "t"
    shutil.rmtree(t, ignore_errors=True)
    t.mkdir(parents=True)
    for f in tests.glob(f"{key}.*"):
        if f.suffix != ".expected":
            shutil.copy(f, t)
    for f in tests.glob(f"{key}-*"):
        (shutil.copytree if f.is_dir() else shutil.copy)(f, t / f.name)
    if (t / f"{key}-gen.sh").exists():
        # The tests dir as $1, for sources several tests share.
        subprocess.run([byond.bash(), f"./{key}-gen.sh", tests.resolve().as_posix()], cwd=t, check=True)
    env = byond.env(dm.parent, DMFAST_STATS="1", DMFAST_FIXES=fixes)
    _, dm_out = byond.run([dm, f"{key}.dme"], t, env, 120)
    out = ["dm: " + l for l in dm_out.splitlines() if not l.startswith("dmfast") and re.search(r"(error|warning):", l)]
    dd_out = log = ""
    if (t / f"{key}.dmb").exists():
        # -ip 127.0.0.1: loopback only, so Windows doesn't ask for a firewall rule for every fresh copy.
        rc, dd_out = byond.run([dd, f"{key}.dmb", "-trusted", "-invisible", "-logself", "-ip", "127.0.0.1", *flags], t, env, 60)
        log_file = t / f"{key}.log"
        log = log_file.read_text("utf-8", "replace").replace("\r", "") if log_file.exists() else ""
        lines = log.splitlines()
        i = next((n for n, l in enumerate(lines) if "Welcome BYOND" in l), None)
        out += [l for l in ([] if i is None else lines[i + 1:]) if not NOISE.search(l)]
        if rc == byond.TIMEOUT:
            out.append("dd: timed out")
        elif byond.crashed(rc):
            out.append(f"dd: crashed (exit {rc})")
        elif rc:
            out.append(f"dd: exit {rc}")
    else:
        out.append("dm: no .dmb")
    # Compile-only worlds (a fix's compile errors beside a world that runs).
    for extra in sorted(t.glob(f"{key}-*.dme")):
        _, extra_out = byond.run([dm, extra.name], t, env, 120)
        out += [f"dm {extra.stem}: " + l for l in extra_out.splitlines()
                if not l.startswith("dmfast") and re.search(r"(error|warning):", l)]
    # dmfast's own bug reports (e.g. an install-time API used after install) fail the test.
    out += [l for l in byond.dmfast_lines(dm_out + dd_out) if l.startswith("dmfast: bug:")]
    text = "".join(l + "\n" for l in out)
    for d in (dm.parent, t):  # paths in messages differ between runs and machines
        for p in {str(d), d.as_posix()}:
            text = text.replace(p, "#dir")
    return text, byond.dmfast_lines(dm_out + dd_out + log)


def compiles(dm, t, key):
    """Whether dm builds <key>.dme in t (where world() left the test's files)."""
    byond.run([dm, f"{key}.dme"], t, byond.env(dm.parent), 120)
    return (t / f"{key}.dmb").exists()


def growth(dd, fixes, work, key, n, flags):
    """MB the world tests/<key>.dme that world() last built in work/t peaks higher at 2n iterations than at n, or None if
    a run failed."""
    env = byond.env(dd.parent, DMFAST_FIXES=fixes)
    peaks = [byond.peak([dd, f"{key}.dmb", "-trusted", "-invisible", "-ip", "127.0.0.1", "-params", f"n={i}", *flags],
                        work / "t", env, 300) for i in (n, 2 * n)]
    return None if any(rc for rc, _ in peaks) else peaks[1][1] - peaks[0][1]


def diff(a, b, la, lb):
    return "\n".join(list(difflib.unified_diff(a.splitlines(), b.splitlines(), la, lb, lineterm=""))[:24])


def check(fast, stock=None, keys=()):
    """Runs the tests (all, or keys; "keep" selects the regression worlds); prints each result and the
    "fixes: " line. Returns (failed, summary)."""
    fdm, fdd, sdm, sdd = byond.bins(fast, stock)
    keep = not keys or "keep" in keys
    keys = [k for k in keys if k != "keep"] or ([] if keys else sorted(f.stem for f in TESTS.glob("*.dme") if "-" not in f.stem))
    results, counts = [], {"pass": 0, "fail": 0, "na": 0}

    def result(name, kind, label):
        counts[kind] += 1
        results.append(f"{name} {label}")

    with tempfile.TemporaryDirectory(prefix="fixtest-") as tmp, contextlib.ExitStack() as stack:
        work = Path(tmp)
        # inodes runs where inode numbers are 64-bit: in work/ when the repo has them and the temp dir doesn't
        # (WSL's /mnt drives).
        wide = work
        if "inodes" in keys and not byond.WIN and os.stat(work).st_ino < 2**32 and os.stat(byond.ROOT).st_ino >= 2**32:
            (byond.ROOT / "work").mkdir(exist_ok=True)
            wide = Path(stack.enter_context(tempfile.TemporaryDirectory(prefix="fixtest-", dir=byond.ROOT / "work")))
        # Some builds (516.1660-1665) print nothing from any world: their empty results are n/a.
        probe = work / "probe"
        probe.mkdir()
        (probe / "probe.dme").write_text('/world/New()\n\tworld.log << "probe"\n\tshutdown()\n')
        silent = not world(sdm, sdd, "", probe, "probe", work)[0]
        offline = byond.offline(fdm, fdd, work / "offline")

        for key in keys:
            if not (TESTS / f"{key}.dme").exists():
                print(f"::error::fix {key}: no tests/fixes/{key}.dme")
                result(key, "fail", "FAIL")
                continue
            kw = wide if key == "inodes" else work
            fixed, stats = world(fdm, fdd, key, TESTS, key, kw, offline)
            if not any(l.startswith(f"dmfast: fix {key}: ") for l in stats):
                if "dm: no .dmb\n" in fixed:  # a DreamDaemon fix can't have installed if the world never ran
                    if not compiles(sdm, kw / "t", key):
                        print(f"fix {key}: n/a (the test needs a newer BYOND: stock doesn't compile it either)")
                        result(key, "na", "n/a")
                        continue
                    print(f"::error::fix {key}: the test didn't compile with DMFAST_FIXES={key}:\n{fixed}", end="")
                    result(key, "fail", "FAIL")
                    continue
                why = next((l.split(" - ", 1)[1] for l in stats if l.startswith(f"dmfast: disabled fix {key} - ")), "")
                print(f"fix {key}: n/a (didn't install{': ' + why if why else ''})")
                result(key, "na", "n/a")
                continue
            stock_out = world(sdm, sdd, "", TESTS, key, kw)[0]
            all_out = world(fdm, fdd, "breaking", TESTS, key, kw, offline)[0]
            exp_file = TESTS / f"{key}.expected"
            if not exp_file.exists():
                print(f"::error::fix {key}: no tests/fixes/{key}.expected. Stock gave:\n{stock_out}With the fix:\n{fixed}", end="")
                result(key, "fail", "FAIL")
                continue
            expected = exp_file.read_text("utf-8").replace("\r", "")
            if silent and not fixed:
                print(f"fix {key}: n/a (worlds print nothing on this BYOND build)")
                result(key, "na", "n/a")
                continue
            bad = False
            for fx, got in ((key, fixed), ("breaking", all_out)):
                if got != expected:
                    print(f"::error::fix {key}: wrong output with DMFAST_FIXES={fx}:\n{diff(expected, got, 'expected', 'got')}")
                    bad = True
            if bad:
                # A fix that installed only in part lists what it left out, and why.
                print("\n".join(l for l in stats if l.startswith(f"dmfast: fix {key}: ")))
            leak = TESTS / f"{key}.leak"
            leaks = None  # the memory runs' growth in MB without the fix and with it, for a leak fix
            if not bad and leak.exists():
                n = int(leak.read_text("utf-8"))
                leaks = tuple(growth(fdd, fx, kw, key, n, offline) for fx in ("", key))
                if None in leaks:
                    print(f"::error::fix {key}: a memory run failed")
                    bad = True
                elif leaks[0] <= 0 or leaks[1] * 4 > leaks[0]:
                    print(f"::error::fix {key}: from {n} to {2 * n} iterations, memory grows {leaks[0]:.1f} MB without "
                          f"the fix and {leaks[1]:.1f} MB with it")
                    bad = True
            if bad:
                result(key, "fail", "FAIL")
            elif stock_out == expected and key == "inodes" and os.stat(kw).st_ino < 2**32:
                print("fix inodes: n/a (this filesystem has 32-bit inode numbers, so stock works too; the output with the fix is right)")
                result(key, "na", "n/a")
            elif stock_out == expected and not leaks:
                print(f"::warning::fix {key}: stock BYOND already gives the expected output (fixed upstream, or the test doesn't reproduce the bug)")
                result(key, "na", "not needed")
            else:
                crash = " (stock BYOND crashes on this test, as expected)" if "\ndd: crashed" in "\n" + stock_out else ""
                memory_run = f" (memory grows {leaks[0]:.1f} MB without the fix, {leaks[1]:.1f} MB with it)" if leaks else ""
                print(f"fix {key}: pass{crash}{memory_run}")
                result(key, "pass", "ok")

        # Regression worlds: stock, safe and extended must agree.
        for f in sorted((TESTS / "keep").glob("*.dme")) if keep else []:
            name, keep_dir = f.stem, TESTS / "keep"
            stock_out = world(sdm, sdd, "", keep_dir, name, work)[0]
            bad = False
            for tier in ("safe", "extended"):
                got = world(fdm, fdd, tier, keep_dir, name, work, offline)[0]
                if got != stock_out:
                    print(f"::error::keep {name}: output differs from stock with DMFAST_FIXES={tier}:\n{diff(stock_out, got, 'stock', tier)}")
                    bad = True
            if bad:
                result(f"keep/{name}", "fail", "FAIL")
            elif not stock_out:
                if silent:
                    result(f"keep/{name}", "na", "n/a")
                else:
                    print(f"::error::keep {name}: the world printed nothing")
                    result(f"keep/{name}", "fail", "FAIL")
            else:
                print(f"keep {name}: same as stock")
                result(f"keep/{name}", "pass", "ok")

    summary = f"{counts['pass']} pass" + (f", {counts['fail']} FAIL" if counts["fail"] else "") \
        + (f", {counts['na']} n/a" if counts["na"] else "") + f" ({', '.join(results)})"
    print(f"fixes: {summary}", flush=True)
    return counts["fail"] > 0, summary


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("-s", dest="stock", help="stock BYOND bin dir")
    ap.add_argument("fast", help="bin dir with dmfast installed")
    ap.add_argument("keys", nargs="*")
    a = ap.parse_args()
    sys.exit(1 if check(a.fast, a.stock, a.keys)[0] else 0)
