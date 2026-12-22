//! Opt-in timing log for performance work: set LUCENT_PERF=1 and the app appends to
//! %APPDATA%\\lucent-obsidian\\perf.log (adapter choices, slow dock frames).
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

// ---- comparison build only: which way the glass is made, and what was done.
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
pub const NEW_15: u32 = 0;
pub const OLD_15: u32 = 1;
pub const NEW_30: u32 = 2;
pub static MODE: AtomicU32 = AtomicU32::new(NEW_15);
/// Pictures taken, of these on the graphics card, bars drawn.
pub static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
pub fn count(i: usize) {
    COUNTS[i].fetch_add(1, Relaxed);
}
pub fn flag(name: &str) -> bool {
    std::env::var_os(name).is_some()
}
