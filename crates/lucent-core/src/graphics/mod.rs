//! Liquid-glass backdrop source.
//!
//! * `dxgi_capture`: desktop duplication of whatever is behind the dock (and the Settings window).
//! * `on_gpu`: the dock's frame handed to the renderer on the graphics card itself, when both use the same one.
//!
//! The dock source only runs while the theme is liquid glass; the Settings one while it is open. How a frame
//! reaches the screen is the app's business: the Tauri app serves it as `glass://capture`, the native app
//! uploads it to a wgpu texture.

pub mod dxgi_capture;
mod on_gpu;

pub use on_gpu::Picture;

use std::sync::Arc;

use windows::Win32::Foundation::RECT;

use crate::events::Sink;

/// The most recent backdrop frame. `seq == 0` means "no frame". The pixel buffer is reused across
/// frames and only grows when the captured region does.
pub struct FrameBuffer {
    pub seq: u64,
    pub width: u32,
    pub height: u32,
    /// Where the dock pill sits inside the frame, `[x, y, w, h]` in pixels. The capture
    /// includes a margin around the pill so the blur has real colour to pull in.
    pub inner: [u32; 4],
    /// Screen position (physical px) of the frame's top-left pixel (dock frames): lets a pill that resizes between
    /// captures find itself inside the last frame.
    pub origin: [i32; 2],
    /// Tightly packed BGRA rows, `width * height * 4` bytes (RGBA for the Settings-window frame). Empty with a `picture`.
    pub bgra: Vec<u8>,
    /// The frame on the graphics card instead, for a renderer on the same one (`dxgi_capture::drawn_on`).
    pub picture: Option<Arc<Picture>>,
    /// With a `picture`: how bright it is, `CELL` x `CELL` pixels to a word (see `cells_luminance`).
    pub cells: Vec<u32>,
    /// Mean relative luminance, 0..1 (Settings-window frame only; 0 for the dock's).
    pub lum: f32,
}

impl FrameBuffer {
    pub const fn empty() -> FrameBuffer {
        FrameBuffer { seq: 0, width: 0, height: 0, inner: [0; 4], origin: [0; 2], bgra: Vec::new(), picture: None, cells: Vec::new(), lum: 0.0 }
    }

    /// No frame any more, and its memory given back.
    fn clear(&mut self) {
        (self.seq, self.bgra, self.picture, self.cells) = (0, Vec::new(), None, Vec::new());
    }
}

/// Side of the squares whose brightness the graphics card reports.
const CELL: u32 = 8;

/// Mean luminance `(gamma, WCAG linear)` (0..1) of `[x, y, w, h]` in a `width` x `height` frame, from its `cells`: each
/// counts for the part of it inside.
pub fn cells_luminance(cells: &[u32], width: u32, height: u32, [x, y, w, h]: [u32; 4]) -> (f32, f32) {
    let (right, bottom) = ((x + w).min(width), (y + h).min(height));
    let cols = width.div_ceil(CELL);
    let part = |cell: u32, from: u32, to: u32| ((cell + 1) * CELL).min(to).saturating_sub((cell * CELL).max(from));
    let (mut gamma, mut linear, mut n) = (0.0f64, 0.0f64, 0.0f64);
    for cy in y / CELL..bottom.div_ceil(CELL) {
        for cx in x / CELL..right.div_ceil(CELL) {
            let Some(&cell) = cells.get((cy * cols + cx) as usize) else { continue };
            let area = f64::from(part(cx, x, right) * part(cy, y, bottom));
            gamma += area * f64::from(cell & 0xFFFF);
            linear += area * f64::from(cell >> 16);
            n += area;
        }
    }
    if n == 0.0 { (0.0, 0.0) } else { ((gamma / n / 65535.0) as f32, (linear / n / 65535.0) as f32) }
}

/// Start the capture thread; new frames are announced to `sink`.
pub fn start(sink: Sink) {
    dxgi_capture::start(sink);
}

/// Enable the capture for the current theme / settings. `dock_hwnd`: the window excluded from capture.
pub fn configure(dock_hwnd: Option<isize>, liquid_glass: bool, snapshot: bool, all_monitors: bool) {
    dxgi_capture::set_snapshot(snapshot);
    dxgi_capture::set_enabled(dock_hwnd, liquid_glass);
    dxgi_capture::set_extra_enabled(all_monitors);
}

/// Screen-space physical rect of the dock pill.
pub fn set_rect(rect: RECT) {
    dxgi_capture::set_rect(rect);
}

/// Track the Settings window (excluded from capture, captured behind); `None` once it is destroyed.
pub fn set_panel(hwnd: isize, rect: Option<RECT>) {
    dxgi_capture::set_panel(hwnd, rect);
}

/// Pause while the dock is hidden behind a fullscreen app.
pub fn set_paused(paused: bool) {
    dxgi_capture::set_paused(paused);
}

pub fn status() -> String {
    if !dxgi_capture::live_supported() {
        let os = crate::win32::os::version();
        return format!("frosted fallback: live glass needs Windows 10 2004+ ({} build {})", os.name(), os.build);
    }
    format!("live: {}", dxgi_capture::status())
}
