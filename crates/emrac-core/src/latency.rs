//! How long emrac itself took (u28): from the command to its output, not the
//! installations, builds and downloads it waits for, nor your answers to its
//! questions. One line at the end of a command: the time, the CPU emrac used
//! and its peak memory.
//!
//! What is emrac's own time is read from the process rather than from the call
//! sites: a sampler looks, every few milliseconds, at the state of each thread
//! in `/proc/self/task`. A thread that is running (`R`) or waiting for the disk
//! (`D`) is emrac working; when every thread sleeps (`S`) emrac is waiting for a
//! program it started, the network or you. So pacman, makepkg, git, a download
//! and a prompt are left out wherever they are called from, and nothing that is
//! added later has to remember to say so. The figure is an estimate with a
//! resolution of a few milliseconds; it is never less than the CPU time emrac
//! used, and never more than the wall time.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(4);

static BEGAN: OnceLock<Instant> = OnceLock::new();
static BUSY_NS: AtomicU64 = AtomicU64::new(0);
static STOP: AtomicBool = AtomicBool::new(false);
static SAMPLER: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);

/// What a run cost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// From the start of the command to now.
    pub wall: Duration,
    /// emrac's own part of it: not what it waited for.
    pub own: Duration,
    /// User and system CPU time of emrac itself (not the programs it started).
    pub cpu: Duration,
    /// Peak resident memory of emrac itself, in KiB.
    pub peak_kib: u64,
}

/// Notes when the command began. Cheap; call it first thing in `main`.
pub fn begin() {
    let _ = BEGAN.set(Instant::now());
}

/// How long since the command began.
pub fn so_far() -> Duration {
    BEGAN.get().map_or(Duration::ZERO, Instant::elapsed)
}

/// Starts looking at what emrac is doing. Not started, nothing is sampled and the
/// sample then holds the CPU time as the own time.
pub fn start_sampler() {
    let began = *BEGAN.get_or_init(Instant::now);
    // what happened before the sampler started (reading the command line and the
    // configuration) was emrac working
    BUSY_NS.store(began.elapsed().as_nanos() as u64, Ordering::SeqCst);
    STOP.store(false, Ordering::SeqCst);
    let handle = std::thread::Builder::new()
        .name("emrac-latency".into())
        .spawn(move || {
            let me = gettid();
            let mut last = Instant::now();
            while !STOP.load(Ordering::SeqCst) {
                std::thread::sleep(TICK);
                let now = Instant::now();
                let dt = now.duration_since(last);
                last = now;
                if any_thread_working(me) {
                    BUSY_NS.fetch_add(dt.as_nanos() as u64, Ordering::SeqCst);
                }
            }
        });
    if let (Ok(h), Ok(mut slot)) = (handle, SAMPLER.lock()) {
        *slot = Some(h);
    }
}

/// Stops the sampler and reads the totals.
pub fn finish() -> Sample {
    STOP.store(true, Ordering::SeqCst);
    let sampler_ran = SAMPLER
        .lock()
        .ok()
        .and_then(|mut s| s.take())
        .map(|h| {
            let _ = h.join();
        })
        .is_some();
    let wall = BEGAN.get().map_or(Duration::ZERO, Instant::elapsed);
    let (cpu, peak_kib) = rusage();
    let busy = Duration::from_nanos(BUSY_NS.load(Ordering::SeqCst));
    Sample {
        wall,
        own: own_time(wall, busy, cpu, sampler_ran),
        cpu,
        peak_kib,
    }
}

/// The own time from what was seen: the busy time sampled, never less than the
/// CPU time used and never more than the wall time. Without a sampler, the CPU time.
pub fn own_time(wall: Duration, busy: Duration, cpu: Duration, sampled: bool) -> Duration {
    let seen = if sampled { busy.max(cpu) } else { cpu };
    seen.min(wall)
}

fn gettid() -> i64 {
    unsafe { libc::syscall(libc::SYS_gettid) }
}

fn rusage() -> (Duration, u64) {
    let mut u: libc::rusage = unsafe { std::mem::zeroed() };
    if unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) } != 0 {
        return (Duration::ZERO, 0);
    }
    let tv =
        |t: libc::timeval| Duration::new(t.tv_sec.max(0) as u64, (t.tv_usec.max(0) as u32) * 1000);
    (tv(u.ru_utime) + tv(u.ru_stime), u.ru_maxrss.max(0) as u64)
}

/// Is any thread besides the sampler running or waiting for the disk?
fn any_thread_working(me: i64) -> bool {
    let Ok(dir) = std::fs::read_dir("/proc/self/task") else {
        return true;
    };
    for entry in dir.flatten() {
        let name = entry.file_name();
        let Some(tid) = name.to_str().and_then(|n| n.parse::<i64>().ok()) else {
            continue;
        };
        if tid == me {
            continue;
        }
        let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        if matches!(thread_state(&stat), Some('R' | 'D')) {
            return true;
        }
    }
    false
}

/// The state letter of a `/proc/<pid>/task/<tid>/stat` line: the field after the
/// last `)` (the name in the parentheses may contain anything).
pub fn thread_state(stat: &str) -> Option<char> {
    let after = &stat[stat.rfind(')')? + 1..];
    after.trim_start().chars().next()
}

/// `0.31 s`, `4.2 s`, `38 s`, `3 min 12 s`, `1 h 4 min`.
pub fn secs(d: Duration) -> String {
    let s = d.as_secs_f64();
    if s < 1.0 {
        format!("{s:.2} s")
    } else if s < 10.0 {
        format!("{s:.1} s")
    } else if s < 60.0 {
        format!("{} s", s.round() as u64)
    } else if s < 3600.0 {
        let t = s.round() as u64;
        format!("{} min {} s", t / 60, t % 60)
    } else {
        let t = (s / 60.0).round() as u64;
        format!("{} h {} min", t / 60, t % 60)
    }
}

/// `14 MiB`, `812 KiB`, `1.2 GiB`.
pub fn memory(kib: u64) -> String {
    if kib < 1024 {
        format!("{kib} KiB")
    } else if kib < 1024 * 1024 {
        format!("{} MiB", (kib as f64 / 1024.0).round() as u64)
    } else {
        format!("{:.1} GiB", kib as f64 / (1024.0 * 1024.0))
    }
}

/// The text after the mark: `status in 0.31 s · cpu 0.24 s · 14 MiB`, and when
/// emrac waited a second or more for others, `· waited 3 min 12 s`.
pub fn summary(name: &str, ok: bool, s: &Sample, sep: &str) -> String {
    let mut text = format!(
        "{name}{} in {} {sep} cpu {} {sep} {}",
        if ok { "" } else { " failed" },
        secs(s.own),
        secs(s.cpu),
        memory(s.peak_kib)
    );
    let waited = s.wall.saturating_sub(s.own);
    if waited >= Duration::from_secs(1) {
        text.push_str(&format!(" {sep} waited {}", secs(waited)));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn the_state_is_read_after_the_last_parenthesis() {
        assert_eq!(thread_state("123 (emrac) S 1 2 3"), Some('S'));
        assert_eq!(thread_state("123 (a (b) c) R 1 2 3"), Some('R'));
        assert_eq!(thread_state("123 (x)"), None);
        assert_eq!(thread_state("garbage"), None);
    }

    #[test]
    fn the_own_time_is_between_the_cpu_time_and_the_wall_time() {
        // sampled less than the CPU time: the CPU time is the floor
        assert_eq!(own_time(ms(1000), ms(100), ms(300), true), ms(300));
        // sampled more than the wall time (a late sampler): the wall time is the ceiling
        assert_eq!(own_time(ms(200), ms(500), ms(100), true), ms(200));
        // a program emrac waited for is left out
        assert_eq!(own_time(ms(60_000), ms(250), ms(200), true), ms(250));
        // no sampler: what the CPU says
        assert_eq!(own_time(ms(1000), ms(900), ms(300), false), ms(300));
    }

    #[test]
    fn durations_are_worded_for_a_glance() {
        assert_eq!(secs(ms(310)), "0.31 s");
        assert_eq!(secs(ms(4200)), "4.2 s");
        assert_eq!(secs(ms(38_400)), "38 s");
        assert_eq!(secs(Duration::from_secs(192)), "3 min 12 s");
        assert_eq!(secs(Duration::from_secs(3840)), "1 h 4 min");
    }

    #[test]
    fn memory_is_worded_in_binary_units() {
        assert_eq!(memory(812), "812 KiB");
        assert_eq!(memory(14 * 1024 + 300), "14 MiB");
        assert_eq!(memory(1_258_291), "1.2 GiB");
    }

    #[test]
    fn the_line_names_the_command_the_time_the_cpu_and_the_memory() {
        let s = Sample {
            wall: ms(310),
            own: ms(310),
            cpu: ms(240),
            peak_kib: 14 * 1024,
        };
        assert_eq!(
            summary("status", true, &s, "\u{b7}"),
            "status in 0.31 s \u{b7} cpu 0.24 s \u{b7} 14 MiB"
        );
        assert_eq!(
            summary("upgrade", false, &s, "|"),
            "upgrade failed in 0.31 s | cpu 0.24 s | 14 MiB"
        );
    }

    #[test]
    fn what_emrac_waited_for_is_named_when_it_is_a_second_or_more() {
        let s = Sample {
            wall: Duration::from_secs(195),
            own: ms(400),
            cpu: ms(300),
            peak_kib: 20 * 1024,
        };
        assert!(summary("upgrade", true, &s, "|").ends_with("| waited 3 min 15 s"));
        let quick = Sample { wall: ms(900), ..s };
        assert!(!summary("upgrade", true, &quick, "|").contains("waited"));
    }

    #[test]
    fn the_sampler_counts_work_and_leaves_out_sleeping() {
        begin();
        start_sampler();
        // sleeping is waiting, not emrac's own time
        std::thread::sleep(ms(300));
        let slept = BUSY_NS.load(Ordering::SeqCst);
        // a busy loop is work
        let t = Instant::now();
        let mut x = 0u64;
        while t.elapsed() < ms(300) {
            x = x.wrapping_add(1);
        }
        std::hint::black_box(x);
        let s = finish();
        let busy_after = BUSY_NS.load(Ordering::SeqCst);
        assert!(s.wall >= ms(600));
        // the sleep added little (the time before the sampler started is counted), the loop added most of its 300 ms
        assert!(
            busy_after.saturating_sub(slept) >= 200_000_000,
            "{busy_after} {slept}"
        );
        assert!(s.own <= s.wall);
        assert!(s.peak_kib > 0);
    }
}
