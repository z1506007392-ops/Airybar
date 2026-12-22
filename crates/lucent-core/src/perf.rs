//! Opt-in timing log for performance work: set LUCENT_PERF=1 and the app appends to
//! %APPDATA%\\lucent-obsidian\\perf.log (adapter choices, genie snapshot / frame pacing, dock frames).
//! Nothing is ever written unless the variable is set, and nothing is sent anywhere.

use std::io::Write;
use std::sync::OnceLock;

/// LUCENT_PERF is set: measurements are being written.
pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LUCENT_PERF").is_some())
}

fn file() -> Option<&'static std::fs::File> {
    static F: OnceLock<Option<std::fs::File>> = OnceLock::new();
    F.get_or_init(|| {
        let dir = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("lucent-obsidian");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::OpenOptions::new().create(true).append(true).open(dir.join("perf.log")).ok()
    })
    .as_ref()
}

/// One line, timestamped to the millisecond of process uptime.
pub fn log(msg: &str) {
    if !enabled() {
        return;
    }
    if let Some(f) = file() {
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let _ = writeln!(&*f, "{at} {msg}");
    }
}

// ---- measuring branch only: counters and per-thread CPU time, written every 5 s to the file LUCENT_METER names.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

macro_rules! counters { ($($name:ident),*) => {
    $(#[allow(non_upper_case_globals)] pub static $name: AtomicU64 = AtomicU64::new(0);)*
    fn counters() -> Vec<(&'static str, u64)> { vec![$((stringify!($name), $name.load(Relaxed))),*] }
}; }
counters!(draws, scene_us, presents, present_us, lum_only_draws, captures_read, capture_us, data_events, apps_n, apps_us, tele_n, tele_pdh_us, tele_open_us, tele_wmi_us, tele_radio_us, tele_net_us, tele_other_us, mixer_n, mixer_us, watch_n, watch_us, cursor_n, tray_n, tray_us, first_show_ms);

pub fn add(c: &AtomicU64, since: std::time::Instant) {
    c.fetch_add(since.elapsed().as_micros() as u64, Relaxed);
}
pub fn one(c: &AtomicU64) {
    c.fetch_add(1, Relaxed);
}
pub fn flag(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

pub fn start_meter() {
    let Some(path) = std::env::var_os("LUCENT_METER") else { return };
    let started = std::time::Instant::now();
    STARTED.get_or_init(|| started);
    let _ = std::thread::Builder::new().name("lucent-meter".into()).spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(5));
        let line = serde_json::json!({ "at": started.elapsed().as_millis() as u64, "counters": counters().into_iter().collect::<std::collections::BTreeMap<_, _>>(), "threads": threads(), "memory": memory() });
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(f, "{line}");
        }
    });
}
static STARTED: OnceLock<std::time::Instant> = OnceLock::new();
pub fn shown() {
    if let Some(t) = STARTED.get() {
        let _ = first_show_ms.compare_exchange(0, t.elapsed().as_millis() as u64, Relaxed, Relaxed);
    }
}

fn threads() -> Vec<(u32, String, u64)> {
    use windows::Win32::Foundation::{CloseHandle, FILETIME};
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::Threading::*;
    let mut out = Vec::new();
    unsafe {
        let me = GetCurrentProcessId();
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) else { return out };
        let mut e = THREADENTRY32 { dwSize: std::mem::size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut ok = Thread32First(snap, &mut e).is_ok();
        while ok {
            if e.th32OwnerProcessID == me {
                if let Ok(h) = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, false, e.th32ThreadID) {
                    let [mut a, mut b, mut k, mut u] = [FILETIME::default(); 4];
                    let _ = GetThreadTimes(h, &mut a, &mut b, &mut k, &mut u);
                    let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) / 10;
                    let name = GetThreadDescription(h).ok().map(|p| p.to_string().unwrap_or_default()).unwrap_or_default();
                    out.push((e.th32ThreadID, name, t(k) + t(u)));
                    let _ = CloseHandle(h);
                }
            }
            ok = Thread32Next(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

fn memory() -> (u64, u64) {
    use windows::Win32::System::ProcessStatus::*;
    use windows::Win32::System::Threading::GetCurrentProcess;
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    unsafe {
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, std::mem::size_of_val(&m) as u32);
    }
    (m.WorkingSetSize as u64, m.PrivateUsage as u64)
}
