"""Running a BYOND build's programs; shared by compat.py, fixtest.py, dmtests.py and naptime.py."""
import hashlib, os, platform, shutil, subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WIN = platform.system() == "Windows"
OS = "windows" if WIN else "linux"
DM, DD = ("dm.exe", "dd.exe") if WIN else ("DreamMaker", "DreamDaemon")
BACKUP = "backup"  # where the installer keeps the stock programs, in the BYOND build's bin
TIMEOUT = 124  # exit code of a run that hit its time limit (as timeout(1))


def env(bin_dir, **vars):
    """The environment for a program of the BYOND build in bin_dir (or a stock one in its backup/): DMFAST_FIXES only
    when given, and no RUST_MIN_STACK (a Rust build setting; inherited, it sets the stack of every thread a world's
    Rust library starts, and 8 MiB stacks run a 32-bit DreamDaemon out of address space when rust-g runs hundreds of
    jobs). The build's libraries are on the search path, for a program in backup/ too."""
    bin_dir = Path(bin_dir)
    if bin_dir.name == BACKUP:
        bin_dir = bin_dir.parent
    e = {k: v for k, v in os.environ.items() if k not in ("DMFAST_FIXES", "RUST_MIN_STACK")}
    if WIN:
        e["PATH"] = str(bin_dir) + os.pathsep + e.get("PATH", "")
    else:
        e["LD_LIBRARY_PATH"] = str(bin_dir)
    e.update(vars)
    return e


def run(cmd, cwd, env, limit):
    """(exit code, output). Signals become 128 + signal; TIMEOUT on time limit."""
    try:
        p = subprocess.run([str(c) for c in cmd], cwd=cwd, env=env, timeout=limit,
                           stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        rc, out = (128 - p.returncode if p.returncode < 0 else p.returncode), p.stdout
    except subprocess.TimeoutExpired as e:
        rc, out = TIMEOUT, e.stdout or b""
    return rc, out.decode("utf-8", "replace").replace("\r", "")


def peak(cmd, cwd, env, limit):
    """(exit code, peak memory in MB) of a run, as run(): its peak working set (Windows) or resident set (Linux),
    which shows small leaks a heap's committed reserve hides."""
    p = subprocess.Popen([str(c) for c in cmd], cwd=cwd, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if not WIN:
        try:
            _, status, usage = os.wait4(p.pid, 0)  # no timeout: memory runs are short
        finally:
            p.returncode = 0
        return os.waitstatus_to_exitcode(status), usage.ru_maxrss / 1024
    import ctypes
    from ctypes import wintypes

    class Counters(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + \
                   [(n, ctypes.c_size_t) for n in ("peak_ws", "ws", "a", "b", "c", "d", "pagefile", "peak_pagefile")]
    try:
        rc = p.wait(limit)
    except subprocess.TimeoutExpired:
        p.kill()
        p.wait()
        rc = TIMEOUT
    m = Counters()
    m.cb = ctypes.sizeof(m)
    ctypes.windll.psapi.GetProcessMemoryInfo(int(p._handle), ctypes.byref(m), m.cb)
    return rc, m.peak_ws / 2**20


def crashed(rc):
    """A run's exit code means the process died (signal on Linux, NTSTATUS exception on Windows)."""
    return rc in (134, 139) or rc >= 0xC0000000 or (WIN and rc == 3)


# Log lines that aren't the world's: dmfast's own, and BYOND's report of the hub's port check
NOISE = ("dmfast", "The BYOND hub reports that port")


def world_lines(text):
    """What a world printed: the non-blank lines after BYOND's banner ("Welcome BYOND!"), without NOISE."""
    lines = text.replace("\r", "").splitlines()
    banner = next((n for n, line in enumerate(lines) if "Welcome BYOND" in line), None)
    if banner is None:
        return []
    return [line for line in lines[banner + 1:] if line.strip() and not line.startswith(NOISE)]


def dmfast_lines(text):
    return [l for l in text.replace("\r", "").splitlines() if l.startswith("dmfast: ")]


def sha16(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()[:16]


def bins(fast, stock=None):
    """(fast dm, fast dd, stock dm, stock dd); stock defaults to the stock programs in backup/ beside dmfast."""
    fast = Path(fast).resolve()
    if stock:
        stock = Path(stock).resolve()
        return fast / DM, fast / DD, stock / DM, stock / DD
    return fast / DM, fast / DD, fast / BACKUP / DM, fast / BACKUP / DD


def offline(dm, dd, work):
    """("-offline",) for dmfast's DreamDaemon, so a world exits without BYOND's second of waiting for the hub. () on a
    build where a world doesn't exit cleanly with it: BYOND 515.1647 and 516.1648 segfault on exit when they can't
    reach the hub, with or without dmfast. Stock refuses the option (and exits 0 without running the world)."""
    work.mkdir(parents=True, exist_ok=True)
    (work / "probe.dme").write_text("/world/New()\n\tshutdown()\n")
    run([dm, "probe.dme"], work, env(dm.parent), 120)
    flags = ("-offline",)
    rc, out = run([dd, "probe.dmb", "-trusted", "-invisible", "-ip", "127.0.0.1", *flags], work, env(dd.parent), 60)
    return () if rc or "invalid option" in out else flags


def intentional(suite):
    """{test: [fix keys]} of tests/intentional.txt's lines for that suite."""
    listed = {}
    for line in (ROOT / "tests" / "intentional.txt").read_text("utf-8").splitlines():
        if line.startswith(suite + " "):
            _, test, key, _ = line.split(None, 3)
            listed.setdefault(test, []).append(key)
    return listed


def without(fixes, keys):
    """The DMFAST_FIXES value `fixes` with `keys` left out."""
    return ",".join([fixes, *("-" + k for k in keys)])


def bash():
    """A bash for the tests' generator scripts: Git's on Windows (System32's is WSL's)."""
    git = Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "Git" / "bin" / "bash.exe"
    return str(git) if WIN and git.exists() else shutil.which("bash") or "bash"
