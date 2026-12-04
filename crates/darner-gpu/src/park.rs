//! `DARNER_QUIET_PARK=1` (off by default): quiet title memory is watched by its protection
//! instead of the write-watch asking.
//!
//! The submitting thread asks Windows about some 70,000 blocks of 64 KiB a frame in the city
//! (each of some 7,700 blocks about nine times), and about two thirds of what it walks the title
//! has not written for 120 frames or more; about one such block a frame is written again
//! (`DARNER_ASK_HEAT`, run city_heat1). Walking costs some 0.085 us a block in the kernel.
//!
//! A block quiet that long is parked: made read-only, and asked once more right after, so a write
//! that came between the asking and the protection is found then (and the block is not parked).
//! The askings leave parked blocks out (nothing can have been written there: a write would have
//! faulted). The first write to one faults into [`on_write`], which makes it writable again and
//! takes it out of the parked set before the write is made; the write is then seen by the write
//! watch as any other, at the next asking.
//!
//! What writes title memory without faulting into a handler is told first and unparks:
//! the kernel's reads into it ([`crate::watch::kernel_writing`], [`crate::watch::writing`]),
//! the title's own protection changes and frees ([`crate::inplace::title_memory_freeing`]), the
//! runtime's mapping changes (`title_memory_*`) and the card taking a block
//! ([`crate::gpu_owned`]). A block a kernel write is under is never parked.

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

const BLOCK: usize = 64 << 10;
const KERNEL_PAGE: usize = 4096;
/// Frames a block must have gone unwritten (and been asked about) to be parked.
const QUIET: u64 = 120;
/// Fewer quiet blocks side by side than this are not parked: leaving them out of an asking would
/// cost another kernel call (about 1 us) for less walking than that saves.
const RUN: usize = 16;

pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("DARNER_QUIET_PARK").is_some_and(|v| v == "1");
        if on {
            tracing::info!("quiet title memory watched by its protection instead of the write-watch asking (DARNER_QUIET_PARK=1)");
        }
        on
    })
}

#[derive(Default)]
struct State {
    parked: BTreeSet<usize>,
    /// Per block asked about: the frame it was last written (or first seen).
    active: HashMap<usize, u64>,
    /// Kernel writes in flight: (first block, last block), never parked.
    inflight: Vec<(usize, usize)>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// How many blocks are parked: none, and nothing needs the lock.
static PARKED: AtomicUsize = AtomicUsize::new(0);
/// Counters for the line: parked, woken by a fault, unparked by a notice, found at the re-asking,
/// blocks left out of askings.
static STATS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(State::default))
}

fn protect(first: usize, last: usize, to: u32) -> bool {
    let mut old = 0u32;
    // SAFETY: committed title memory, whole blocks.
    unsafe { crate::memcalls::sys::VirtualProtect((first * BLOCK) as *const _, (last - first) * BLOCK, to, &mut old) != 0 }
}

/// The parts of `[first, last)` (blocks) that are not parked, in order.
pub(crate) fn split(first: usize, last: usize) -> Vec<(usize, usize)> {
    if PARKED.load(Ordering::Acquire) == 0 {
        return vec![(first, last)];
    }
    with(|s| {
        // Parked stretches shorter than `RUN` are walked with the rest (nothing is found there):
        // leaving them out would cost another kernel call for less than it saves.
        let mut out = Vec::new();
        let mut at = first;
        let mut skipped = 0u64;
        let mut run: Option<(usize, usize)> = None;
        let close = |run: (usize, usize), at: &mut usize, out: &mut Vec<(usize, usize)>, skipped: &mut u64| {
            if run.1 - run.0 >= RUN || (run.0 == first || run.1 == last) {
                if run.0 > *at {
                    out.push((*at, run.0));
                }
                *at = run.1;
                *skipped += (run.1 - run.0) as u64;
            }
        };
        for &b in s.parked.range(first..last) {
            run = match run {
                Some((a, z)) if z == b => Some((a, b + 1)),
                Some(r) => {
                    close(r, &mut at, &mut out, &mut skipped);
                    Some((b, b + 1))
                }
                None => Some((b, b + 1)),
            };
        }
        if let Some(r) = run {
            close(r, &mut at, &mut out, &mut skipped);
        }
        if at < last {
            out.push((at, last));
        }
        STATS[4].fetch_add(skipped, Ordering::Relaxed);
        out
    })
}

/// After `[first, last)` was asked (with the reset) and `pages` found written in it (64 KiB
/// pages with their written 4 KiB parts, in order): the written blocks are noted, and now and
/// then the range's quiet runs are parked. What the re-asking of a newly parked run finds is
/// added to `pages` (kept in order, each page once).
pub(crate) fn after_ask(first: usize, last: usize, pages: &mut Vec<(usize, u16)>) {
    let now = crate::frame::current();
    let look = (now as usize).wrapping_add(first) % 32 == 0;
    let mut extra: Vec<(usize, u16)> = Vec::new();
    let mut refused: Vec<(usize, usize)> = Vec::new();
    with(|s| {
        for &(b, _) in pages.iter() {
            s.active.insert(b, now);
        }
        if !look || last - first < RUN {
            return;
        }
        // The quiet runs, by block.
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut start = None;
        for b in first..=last {
            let quiet = b < last
                && !s.parked.contains(&b)
                && now.saturating_sub(*s.active.entry(b).or_insert(now)) >= QUIET
                && !s.inflight.iter().any(|&(a, z)| b >= a && b < z)
                && !crate::gpu_owned::any_in(b, b + 1);
            match (quiet, start) {
                (true, None) => start = Some(b),
                (false, Some(a)) => {
                    if b - a >= RUN {
                        runs.push((a, b));
                    }
                    start = None;
                }
                _ => {}
            }
        }
        for (a, z) in runs {
            if !uniform_read_write(a, z) {
                continue;
            }
            // The bits first: a write that faults once the protection is on finds them.
            for b in a..z {
                s.parked.insert(b);
            }
            PARKED.fetch_add(z - a, Ordering::AcqRel);
            if !protect(a, z, crate::memcalls::sys::PAGE_READONLY) {
                for b in a..z {
                    s.parked.remove(&b);
                }
                PARKED.fetch_sub(z - a, Ordering::AcqRel);
                continue;
            }
            STATS[0].fetch_add((z - a) as u64, Ordering::Relaxed);
            // Asked again, now that nothing can be written there: what came between the asking
            // and the protection.
            let found = ask_reset(a, z);
            match found {
                Some(found) if found.is_empty() => {}
                found => {
                    // Written meanwhile (or the asking failed): writable again, and out.
                    protect(a, z, crate::memcalls::sys::PAGE_READWRITE);
                    for b in a..z {
                        s.parked.remove(&b);
                        s.active.insert(b, now);
                    }
                    PARKED.fetch_sub(z - a, Ordering::AcqRel);
                    match found {
                        Some(found) => {
                            STATS[3].fetch_add(found.len() as u64, Ordering::Relaxed);
                            extra.extend(found);
                        }
                        None => refused.push((a, z)),
                    }
                }
            }
        }
    });
    // (Not under the lock: these take the guards' own.)
    for (a, z) in refused {
        crate::watch::title_memory_written(a * BLOCK, (z - a) * BLOCK, true);
    }
    if !extra.is_empty() {
        pages.extend(extra);
        pages.sort_unstable_by_key(|p| p.0);
        let mut out: Vec<(usize, u16)> = Vec::with_capacity(pages.len());
        for &(b, parts) in pages.iter() {
            match out.last_mut() {
                Some((l, p)) if *l == b => *p |= parts,
                _ => out.push((b, parts)),
            }
        }
        *pages = out;
    }
    install();
    line();
}

/// Whether `[a, z)` (blocks) is one stretch of committed read-write private memory.
fn uniform_read_write(a: usize, z: usize) -> bool {
    use crate::memcalls::sys::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_READWRITE, VirtualQuery};
    let mut at = a * BLOCK;
    while at < z * BLOCK {
        // SAFETY: plain data filled in by the query.
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: a valid out pointer of the right size.
        if unsafe { VirtualQuery(at as *const _, &mut info, size_of_val(&info)) } == 0
            || info.State != MEM_COMMIT
            || info.Protect != PAGE_READWRITE
            || info.Type != 0x20000
        {
            return false;
        }
        at = info.BaseAddress as usize + info.RegionSize;
    }
    true
}

/// `GetWriteWatch` with the reset over `[a, z)` (blocks): the pages found, `None` if refused.
fn ask_reset(a: usize, z: usize) -> Option<Vec<(usize, u16)>> {
    let room = (z - a) * BLOCK / KERNEL_PAGE;
    let mut found = vec![0usize; room];
    let mut count = room;
    let mut granularity = 0u32;
    // SAFETY: the answer buffer holds `count` entries.
    let rc = unsafe {
        crate::memcalls::sys::GetWriteWatch(
            1,
            (a * BLOCK) as *const _,
            (z - a) * BLOCK,
            found.as_mut_ptr().cast(),
            &mut count,
            &mut granularity,
        )
    };
    if rc != 0 {
        return None;
    }
    let mut pages: Vec<(usize, u16)> = Vec::new();
    for &at in &found[..count] {
        let (page, part) = (at / BLOCK, 1u16 << (at % BLOCK / KERNEL_PAGE));
        match pages.last_mut() {
            Some((l, p)) if *l == page => *p |= part,
            _ => pages.push((page, part)),
        }
    }
    Some(pages)
}

/// Something is about to write, map or free `[at, at + len)` where no fault tells us: its parked
/// blocks are made writable again (`writable`: false when the memory is going away) and noted as
/// written now, so they are asked about again.
pub(crate) fn unpark(at: usize, len: usize, writable: bool) {
    if PARKED.load(Ordering::Acquire) == 0 || len == 0 {
        return;
    }
    let (first, last) = (at / BLOCK, at.saturating_add(len).div_ceil(BLOCK));
    let now = crate::frame::current();
    with(|s| {
        let blocks: Vec<usize> = s.parked.range(first..last).copied().collect();
        if blocks.is_empty() {
            return;
        }
        for &b in &blocks {
            s.parked.remove(&b);
            s.active.insert(b, now);
            if writable {
                protect(b, b + 1, crate::memcalls::sys::PAGE_READWRITE);
            }
        }
        PARKED.fetch_sub(blocks.len(), Ordering::AcqRel);
        STATS[2].fetch_add(blocks.len() as u64, Ordering::Relaxed);
    });
}

/// A kernel write into `[at, at + len)` begins (`true`) or ends: never parked meanwhile.
pub(crate) fn kernel_write(at: usize, len: usize, begins: bool) {
    if !on() || len == 0 {
        return;
    }
    let range = (at / BLOCK, at.saturating_add(len).div_ceil(BLOCK));
    if begins {
        unpark(at, len, true);
        with(|s| s.inflight.push(range));
    } else {
        with(|s| {
            if let Some(i) = s.inflight.iter().position(|&r| r == range) {
                s.inflight.swap_remove(i);
            }
        });
    }
}

/// For the counter line.
pub(crate) fn line() {
    if !on() {
        return;
    }
    static LAST: AtomicU64 = AtomicU64::new(0);
    let frame = crate::frame::current();
    let last = LAST.load(Ordering::Relaxed);
    if frame < last + 600 || LAST.compare_exchange(last, frame, Ordering::Relaxed, Ordering::Relaxed).is_err() {
        return;
    }
    let n = (frame - last).max(1) as f64;
    let take = |i: usize| STATS[i].swap(0, Ordering::Relaxed) as f64;
    tracing::info!(
        "quiet memory parked (DARNER_QUIET_PARK): {} blocks parked now; per frame {:.1} parked, {:.2} woken by a write, {:.2} unparked by a notice, {:.2} pages found at the re-asking, {:.0} blocks left out of askings",
        PARKED.load(Ordering::Relaxed),
        take(0) / n,
        take(1) / n,
        take(2) / n,
        take(3) / n,
        take(4) / n
    );
}

fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // The guards' handler first, so this one is added in front of it.
        crate::watch::install();
        // SAFETY: the handler only touches the parked set and protections.
        unsafe { windows_sys::Win32::System::Diagnostics::Debug::AddVectoredExceptionHandler(1, Some(on_write)) };
    });
}

/// A write to a parked block: writable again, out of the set, and the write is made.
unsafe extern "system" fn on_write(info: *mut windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
    use windows_sys::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, NTSTATUS};
    use windows_sys::Win32::System::Diagnostics::Debug::{EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_CONTINUE_SEARCH};
    if PARKED.load(Ordering::Acquire) == 0 {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    // SAFETY: the system passes the exception being dispatched.
    let r = unsafe { &*(*info).ExceptionRecord };
    if r.ExceptionCode != EXCEPTION_ACCESS_VIOLATION as NTSTATUS || r.NumberParameters < 2 || r.ExceptionInformation[0] != 1 {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    let block = r.ExceptionInformation[1] / BLOCK;
    let now = crate::frame::current();
    let woke = with(|s| {
        if !s.parked.remove(&block) {
            return false;
        }
        protect(block, block + 1, crate::memcalls::sys::PAGE_READWRITE);
        s.active.insert(block, now);
        PARKED.fetch_sub(1, Ordering::AcqRel);
        true
    });
    if woke {
        STATS[1].fetch_add(1, Ordering::Relaxed);
        EXCEPTION_CONTINUE_EXECUTION
    } else {
        EXCEPTION_CONTINUE_SEARCH
    }
}
