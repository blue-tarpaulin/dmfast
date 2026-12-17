//! `profcpu`, Linux: `TimeLib::CpuClock` returns the calling thread's CPU time through [`thread_ns`].
//!
//! BYOND reads the clock three times per proc call while profiling, and the thread's CPU time costs a system call
//! (~0.5 µs). The reads come in tight bursts, so within [`WINDOW_NS`] of a reading from the kernel, the clock is that
//! reading plus the wall time since (`CLOCK_MONOTONIC`, read without a system call). Wall time runs ahead of CPU
//! time only while the thread is switched out, so a reading is off by at most [`WINDOW_NS`], and only when that
//! happens inside a window. The values a thread gets never go back.

use std::arch::naked_asm;
use std::cell::Cell;

use crate::base::feature::Ctx;
use crate::base::{Result, bail, ensure};

type ClockFn = unsafe extern "C" fn() -> libc::clock_t;
type GettimeFn = unsafe extern "C" fn(libc::clockid_t, *mut libc::timespec) -> libc::c_int;

unsafe extern "C" {
    /// The C library's `clock()` (the libc crate doesn't declare it).
    #[link_name = "clock"]
    fn libc_clock() -> libc::clock_t;
}

/// How long after a kernel reading the clock counts on from it.
const WINDOW_NS: u64 = 5_000;

/// A thread's clock: its last kernel reading and the wall time then, and the last value returned, in ns.
struct Clock {
    kernel: Cell<Option<(u64, u64)>>,
    last: Cell<u64>,
}

thread_local! {
    static CLOCK: Clock = const { Clock { kernel: Cell::new(None), last: Cell::new(0) } };
}

/// BYOND's `timeval` on 32-bit Linux.
#[repr(C)]
struct Timeval {
    sec: i32,
    usec: i32,
}

/// `clock` now in ns, or `None` if the kernel refuses.
fn read(clock: libc::clockid_t) -> Option<u64> {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `ts` is a valid out pointer.
    (unsafe { libc::clock_gettime(clock, &mut ts) } == 0).then(|| ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64)
}

/// The calling thread's CPU time in ns.
fn thread_ns() -> u64 {
    CLOCK.with(|c| {
        let last = c.last.get();
        let Some(wall) = read(libc::CLOCK_MONOTONIC) else { return last };
        let now = match c.kernel.get() {
            Some((cpu, at)) if wall - at < WINDOW_NS => cpu + (wall - at),
            _ => {
                let Some(cpu) = read(libc::CLOCK_THREAD_CPUTIME_ID) else { return last };
                c.kernel.set(Some((cpu, wall)));
                cpu
            }
        };
        let now = now.max(last);
        c.last.set(now);
        now
    })
}

/// Stores [`thread_ns`] in `out` as seconds and microseconds.
extern "C" fn fill(out: *mut Timeval) {
    let ns = thread_ns();
    // SAFETY: `TimeLib::CpuClock`'s caller passes room for its result.
    unsafe { out.write(Timeval { sec: (ns / 1_000_000_000) as i32, usec: (ns % 1_000_000_000 / 1000) as i32 }) }
}

/// Runs instead of `TimeLib::CpuClock(timeval *out)`, which returns `out` and pops it (`ret 4`).
/// # Safety
/// Only jumped to from the entry of `TimeLib::CpuClock`; its caller's esp is 16-byte aligned at the call.
#[unsafe(naked)]
unsafe extern "C" fn cpu_clock() {
    naked_asm!(
        "sub esp, 12",
        "mov eax, dword ptr [esp + 16]",
        "mov dword ptr [esp], eax",
        "call {fill}",
        "add esp, 12",
        "mov eax, dword ptr [esp + 4]",
        "ret 4",
        fill = sym fill,
    )
}

/// `TimeLib::CpuClock` as BYOND shipped it (build 516.1689 and before reads `clock()`, the process's CPU time;
/// 516.1690 reads the thread's but stores only the nanoseconds, so its time restarts every second; 516.1691 stores the
/// seconds too), and the offset of its one call.
const FORMS: [(&str, usize); 3] = [
    // push ebx ; sub esp,8 ; mov ebx,[esp+10h] ; mov dword [ebx],0 ; call clock ; mov [ebx+4],eax ; add esp,8 ;
    // mov eax,ebx ; pop ebx ; ret 4
    ("53 83 EC 08 8B 5C 24 10 C7 03 00 00 00 00 E8 ?? ?? ?? ?? 89 43 04 83 C4 08 89 D8 5B C2 04 00", 14),
    // push ebx ; sub esp,20h ; mov ebx,[esp+28h] ; lea eax,[esp+10h] ; mov dword [ebx],0 ; push eax ; push 3 ;
    // call clock_gettime ; usec = nsec / 1000 ; mov [ebx+4],usec ; add esp,28h ; pop ebx ; ret 4
    (
        "53 83 EC 20 8B 5C 24 28 8D 44 24 10 C7 03 00 00 00 00 50 6A 03 E8 ?? ?? ?? ?? 8B 4C 24 1C BA D3 4D 62 10 \
         89 C8 C1 F9 1F F7 EA 89 D8 C1 FA 06 29 CA 89 53 04 83 C4 28 5B C2 04 00",
        21,
    ),
    // The same, storing the seconds and usec with one movq.
    (
        "53 83 EC 20 8D 44 24 10 8B 5C 24 28 50 6A 03 E8 ?? ?? ?? ?? 8B 4C 24 1C BA D3 4D 62 10 66 0F 6E 44 24 18 \
         89 C8 C1 F9 1F F7 EA 89 D8 C1 FA 06 29 CA 66 0F 6E CA 66 0F 62 C1 66 0F D6 03 83 C4 28 5B C2 04 00",
        15,
    ),
];
/// The entry bytes the jump to [`cpu_clock`] replaces: `push ebx ; sub esp,imm8 ;` and one more instruction.
const ENTRY: usize = 8;

pub(super) fn install(cx: &Ctx) -> Result<String> {
    let core = cx.core();
    let at = core.export(c"_ZN7TimeLib8CpuClockEv")?;
    let mut found = None;
    for (form, &(ida, call)) in FORMS.iter().enumerate() {
        if core.is_at(at, ida)? {
            found = Some((form, call));
            break;
        }
    }
    let Some((form, call)) = found else { bail!("TimeLib::CpuClock: not as expected") };
    let sites = match form {
        0 => core.import_calls("clock", libc_clock as ClockFn)?,
        _ => core.import_calls("clock_gettime", libc::clock_gettime as GettimeFn)?,
    };
    ensure!(sites.contains(&(at + call)), "TimeLib::CpuClock: its call is not the C library's clock");
    core.untouched(&[(at, ENTRY)])?;
    core.jump(at, ENTRY, cpu_clock as unsafe extern "C" fn())?;
    Ok(core.report(&[at]))
}

#[cfg(test)]
mod tests {
    use super::{read, thread_ns};

    /// Over ~20 ms of work read in tight bursts, the clock advances as the kernel's thread CPU clock does.
    #[test]
    fn follows_the_thread_cpu_clock() {
        let kernel = || read(libc::CLOCK_THREAD_CPUTIME_ID).unwrap();
        let (c0, k0) = (thread_ns(), kernel());
        let mut x = 0u64;
        while kernel() - k0 < 20_000_000 {
            for i in 0..1000 {
                x = x.wrapping_add(std::hint::black_box(i));
            }
            std::hint::black_box(thread_ns());
        }
        std::hint::black_box(x);
        let (c1, k1) = (thread_ns(), kernel());
        let (clock_us, kernel_us) = ((c1 - c0) as i64 / 1000, ((k1 - k0) / 1000) as i64);
        assert!((clock_us - kernel_us).abs() < 1000, "clock {clock_us} us, kernel {kernel_us} us");
    }
}
