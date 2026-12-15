//! This thread's hardware counters, read at will (`perf_event_open`): CPU cycles, instructions
//! retired and two cache events, user space only. On aarch64 the events are opened on the PMU
//! of the CPU the thread runs on (a phone has one PMU per core type, and a counter of another
//! type's PMU stands still), with ARM's common event numbers: run pinned to one core type
//! (`taskset`). Elsewhere the kernel's generic hardware events.

use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Counters: cycles, instructions, first-level data cache refills (elsewhere: cache misses),
/// second-level data cache refills (elsewhere: branch misses).
pub const EVENTS: usize = 4;
pub const NAMES: [&str; EVENTS] = ["cycles", "instructions", if cfg!(target_arch = "aarch64") { "l1d_refill" } else { "cache_miss" }, if cfg!(target_arch = "aarch64") { "l2d_refill" } else { "branch_miss" }];

/// One descriptor an event: a group of the four does not count on a phone whose kernel holds
/// counters of its own (the reads then give what the group counted in its turns).
static FD: [AtomicI32; EVENTS] = [AtomicI32::new(-1), AtomicI32::new(-1), AtomicI32::new(-1), AtomicI32::new(-1)];

unsafe extern "C" {
    fn syscall(num: i64, ...) -> i64;
    fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
    fn close(fd: i32) -> i32;
    fn sched_getcpu() -> i32;
}

#[cfg(target_arch = "aarch64")]
const SYS_PERF_EVENT_OPEN: i64 = 241;
#[cfg(target_arch = "x86_64")]
const SYS_PERF_EVENT_OPEN: i64 = 298;

/// `perf_event_attr`, its first 64 bytes (PERF_ATTR_SIZE_VER0).
#[repr(C)]
#[derive(Default)]
struct Attr {
    kind: u32,
    size: u32,
    config: u64,
    sample_period: u64,
    sample_type: u64,
    read_format: u64,
    flags: u64,
    wakeup_events: u32,
    bp_type: u32,
    config1: u64,
}

/// The two events beside cycles and instructions, as `--events A,B` names them (the PMU's own
/// event numbers, hexadecimal with 0x): on ARM 0x03 and 0x17 by default (first- and
/// second-level data cache refills); 0x25 a first-level data TLB refill, 0x34 a data TLB walk.
static EXTRA: [std::sync::atomic::AtomicU64; 2] = [std::sync::atomic::AtomicU64::new(u64::MAX), std::sync::atomic::AtomicU64::new(u64::MAX)];

pub fn set_extra(spec: &str) {
    for (slot, v) in EXTRA.iter().zip(spec.split(',')) {
        let v = v.trim();
        let n = v.strip_prefix("0x").map_or_else(|| v.parse().ok(), |h| u64::from_str_radix(h, 16).ok()).expect("an event number");
        slot.store(n, Relaxed);
    }
}

/// What the two are called in a trace's header.
pub fn names() -> [String; EVENTS] {
    let mut n = NAMES.map(str::to_string);
    for (i, slot) in EXTRA.iter().enumerate() {
        let v = slot.load(Relaxed);
        if v != u64::MAX {
            n[2 + i] = format!("ev{v:x}");
        }
    }
    n
}

/// The PMU type and event numbers for the CPU this thread is on.
fn events() -> (u32, [u64; EVENTS], String) {
    let (kind, mut configs, name) = events_default();
    for (i, slot) in EXTRA.iter().enumerate() {
        let v = slot.load(Relaxed);
        if v != u64::MAX {
            configs[2 + i] = v;
        }
    }
    (kind, configs, name)
}

fn events_default() -> (u32, [u64; EVENTS], String) {
    #[cfg(target_arch = "aarch64")]
    {
        let cpu = unsafe { sched_getcpu() }.max(0) as usize;
        if let Ok(dir) = std::fs::read_dir("/sys/bus/event_source/devices") {
            for d in dir.flatten() {
                let p = d.path();
                let (Ok(cpus), Ok(kind)) = (std::fs::read_to_string(p.join("cpus")), std::fs::read_to_string(p.join("type"))) else { continue };
                // "0-3", "4-5", "6,7"
                let has = cpus.trim().split(',').any(|r| {
                    let mut it = r.split('-').filter_map(|v| v.parse::<usize>().ok());
                    match (it.next(), it.next()) {
                        (Some(a), Some(b)) => (a..=b).contains(&cpu),
                        (Some(a), None) => a == cpu,
                        _ => false,
                    }
                });
                if let (true, Ok(kind)) = (has, kind.trim().parse::<u32>()) {
                    // CPU_CYCLES, INST_RETIRED, L1D_CACHE_REFILL, L2D_CACHE_REFILL
                    return (kind, [0x11, 0x08, 0x03, 0x17], format!("{} (cpu {cpu})", d.file_name().to_string_lossy()));
                }
            }
        }
    }
    // PERF_TYPE_HARDWARE: CPU_CYCLES, INSTRUCTIONS, CACHE_MISSES, BRANCH_MISSES
    (0, [0, 1, 3, 5], format!("generic hardware events (cpu {})", unsafe { sched_getcpu() }))
}

fn open_one(kind: u32, config: u64) -> i32 {
    // exclude_kernel, exclude_hv; a read gives the count, the time the event was enabled and
    // the time it counted (PERF_FORMAT_TOTAL_TIME_ENABLED | PERF_FORMAT_TOTAL_TIME_RUNNING)
    let attr = Attr { kind, size: 64, config, read_format: 3, flags: 0x60, ..Attr::default() };
    unsafe { syscall(SYS_PERF_EVENT_OPEN, &attr as *const Attr, 0i32, -1i32, -1i32, 0u64) as i32 }
}

/// The event's count, and for how long it was enabled without counting (the kernel takes a
/// counter away for a while when more events are open on the core than it has counters).
fn read_one(fd: i32) -> (u64, u64) {
    let mut v = [0u64; 3];
    if fd >= 0 {
        unsafe { read(fd, v.as_mut_ptr().cast(), 24) };
    }
    (v[0], v[1] - v[2])
}

/// Opens the counters for this thread; what they are on and which of them count, or why none.
pub fn open() -> Result<String, String> {
    let (kind, configs, name) = events();
    let mut counting = Vec::new();
    for i in 0..EVENTS {
        // The PMU's own type, then the raw type (the CPU's PMU, whichever it is), then for
        // cycles and instructions the generic events.
        let mut tries = vec![(kind, configs[i])];
        if kind != 0 {
            tries.push((4, configs[i]));
            if i < 2 {
                tries.push((0, i as u64));
            }
        }
        for (k, c) in tries {
            let fd = open_one(k, c);
            if fd < 0 {
                continue;
            }
            // It has to count: some work between two reads.
            let a = read_one(fd).0;
            let mut x = 1u64;
            for j in 0..20_000u64 {
                x = std::hint::black_box(x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(j));
            }
            if read_one(fd).0 > a || i >= 2 {
                FD[i].store(fd, Relaxed);
                counting.push(NAMES[i]);
                break;
            }
        }
    }
    if FD[0].load(Relaxed) < 0 || FD[1].load(Relaxed) < 0 {
        return Err(format!("{name}: cycles and instructions do not both count ({})", std::io::Error::last_os_error()));
    }
    // They have to count together: with more events open than the core has free counters the
    // kernel gives each its turns. Over 50 ms of work none may lose time; else the last event
    // is closed and the rest tried again.
    let mut dropped = Vec::new();
    loop {
        let before = lost();
        let t = std::time::Instant::now();
        let mut x = 1u64;
        while t.elapsed() < std::time::Duration::from_millis(50) {
            for j in 0..1000u64 {
                x = std::hint::black_box(x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(j));
            }
        }
        if lost() == before {
            break;
        }
        let Some(i) = (2..EVENTS).rev().find(|&i| FD[i].load(Relaxed) >= 0) else {
            return Err(format!("{name}: cycles and instructions lose time to other events on this core"));
        };
        unsafe { close(FD[i].swap(-1, Relaxed)) };
        dropped.push(names()[i].clone());
        counting.retain(|n| *n != NAMES[i]);
    }
    let all = names();
    let counting: Vec<String> = (0..EVENTS).filter(|&i| FD[i].load(Relaxed) >= 0).map(|i| all[i].clone()).collect();
    let note = if dropped.is_empty() { String::new() } else { format!(" (no free counter for {})", dropped.join(", ")) };
    Ok(format!("{name}: {}{note}", counting.join(", ")))
}

/// The four counters now (zeros before `open`): a read each.
pub fn now() -> [u64; EVENTS] {
    std::array::from_fn(|i| read_one(FD[i].load(Relaxed)).0)
}

/// Nanoseconds the counters have been enabled without counting, so far: a stretch over which
/// this grows was not counted whole.
pub fn lost() -> u64 {
    (0..EVENTS).map(|i| read_one(FD[i].load(Relaxed)).1).sum()
}
