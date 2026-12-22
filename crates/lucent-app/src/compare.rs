//! Comparison build only, never merged: opened by double-click it closes the running Lucent, starts a bar of its own (a
//! copy of the settings), moves stripes behind it and measures each way of making the glass, then opens the first one again.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

use lucent_core::perf::{self, NEW_15, NEW_30, OLD_15};
use windows::Win32::Foundation::{COLORREF, CloseHandle, FILETIME, HWND, LPARAM, LRESULT, RECT, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

pub const BAR: &str = "--compare-bar";
pub const FOLDER: &str = "airybar-glass-test";
const DIR: &str = "LUCENT_COMPARE_DIR";
const PARENT: &str = "LUCENT_COMPARE_PARENT";
/// On the build machine: no questions, shorter, and out by itself.
fn auto() -> bool {
    perf::flag("LUCENT_COMPARE_AUTO")
}

// ------------------------------------------------------------------ the bar being measured

/// In the bar: follows the way asked for in `mode`, writes what it did to `stats`, and leaves with the one who asked.
pub fn follow() {
    let Some(dir) = std::env::var_os(DIR).map(PathBuf::from) else { return };
    let parent = std::env::var(PARENT).ok().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    let _ = std::thread::Builder::new().name("lucent-compare".into()).spawn(move || {
        let parent = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, parent) };
        let mut tick = 0u32;
        loop {
            if let Some(m) = std::fs::read_to_string(dir.join("mode")).ok().and_then(|s| s.trim().parse().ok()) {
                perf::MODE.store(m, SeqCst);
            }
            tick += 1;
            if tick % 5 == 0 {
                let line = perf::COUNTS.iter().map(|c| c.load(SeqCst).to_string()).collect::<Vec<_>>().join(" ");
                let _ = std::fs::write(dir.join("stats.new"), line);
                let _ = std::fs::rename(dir.join("stats.new"), dir.join("stats"));
            }
            if parent.as_ref().is_ok_and(|&p| unsafe { WaitForSingleObject(p, 0) } == WAIT_OBJECT_0) {
                close(&sentinels(|pid, _| pid == std::process::id()));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
}

/// The copied settings, with what would get in the way of the measure turned off (nothing is written back).
pub fn settings(s: &mut lucent_core::storage::settings::Settings) {
    s.theme = "liquid-glass".into();
    s.auto_theme = "off".into();
    s.position = "bottom".into();
    s.has_completed_setup = true;
    s.launch_at_login = false;
    s.auto_hide_dock = false;
    s.hide_on_maximized = false;
    s.desktop_only = false;
    s.capture_visible = perf::flag("LUCENT_COMPARE_STILL");
    s.screenshot_dock = false;
    s.eco_mode = false;
    s.admin_keys = false;
    s.win_key_menu = false;
    s.alt_tab = false;
    s.clear_mode = false;
    s.legacy_mode = false;
    s.desktop_double_click_icons = false;
    (s.dock_all_monitors, s.glass_all_monitors, s.monitor, s.monitor_pinned) = (false, false, None, false);
}

// ------------------------------------------------------------------ the one that asks

struct Found {
    pid: u32,
    exe: String,
    hwnd: HWND,
}

/// The sentinel windows (closed: that Lucent gives the taskbar back and leaves) of the processes wanted.
fn sentinels(wanted: impl Fn(u32, &str) -> bool) -> Vec<Found> {
    let mut out = Vec::new();
    let mut prev: Option<HWND> = None;
    unsafe {
        while let Ok(hwnd) = FindWindowExW(None, prev, w!("LucentSentinelWindow"), None) {
            prev = Some(hwnd);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { continue };
            let (mut buf, mut len) = ([0u16; 1024], 1024u32);
            let exe = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).map(|_| String::from_utf16_lossy(&buf[..len as usize])).unwrap_or_default();
            let _ = CloseHandle(h);
            if wanted(pid, &exe) {
                out.push(Found { pid, exe, hwnd });
            }
        }
    }
    out
}

fn close(found: &[Found]) {
    for f in found {
        let _ = unsafe { PostMessageW(Some(f.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

fn gone(pid: u32, wait: Duration) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let r = WaitForSingleObject(h, wait.as_millis() as u32);
        let _ = CloseHandle(h);
        r == WAIT_OBJECT_0
    }
}

fn cpu_time(pid: u32) -> Option<Duration> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let [mut a, mut b, mut k, mut u] = [FILETIME::default(); 4];
        let r = GetProcessTimes(h, &mut a, &mut b, &mut k, &mut u);
        let _ = CloseHandle(h);
        r.ok()?;
        let t = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime)) * 100;
        Some(Duration::from_nanos(t(k) + t(u)))
    }
}

const NAMES: [&str; 3] = ["旧做法（现在用的），每秒 15 次", "新做法，每秒 15 次", "新做法，每秒 30 次"];
const MODES: [u32; 3] = [OLD_15, NEW_15, NEW_30];

#[derive(Default, Clone, Copy)]
struct Sum {
    secs: f64,
    cpu: f64,
    gpu: f64,
    gpu_all: f64,
    pictures: f64,
    on_gpu: f64,
    drawn: f64,
    memory: f64,
}

static NOW: AtomicU32 = AtomicU32::new(0);
static ASKED: AtomicU32 = AtomicU32::new(u32::MAX);
static DONE: AtomicU64 = AtomicU64::new(0);
static TEXT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static QUIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn say(text: impl Into<String>) {
    *TEXT.lock().unwrap() = text.into();
    DONE.fetch_add(1, SeqCst);
}

fn set_mode(dir: &Path, i: usize) {
    NOW.store(i as u32, SeqCst);
    let _ = std::fs::write(dir.join("mode"), MODES[i].to_string());
}

fn stats(dir: &Path) -> [f64; 3] {
    let s = std::fs::read_to_string(dir.join("stats")).unwrap_or_default();
    let mut v = s.split(' ').map(|n| n.parse().unwrap_or(0.0));
    std::array::from_fn(|_| v.next().unwrap_or(0.0))
}

fn pause(time: Duration) -> bool {
    let until = Instant::now() + time;
    while Instant::now() < until {
        if QUIT.load(SeqCst) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

pub fn run() {
    let title = w!("玻璃对比");
    if !auto() {
        let text = w!("这个小程序会比较玻璃效果的新旧两种做法，大约两分半钟。\n\n它会先关掉正在用的 Airybar（或旧版 Lucent），测完再自动打开。你的设置不会被改动。\n\n测的时候别动鼠标键盘，也先别开游戏和视频。笔记本最好插着电。\n\n现在开始吗？");
        if unsafe { MessageBoxW(None, text, title, MB_OKCANCEL | MB_ICONINFORMATION) } != IDOK {
            return;
        }
    }
    let _ = unsafe { windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let own = std::env::current_exe().unwrap_or_default();
    let name = |exe: &str| exe.rsplit('\\').next().unwrap_or_default().to_lowercase();
    let running = sentinels(|_, exe| ["airybar.exe", "lucent-obsidian.exe", "lucent.exe", "lucent-optimized.exe", "airybar-preview.exe"].contains(&name(exe).as_str()));
    close(&running);
    if running.iter().any(|f| !gone(f.pid, Duration::from_secs(12))) {
        unsafe { MessageBoxW(None, w!("没能关掉正在用的 Airybar（或旧版 Lucent）。请先手动退出它，再重新打开这个小程序。"), title, MB_OK | MB_ICONWARNING) };
        return;
    }
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default();
    let test = appdata.join(FOLDER);
    let _ = std::fs::remove_dir_all(&test);
    let _ = std::fs::create_dir_all(&test);
    if let Some(from) = ["airybar", "lucent-obsidian", "lucent-optimized", "lucent"].iter().map(|n| appdata.join(n)).find(|d| d.join("lucent.db").exists()) {
        for f in ["lucent.db", "lucent.db-wal", "lucent.db-shm"] {
            let _ = std::fs::copy(from.join(f), test.join(f));
        }
    }
    let dir = std::env::temp_dir().join(FOLDER);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    set_mode(&dir, 0);
    let bar = std::process::Command::new(&own).arg(BAR).env(DIR, &dir).env(PARENT, std::process::id().to_string()).spawn();
    let mut result = String::new();
    if let Ok(mut bar) = bar {
        let pid = bar.id();
        let (d, own2) = (dir.clone(), own.clone());
        let work = std::thread::spawn(move || {
            let r = measure(&d, pid, &own2);
            if auto() {
                QUIT.store(true, SeqCst);
            }
            r
        });
        window(&dir);
        QUIT.store(true, SeqCst);
        result = work.join().unwrap_or_default();
        close(&sentinels(|p, _| p == pid));
        if !gone(pid, Duration::from_secs(12)) {
            // Its guardian gives the taskbar back.
            let _ = bar.kill();
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&test);
    for exe in running.iter().map(|f| &f.exe).filter(|e| !e.is_empty()) {
        let _ = std::process::Command::new(exe).spawn();
    }
    if result.is_empty() && !auto() {
        unsafe { MessageBoxW(None, w!("没测完就关掉了，这次没有结果。原来的任务栏软件已经重新打开。"), title, MB_OK) };
    }
}

fn measure(dir: &Path, pid: u32, own: &Path) -> String {
    say("正在打开测试用的任务栏……");
    let (settle, time, rounds) = if auto() { (4, 8, 2) } else { (4, 14, 2) };
    if !pause(Duration::from_secs(9)) {
        return String::new();
    }
    let dwm = lucent_core::win32::telemetry::process_named("dwm.exe");
    let mut sums = [Sum::default(); 3];
    for round in 0..rounds {
        // The second time in the other order: what changes with time weighs the same on each.
        let order: [usize; 3] = if round % 2 == 0 { [0, 1, 2] } else { [2, 1, 0] };
        for (k, i) in order.into_iter().enumerate() {
            set_mode(dir, i);
            say(format!("第 {} / {} 段：{}\n请先别动鼠标键盘，按 Esc 可以停下。", round * 3 + k + 1, rounds * 3, NAMES[i]));
            if !pause(Duration::from_secs(settle)) {
                return String::new();
            }
            let (from, cpu, before) = (Instant::now(), cpu_time(pid), stats(dir));
            let gpu = lucent_core::win32::telemetry::GpuMeter::start();
            if !pause(Duration::from_secs(time)) {
                return String::new();
            }
            let (Some(a), Some(b)) = (cpu, cpu_time(pid)) else {
                say("测试用的任务栏自己关掉了，没测成。按 Esc 退出。");
                return "bar gone".into();
            };
            let secs = from.elapsed().as_secs_f64();
            let after = stats(dir);
            let s = &mut sums[i];
            s.secs += secs;
            s.cpu += (b - a).as_secs_f64();
            if let Some((mine, all)) = gpu.map(|g| g.read(&[pid, dwm.unwrap_or(0)])) {
                s.gpu += mine[0] * secs;
                s.gpu_all += (mine[0] + mine[1]) * secs;
                let _ = all;
            }
            s.pictures += after[0] - before[0];
            s.on_gpu += after[1] - before[1];
            s.drawn += after[2] - before[2];
            s.memory = s.memory.max(lucent_core::win32::telemetry::private_bytes(pid) as f64 / 1048576.0);
        }
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    let mut out = String::from("测完了。下面的数越小越省（画面次数除外）。\n");
    for (i, s) in sums.iter().enumerate() {
        out += &format!(
            "{}\n    处理器 {:.2}%（单核 {:.1}%）   显卡 {:.2}%（加上系统合成 {:.2}%）   内存 {:.0} MB   实际画面 {:.1} 次/秒\n",
            NAMES[i],
            s.cpu / s.secs * 100.0 / threads,
            s.cpu / s.secs * 100.0,
            s.gpu / s.secs,
            s.gpu_all / s.secs,
            s.memory,
            s.pictures / s.secs
        );
    }
    let used = sums[1].on_gpu + sums[2].on_gpu > 0.0;
    out += if used { "画面全程留在显卡：可以用。\n" } else { "画面全程留在显卡：这台电脑用不了，已经自动退回旧做法，所以三行差不多是正常的。\n" };
    let cards = lucent_core::win32::telemetry::card_names().join("、");
    let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    out += &format!("显卡：{cards}   屏幕：{sw}×{sh}");
    let more = sums.iter().map(|s| format!("{:.1}/{:.1}", s.on_gpu / s.secs, s.drawn / s.secs)).collect::<Vec<_>>().join(" ");
    let file = own.with_file_name("玻璃对比结果.txt");
    let _ = std::fs::write(&file, format!("\u{feff}{}\n({more})\n", out).replace('\n', "\r\n"));
    say(out.clone());
    // Now by eye: the buttons switch it.
    while !QUIT.load(SeqCst) {
        let i = ASKED.swap(u32::MAX, SeqCst);
        if i < 3 {
            set_mode(dir, i as usize);
        }
        if auto() {
            pause(Duration::from_secs(9));
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    out
}

// ------------------------------------------------------------------ the window behind the bar

const STRIPE: i32 = 60;

fn rects(w: i32, k: i32) -> [RECT; 4] {
    std::array::from_fn(|i| {
        let bw = 190 * k / 96;
        let x = 28 * k / 96 + i as i32 * (bw + 12 * k / 96);
        let _ = w;
        RECT { left: x, top: 0, right: x + bw, bottom: 40 * k / 96 }
    })
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let measured = || TEXT.lock().unwrap().starts_with("测完了");
    match msg {
        WM_KEYDOWN => {
            match wp.0 as u32 {
                0x1B => QUIT.store(true, SeqCst),
                k @ 0x31..=0x33 if measured() => ASKED.store(k - 0x31, SeqCst),
                _ => {}
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN if measured() => {
            let k = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) } as i32;
            let mut r = RECT::default();
            let _ = unsafe { GetClientRect(hwnd, &mut r) };
            let top = panel_height(k) - 52 * k / 96;
            let (x, y) = ((lp.0 & 0xFFFF) as i16 as i32, (lp.0 >> 16 & 0xFFFF) as i16 as i32 - top);
            if let Some(i) = rects(r.right, k).iter().position(|b| x >= b.left && x < b.right && y >= b.top && y < b.bottom) {
                if i == 3 { QUIT.store(true, SeqCst) } else { ASKED.store(i as u32, SeqCst) }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            QUIT.store(true, SeqCst);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

fn panel_height(k: i32) -> i32 {
    320 * k / 96
}

/// The lower part of the screen: stripes in colours moving sideways, the words and figures above them.
fn window(_dir: &Path) {
    unsafe {
        let class = w!("LucentGlassCompare");
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&wc);
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        // Not the whole screen: that would read as a fullscreen program and hide the bar.
        let h = sh * 3 / 4;
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, class, w!("玻璃对比"), WS_POPUP | WS_VISIBLE, 0, sh - h, sw, h, None, None, None, None) else { return };
        let _ = SetForegroundWindow(hwnd);
        let k = windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) as i32;
        let dc = GetDC(Some(hwnd));
        let colours = [0x3C5AFFu32, 0xF4F4F4, 0x32B45A, 0x1E1E28, 0xE68C28, 0x14C8F0, 0xA03CB4, 0xF0C8C8];
        let period = STRIPE * colours.len() as i32;
        // The stripes, wide enough to slide by a whole period.
        let strip_h = h - panel_height(k);
        let stripes = CreateCompatibleDC(Some(dc));
        let old = SelectObject(stripes, CreateCompatibleBitmap(dc, sw + period, strip_h).into());
        for x in 0..(sw + period) / STRIPE + 1 {
            let b = CreateSolidBrush(COLORREF(colours[x as usize % colours.len()]));
            FillRect(stripes, &RECT { left: x * STRIPE, top: 0, right: (x + 1) * STRIPE, bottom: strip_h }, b);
            let _ = DeleteObject(b.into());
        }
        let back = CreateCompatibleDC(Some(dc));
        SelectObject(back, CreateCompatibleBitmap(dc, sw, panel_height(k)).into());
        let font = |px: i32, weight: i32| CreateFontW(-px * k / 96, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Microsoft YaHei UI"));
        let (small, bold) = (font(16, 400), font(18, 600));
        let started = Instant::now();
        let (mut shown, mut shown_mode) = (u64::MAX, u32::MAX);
        let mut msg = MSG::default();
        while !QUIT.load(SeqCst) {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let (done, mode) = (DONE.load(SeqCst), NOW.load(SeqCst));
            if (done, mode) != (shown, shown_mode) {
                (shown, shown_mode) = (done, mode);
                let text = TEXT.lock().unwrap().clone();
                let ph = panel_height(k);
                let bg = CreateSolidBrush(COLORREF(0x2A2020));
                FillRect(back, &RECT { left: 0, top: 0, right: sw, bottom: ph }, bg);
                let _ = DeleteObject(bg.into());
                SetBkMode(back, TRANSPARENT);
                SetTextColor(back, COLORREF(0xF5F5F5));
                SelectObject(back, small.into());
                let mut t: Vec<u16> = text.encode_utf16().collect();
                let m = 28 * k / 96;
                DrawTextW(back, &mut t, &mut RECT { left: m, top: 16 * k / 96, right: sw - m, bottom: ph - 60 * k / 96 }, DT_LEFT | DT_WORDBREAK | DT_NOPREFIX);
                if text.starts_with("测完了") {
                    SelectObject(back, bold.into());
                    for (i, (r, label)) in rects(sw, k).into_iter().zip(["旧做法 15", "新做法 15", "新做法 30", "结束"]).enumerate() {
                        let r = RECT { top: r.top + ph - 52 * k / 96, bottom: r.bottom + ph - 52 * k / 96, ..r };
                        let b = CreateSolidBrush(COLORREF(if i as u32 == mode { 0xC87828 } else { 0x5A4A4A }));
                        FillRect(back, &r, b);
                        let _ = DeleteObject(b.into());
                        let mut t: Vec<u16> = label.encode_utf16().collect();
                        DrawTextW(back, &mut t, &mut { r }, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                    }
                }
            }
            // Drawn once a refresh; what it costs is this process's, not the bar's.
            let x = (started.elapsed().as_secs_f64() * 240.0) as i32 % period;
            let _ = BitBlt(dc, 0, 0, sw, panel_height(k), Some(back), 0, 0, SRCCOPY);
            let _ = BitBlt(dc, 0, panel_height(k), sw, strip_h, Some(stripes), x, 0, SRCCOPY);
            if windows::Win32::Graphics::Dwm::DwmFlush().is_err() {
                std::thread::sleep(Duration::from_millis(16));
            }
        }
        SelectObject(stripes, old);
        let _ = DestroyWindow(hwnd);
    }
    let _ = (HSTRING::new(), PCWSTR::null());
}
