#!/usr/bin/env python3
"""Runs naptime's main suite (tests/naptime) on stock and dmfast and compares results per case.

usage: naptime.py [-s <stock bin dir>] [-f <fixes>]... <dmfast bin dir>

Runs each DMFAST_FIXES value given (default: none, safe, extended). A case may only differ from stock by passing where
stock fails, or (not with none) as tests/intentional.txt lists. With none, the .dmb must be identical too.
Stock defaults to the stock programs in backup/ beside dmfast. Exits non-zero on a failure.
"""
import argparse, re, shutil, sys, tempfile
from pathlib import Path

import byond

SUITE = byond.ROOT / "tests" / "naptime"
LEVELS = ("none", "safe", "extended")
DD_ARGS = ["-close", "-invisible", "-quiet", "-safe", "-ip", "127.0.0.1", "-params", "verbose=1"]
RESULT = re.compile(r"^(PASS|FAIL|ERROR|SKIP|XFAIL|XPASS|UNSUPPORTED|UNAVAILABLE) (\S+)", re.M)
# (stock, dmfast) results of a bug dmfast fixes
FIXED = {("XFAIL", "XPASS"), ("FAIL", "PASS"), ("ERROR", "PASS")}


def side(dm, dd, fixes, t):
    """Builds and runs the suite in t: (.dmb hash or None, {case: result} or None if it didn't finish, output).
    Both sides use the same t: the .dmb holds its path."""
    shutil.rmtree(t, ignore_errors=True)
    shutil.copytree(SUITE, t, ignore=shutil.ignore_patterns(".git*"))
    env = byond.env(dm.parent, DMFAST_FIXES=fixes)
    rc, out = byond.run([dm, "naptime.dme"], t, env, 120)
    dmb = t / "naptime.dmb"
    if rc or not dmb.exists():
        return None, None, out
    h = byond.sha16(dmb)
    rc, out = byond.run([dd, "naptime.dmb", *DD_ARGS], t, env, 180)
    log = t / "naptime.log"  # where 516.1665 writes instead
    if log.exists():
        out += log.read_text("utf-8", "replace")
    done = not rc and re.search("^DONE$", out, re.M)
    return h, {case: result for result, case in RESULT.findall(out)} if done else None, out


def details(out, case):
    """The failure messages under the case's result line."""
    lines = out.splitlines()
    start = next((n for n, l in enumerate(lines) if l.split()[1:2] == [case]), len(lines))
    found = []
    for line in lines[start + 1:start + 8]:
        if not line.startswith("  "):
            break
        found.append(line.strip())
    return found


def differences(stock, fast, fixed):
    return {case: (stock.get(case), fast.get(case)) for case in sorted(stock.keys() | fast.keys())
            if stock.get(case) != fast.get(case) and (stock.get(case), fast.get(case)) not in fixed}


def check(fast, stock=None, levels=LEVELS):
    """Prints the report and the "naptime: " line. Returns (failed, summary)."""
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # cases print any text; Windows pipes default to cp1252
    if not (SUITE / "naptime.dme").is_file():
        print("tests/naptime is empty: git submodule update --init")
        return True, "no suite"
    fdm, fdd, sdm, sdd = byond.bins(fast, stock)
    listed = byond.intentional("naptime")
    failed, counts = False, []
    with tempfile.TemporaryDirectory(prefix="naptime-") as tmp:
        t = Path(tmp) / "suite"
        stock_dmb, base, stock_out = side(sdm, sdd, "none", t)
        if base is None:
            print(stock_out[-3000:])
            print("::warning::naptime: stock BYOND doesn't finish it, so there is nothing to compare")
            return False, "n/a"
        for level in levels:
            fixes, without = level, []
            dmb, got, out = side(fdm, fdd, fixes, t)
            if dmb is None and "compile" in listed and level != "none":
                without = listed["compile"]
                fixes = byond.without(level, without)
                dmb, got, out = side(fdm, fdd, fixes, t)
            if got is None:
                print(out[-3000:])
                print(f"::error::naptime: dmfast (DMFAST_FIXES={fixes}) doesn't {'compile' if dmb is None else 'finish'} it")
                failed = True
                counts.append(f"{level}: broken")
                continue
            if level == "none" and dmb != stock_dmb:
                print("::error::naptime: .dmb differs from stock (DMFAST_FIXES=none)")
                failed = True
            diffs = differences(base, got, set() if level == "none" else FIXED)
            expected = [case for case in diffs if case in listed] if level != "none" else []
            intentional = {"compile"} if without else set()
            if expected:
                again = side(fdm, fdd, byond.without(fixes, [k for c in expected for k in listed[c]]), t)[1]
                if again is not None:
                    gone = set(expected) - differences(base, again, FIXED).keys()
                    intentional |= gone
                    diffs = {c: d for c, d in diffs.items() if c not in gone}
            if diffs:
                failed = True
                print(f"::error::naptime: differs from stock with DMFAST_FIXES={fixes} (case, stock, dmfast):")
                for case, (s, f) in diffs.items():
                    print(f"  {case}\t{s}\t{f}")
                    for side_name, text in (("stock", stock_out), ("dmfast", out)):
                        for message in details(text, case):
                            print(f"    {side_name}: {message}")
            passes = sum(base.get(c) != got[c] and (base.get(c), got[c]) in FIXED for c in got)
            print(f"naptime {level}: {len(base)} cases, {passes} now pass, {len(intentional)} intentional, "
                  f"{len(diffs)} differences")
            if level == "extended":
                for case in listed.keys() - intentional - diffs.keys():
                    print(f"::notice::naptime: {case} is in tests/intentional.txt but didn't differ")
            counts.append(f"{level}: {len(diffs)}" if diffs else f"{level}: same" if not intentional
                          else f"{level}: {len(intentional)} intentional")
    summary = ", ".join(counts)
    print(f"naptime: {summary}", flush=True)
    return failed, summary


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("-s", dest="stock", help="stock BYOND bin dir")
    ap.add_argument("-f", dest="levels", action="append", help="DMFAST_FIXES to run (repeatable)")
    ap.add_argument("fast", help="bin dir with dmfast installed")
    a = ap.parse_args()
    sys.exit(1 if check(a.fast, a.stock, a.levels or LEVELS)[0] else 0)
