//! Hidden icons (HiddenTrayButton.tsx) and USB Eject (UsbEjectWidget.tsx).
//!
//! Hidden icons: a chevron tile; its card is a grid of compact tiles of the notification-area apps (lucent-core
//! `tray_icons`, never the Windows tray itself). Click = Open, right click = Lucent's own Open / Settings / Quit menu,
//! hover = the app's name. Icons kept on the bar (`tray_pinned`) sit before the chevron and answer like on Windows'
//! taskbar: click, double click, the app's own right-click menu. An icon is what the app shows now (`tray:icon:<id>`). Plugged USB drives are listed under the grid. Icons are PNG data URLs, decoded into the
//! dock's icon layers like app icons.

use lucent_core::win32::tray_icons::Action;
use lucent_render::Quad;
use serde_json::Value;

use super::data::{flag, num, text};
use super::format;
use super::ui::{RED, Ui, glyph};
use super::{Act, Cx, DockWidget, Need, Span};
use crate::dock::{Button, Measure};
use crate::ui::paint::Align;
use crate::ui::theme::Size;
use lucent_core::storage::settings::{MAX_TRAY_FLYOUT_SCALE, MAX_TRAY_ICON_SIZE, MIN_TRAY_FLYOUT_SCALE, MIN_TRAY_ICON_SIZE, Settings};

pub fn make(id: &str) -> Option<Box<dyn DockWidget>> {
    match id {
        "hidden-tray" => Some(Box::new(Tray::default())),
        "usb" => Some(Box::new(Usb::default())),
        _ => None,
    }
}

const MAX_COLUMNS: usize = 5;
const TRAY_PAD: f32 = 6.0;

/// The size tokens the Hidden icons card is laid out with: the bar's own while it follows the bar (the default),
/// otherwise the medium bar's tokens times `tray_flyout_scale`, so a taller or shorter bar leaves the card alone.
pub(crate) fn flyout_size(bar: &Size, settings: &Settings) -> Size {
    if settings.tray_flyout_follow_bar {
        return *bar;
    }
    let k = settings.tray_flyout_scale.clamp(MIN_TRAY_FLYOUT_SCALE, MAX_TRAY_FLYOUT_SCALE) as f32;
    let m = crate::ui::theme::size("medium");
    Size { height: m.height * k, padding: m.padding * k, pad_x: m.pad_x * k, gap: m.gap * k, icon: m.icon * k, font: m.font * k, small: m.small * k, extra: 0.0 }
}

pub(crate) const TRAY_SMALL_PX: f32 = 16.0;
pub(crate) const TRAY_LARGE_PX: f32 = 28.0;

/// Default drawn icon size (logical px) when `tray_icon_size == "medium"` (follows the dock bar).
pub(crate) fn default_icon_px(size: &Size) -> f32 {
    (size.icon * 0.6).round().clamp(MIN_TRAY_ICON_SIZE as f32, MAX_TRAY_ICON_SIZE as f32)
}

/// Effective drawn icon size (logical px) for `size` and `pref` (`"small" | "medium" | "large" | "<14..=36>"`).
pub(crate) fn tray_icon_px(size: &Size, pref: &str) -> f32 {
    match pref {
        "small" => TRAY_SMALL_PX,
        "medium" => default_icon_px(size),
        "large" => TRAY_LARGE_PX,
        other => other
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| v.round().clamp(MIN_TRAY_ICON_SIZE as f32, MAX_TRAY_ICON_SIZE as f32))
            .unwrap_or_else(|| default_icon_px(size)),
    }
}

/// Whole-pixel layout shared by measurement, painting and drag hit testing.
struct TrayGrid {
    columns: usize,
    rows: usize,
    icon: f32,
    cell: f32,
    gap: f32,
    unit: f32,
}

impl TrayGrid {
    fn new(size: &Size, pref: &str, count: usize) -> Self {
        // Use the fewest rows, then balance the columns (eight icons fill two rows of four).
        let rows = count.div_ceil(MAX_COLUMNS);
        let columns = count.div_ceil(rows.max(1));
        let icon = tray_icon_px(size, pref);
        let unit = (icon / 18.0).clamp(0.8, 1.55);
        let cell = icon + 2.0 * (3.0 * unit).round();
        let gap = (2.0 * unit).round();
        Self { columns, rows, icon, cell, gap, unit }
    }

    fn extent(&self, n: usize) -> f32 {
        n as f32 * self.cell + n.saturating_sub(1) as f32 * self.gap
    }

    fn width(&self) -> f32 {
        // Leave enough room for a short hover name or the loading / empty message.
        if self.columns == 0 { 160.0 } else { (self.extent(self.columns) + 2.0 * TRAY_PAD).max(84.0) }
    }

    fn header(&self) -> f32 {
        (14.0 * self.unit).round().max(13.0)
    }

    fn rect(&self, r: [f32; 4], rtl: bool, i: usize) -> [f32; 4] {
        let (col, row) = (i % self.columns, i / self.columns);
        let col = if rtl { self.columns - 1 - col } else { col };
        let x = (r[0] + (r[2] - self.extent(self.columns)) / 2.0).round();
        let step = self.cell + self.gap;
        [x + col as f32 * step, r[1].round() + self.header() + row as f32 * step, self.cell, self.cell]
    }
}

/// The tile's width: the icon size + 10 px (`calc(var(--lb-icon) + 10px)`), the USB pill the same.
fn chevron_width(size: &Size) -> f32 {
    size.icon + 10.0
}

#[derive(Default)]
struct Tray {
    /// The icon whose menu is open (its id).
    menu: Option<String>,
    /// Some icon is kept on the bar.
    pinned: bool,
    /// Those that open their app's own menu, as drawn.
    own_menu: Vec<[f32; 4]>,
    /// Every kept icon on the bar: a middle click there quits that icon's app, not the widget.
    kept_rects: Vec<[f32; 4]>,
    /// The last click on a kept icon, for double clicks.
    clicked: Option<(String, std::time::Instant)>,
}

/// `C:\…\UniKeyNT.exe` -> `unikeynt`, as `tray_pinned` stores it.
pub(crate) fn pin_name(icon: &Value) -> String {
    let exe = text(icon, "exe").to_lowercase();
    let file = exe.rsplit(['\\', '/']).next().unwrap_or_default();
    file.strip_suffix(".exe").unwrap_or(file).to_string()
}

/// The kept icons of running apps, in the order they were kept.
fn kept<'a>(cx: &Cx<'a>) -> Vec<&'a Value> {
    let all = cx.data.get("tray").as_array().map_or(&[][..], Vec::as_slice);
    cx.settings.tray_pinned.iter().filter_map(|n| all.iter().find(|i| !flag(i, "isSelf") && pin_name(i) == *n)).collect()
}

/// What the app shows now, else the picture of the last listing.
pub(crate) fn picture<'a>(data: &'a super::data::Data, icon: &'a Value) -> Option<&'a str> {
    // Never use a sibling icon as the fallback for an app with multiple live icons.
    let live = |key: &str| data.get(&format!("tray:icon:{key}")).as_str();
    live(text(icon, "id")).or_else(|| icon.get("iconPng").and_then(Value::as_str))
}

fn draw_icon(ui: &mut Ui, icon: &Value, r: [f32; 4]) {
    let png = picture(ui.cx.data, icon);
    if !png.is_some_and(|png| ui.tray_icon(png, r)) {
        let muted = ui.t().muted;
        ui.glyph(glyph::LAYERS, r[2] * 0.68, r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, muted);
    }
}

fn drives(cx: &Cx) -> Vec<Value> {
    cx.data.get("usb").as_array().cloned().unwrap_or_default()
}

/// One row per drive: name + letter, used space, Eject (`UsbDriveRows`). Returns the height used.
fn drive_rows(ui: &mut Ui, r: [f32; 4], y0: f32, list: &[Value]) -> f32 {
    let cx = ui.cx;
    let (text_c, faint, accent, track, card) = (cx.theme.text, cx.theme.faint, cx.theme.accent, cx.theme.track, cx.theme.card);
    let l = cx.lang;
    let mut y = y0;
    for d in list {
        let b = [r[0], y, r[2], 52.0];
        ui.quad(Quad::new(b[0], b[1], b[2], b[3], card).radius(8.0));
        ui.glyph(glyph::USB, 16.0, ui.at(b, 8.0, 16.0) + 8.0, y + 26.0, accent);
        let (free, total) = (num(d, "freeBytes").unwrap_or(0.0), num(d, "totalBytes").unwrap_or(0.0));
        let used = if total > 0.0 { 1.0 - free / total } else { 0.0 };
        let label = match text(d, "label") {
            "" => cx.t("usb.drive"),
            s => s,
        };
        let eject = cx.t("usb.eject");
        let bw = ui.measure(eject, 12.0, 600) + 20.0;
        let x = 8.0 + 16.0 + 10.0;
        let w = (b[2] - x - bw - 16.0).max(0.0);
        ui.label(&format!("{label} ({})", text(d, "letter")), 12.5, 600, ui.at(b, x, w), w, y + 12.0, Align::Start, text_c);
        ui.progress([ui.at(b, x, w), y + 23.0, w, 4.0], used as f32, if used > 0.9 { RED } else { accent });
        let s = cx.tf("storage.freeOf", &[("free", &format::gb(l, free / 1024f64.powi(3))), ("total", &format::gb(l, total / 1024f64.powi(3)))]);
        ui.label_ltr(&s, 10.5, 400, ui.at(b, x, w), w, y + 39.0, if cx.rtl { Align::End } else { Align::Start }, faint);
        let eb = [ui.at(b, b[2] - 8.0 - bw, bw), y + 12.0, bw, 28.0];
        let hover = ui.hovered(eb);
        ui.quad(Quad::new(eb[0], eb[1], eb[2], eb[3], if hover { cx.theme.card_hover } else { track }).radius(8.0));
        ui.label(eject, 12.0, 600, eb[0], eb[2], eb[1] + 14.0, Align::Center, text_c);
        if ui.clicked(eb) {
            ui.act(Act::Eject(text(d, "id").to_string()));
        }
        y += 56.0;
    }
    y - y0
}

/// The last eject's answer: « safe to remove » or why not.
fn eject_status(ui: &mut Ui, r: [f32; 4], y: f32) -> f32 {
    let cx = ui.cx;
    let e = cx.data.get("usb:ejected");
    if e.is_null() {
        return 0.0;
    }
    // Shown for 8 s after the eject, then gone (it used to stay up for good, under drives plugged in later).
    const SHOWN_MS: u64 = 8_000;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let age = now.saturating_sub(e.get("at").and_then(Value::as_u64).unwrap_or(0));
    if age >= SHOWN_MS {
        return 0.0;
    }
    ui.wake_in((SHOWN_MS - age) as f32 / 1000.0 + 0.05);
    let (msg, c) = match e.get("error").and_then(Value::as_str) {
        None => (cx.t("usb.safe").to_string(), cx.theme.muted),
        Some("Device is currently in use") => (cx.t("usb.inUse").to_string(), RED),
        Some(err) => (err.to_string(), RED),
    };
    ui.label(&msg, 11.5, 500, r[0], r[2], y + 8.0, Align::Start, c);
    18.0
}

pub(crate) fn click_action(last: &mut Option<(String, std::time::Instant)>, icon: &Value) -> Act {
    let id = text(icon, "id").to_owned();
    let double = std::time::Duration::from_millis(unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() } as u64);
    let again = flag(icon, "hasMenu") && last.take().is_some_and(|(c, at)| c == id && at.elapsed() < double);
    if !again {
        *last = Some((id.clone(), std::time::Instant::now()));
    }
    Act::Tray(id, if again { Action::DoubleClick } else { Action::Click })
}

pub(crate) fn icons(data: &super::data::Data) -> impl Iterator<Item = &Value> {
    data.get("tray").as_array().into_iter().flatten().filter(|i| !flag(i, "isSelf"))
}

/// The pointer is already unfolded into the same virtual space as the card.
pub(crate) fn hit(widgets: &super::Widgets, size: &Size, pref: &str, rtl: bool, p: (f32, f32)) -> Option<String> {
    let f = widgets.flyout.as_ref()?;
    if f.closing || f.alpha <= 0.5 || widgets.items.get(f.index)?.widget != "hidden-tray" || !super::ui::inside(f.rect, p) {
        return None;
    }
    let [x, y, w, h] = f.rect;
    let r = [x + TRAY_PAD, y + TRAY_PAD, w - 2.0 * TRAY_PAD, h - 2.0 * TRAY_PAD];
    let grid = TrayGrid::new(size, pref, icons(&widgets.data).count());
    let (_, icon) = icons(&widgets.data).enumerate().find(|(i, _)| super::ui::inside(grid.rect(r, rtl, *i), p))?;
    let id = text(icon, "id");
    (!id.is_empty()).then(|| id.to_owned())
}

/// Size of a kept icon and its slot.
fn pin_size(size: &Size) -> (f32, f32) {
    let icon = (size.icon * 0.72).round();
    (icon, icon + 8.0)
}

impl DockWidget for Tray {
    fn width(&mut self, cx: &Cx, _m: &mut dyn Measure, _span: Span, size: &Size) -> f32 {
        self.pinned = !cx.settings.tray_pinned.is_empty();
        chevron_width(size) + kept(cx).len() as f32 * pin_size(size).1
    }

    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], _span: Span) {
        let cx = ui.cx;
        let (icon_w, slot) = pin_size(cx.size);
        let chevron = chevron_width(cx.size).min(r[2]);
        // A left / right bar only has room for the chevron: the kept icons stay in the card.
        let fit = ((r[2] - chevron + 0.5) / slot).max(0.0) as usize;
        self.own_menu.clear();
        self.kept_rects.clear();
        for (i, icon) in kept(cx).into_iter().take(fit).enumerate() {
            let b = [ui.at(r, i as f32 * slot, slot), r[1], slot, r[3]];
            if ui.hovered(b) {
                ui.quad(Quad::new(b[0], b[1], b[2], b[3], cx.theme.card_hover).radius(cx.card_radius.min(8.0)));
            }
            let ix = (b[0] + (slot - icon_w) / 2.0).round();
            let iy = (r[1] + (r[3] - icon_w) / 2.0).round();
            draw_icon(ui, icon, [ix, iy, icon_w, icon_w]);
            let id = text(icon, "id").to_string();
            self.kept_rects.push(b);
            if flag(icon, "hasMenu") {
                self.own_menu.push(b);
                if ui.clicked_with(b, Button::Right) {
                    ui.act(Act::Tray(id.clone(), Action::Menu));
                }
            }
            if ui.clicked_with(b, Button::Middle) {
                ui.act(Act::Tray(id.clone(), Action::Quit));
            }
            if ui.clicked(b) {
                ui.act(click_action(&mut self.clicked, icon));
            }
        }
        let r = [ui.at(r, r[2] - chevron, chevron), r[1], chevron, r[3]];
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        // ^ docked at the bottom (the card opens above).
        let muted = ui.t().muted;
        ui.glyph(glyph::UP, 13.0, r[0] + r[2] / 2.0, r[1] + r[3] / 2.0 - 1.0, muted);
    }

    fn flyout_width(&self, cx: &Cx) -> Option<f32> {
        let pref = cx.settings.tray_icon_size.as_str();
        let size = flyout_size(cx.size, cx.settings);
        let base = TrayGrid::new(&size, pref, icons(cx.data).count()).width();
        // USB drives listed under the icons: their rows (name, bar, free space, Eject) need the USB card's width; a
        // small grid left them a few px and squeezed the text to nothing.
        Some(if drives(cx).is_empty() { base } else { base.max(300.0) })
    }

    fn flyout_padding(&self) -> f32 {
        TRAY_PAD
    }

    fn opened(&mut self, _acts: &mut Vec<Act>) {
        self.menu = None;
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let (text_c, muted_c, hover_c) = (cx.theme.text, cx.theme.muted, cx.theme.card_hover);
        let tray = cx.data.get("tray");
        let icons: Vec<&Value> = icons(cx.data).collect();
        let fsize = flyout_size(cx.size, cx.settings);
        let grid = TrayGrid::new(&fsize, &cx.settings.tray_icon_size, icons.len());
        let u = grid.unit;
        let mut y = r[1];
        if icons.is_empty() {
            let h = (24.0 * u).round();
            ui.label(cx.t(if tray.is_null() { "tray.loading" } else { "tray.none" }), fsize.small.min(h * 0.7), 400, r[0], r[2], y + h / 2.0, Align::Center, muted_c);
            y += h;
        } else {
            y += grid.header() + grid.extent(grid.rows);
        }
        let inset = (grid.cell - grid.icon) / 2.0;
        for (i, icon) in icons.iter().enumerate() {
            let b = grid.rect(r, cx.rtl, i);
            let id = text(icon, "id").to_string();
            if ui.hovered(b) {
                // One line keeps the grid stationary when the pointer crosses a cell.
                let name = text(icon, "name");
                if !name.is_empty() {
                    let size = fsize.small.clamp(10.0, grid.header() - 3.0);
                    ui.label(name, size, 600, r[0], r[2], (r[1] + grid.header() / 2.0).round(), Align::Center, text_c);
                }
                ui.quad(Quad::new(b[0], b[1], b[2], b[3], hover_c).radius(6.0 * u));
            }
            let inner = [b[0] + inset, b[1] + inset, grid.icon, grid.icon];
            draw_icon(ui, icon, inner);
            if ui.clicked(b) {
                self.menu = None;
                if flag(icon, "hasMenu") {
                    ui.act(click_action(&mut self.clicked, icon));
                } else {
                    ui.act(Act::Tray(id.clone(), Action::Open));
                    ui.close_flyout = true;
                }
            } else if ui.clicked_with(b, Button::Right) {
                // The dock's glass menu, at the cursor, over this card (Pin · App menu · Open · Settings · Quit).
                let pin = pin_name(icon);
                let on = cx.settings.tray_pinned.contains(&pin);
                ui.act(Act::TrayMenu(id, pin, on, flag(icon, "hasMenu")));
            } else if ui.clicked_with(b, Button::Middle) {
                // Middle click: quit the app (its windows closed, leftovers ended), like the menu's « Quitter ».
                ui.act(Act::Tray(id, Action::Quit));
            }
        }
        let usb = drives(cx);
        if !usb.is_empty() {
            y += 12.0 * u;
            ui.label(cx.t("widget.usb.name"), 11.0, 600, r[0], r[2], y + 6.0 * u, Align::Start, muted_c);
            y += 16.0 * u;
            y += drive_rows(ui, r, y, &usb);
            y += eject_status(ui, r, y);
        }
        y - r[1]
    }

    fn needs(&self, open: bool) -> Vec<Need> {
        match (open, self.pinned) {
            (true, _) => vec![Need::Tray, Need::Usb],
            (false, true) => vec![Need::TrayPinned],
            _ => Vec::new(),
        }
    }

    fn takes_right_click(&self, p: (f32, f32)) -> bool {
        self.own_menu.iter().any(|r| super::ui::inside(*r, p))
    }
    fn takes_middle_click(&self, p: (f32, f32)) -> bool {
        self.kept_rects.iter().any(|r| super::ui::inside(*r, p))
    }
}

#[derive(Default)]
struct Usb;

impl DockWidget for Usb {
    fn width(&mut self, _cx: &Cx, _m: &mut dyn Measure, _span: Span, size: &Size) -> f32 {
        chevron_width(size) + 4.0
    }

    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], _span: Span) {
        let cx = ui.cx;
        let count = drives(cx).len();
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        let c = if count > 0 { cx.theme.text } else { cx.theme.muted };
        ui.glyph(glyph::USB, 17.0, r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, c);
        if count > 0 {
            // Count badge at the top end corner.
            let n = count.to_string();
            let w = (ui.measure(&n, 9.5, 700) + 8.0).max(15.0);
            let x = ui.at(r, r[2] - 4.0 - w, w);
            let accent = cx.theme.accent;
            ui.quad(Quad::new(x, r[1] + 4.0, w, 15.0, accent).radius(7.5));
            ui.label_ltr(&n, 9.5, 700, x, w, r[1] + 11.5, Align::Center, crate::ui::theme::ink_on(accent));
        }
    }

    fn flyout_width(&self, _cx: &Cx) -> Option<f32> {
        Some(300.0)
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let (text_c, muted_c) = (cx.theme.text, cx.theme.muted);
        let mut y = r[1];
        ui.label(cx.t("widget.usb.name"), cx.size.font, 600, r[0], r[2], y + 9.0, Align::Start, text_c);
        y += 26.0;
        let usb = cx.data.get("usb");
        let list = drives(cx);
        if usb.is_null() || list.is_empty() {
            ui.label(cx.t(if usb.is_null() { "common.loading" } else { "usb.none" }), 12.0, 400, r[0], r[2], y + 18.0, Align::Center, muted_c);
            y += 40.0;
        } else {
            y += drive_rows(ui, r, y, &list);
        }
        y += eject_status(ui, r, y);
        y - r[1]
    }

    fn needs(&self, _open: bool) -> Vec<Need> {
        vec![Need::Usb]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::size;

    #[test]
    fn tray_grid_balances_rows_and_keeps_the_last_cell_inside_the_card() {
        for (count, columns, rows) in [(0, 0, 0), (1, 1, 1), (5, 5, 1), (6, 3, 2), (8, 4, 2), (10, 5, 2), (11, 4, 3), (16, 4, 4)] {
            let grid = TrayGrid::new(&size("medium"), "medium", count);
            assert_eq!((grid.columns, grid.rows), (columns, rows));
            if count == 0 {
                assert!(grid.width() >= 160.0);
                continue;
            }
            let w = grid.width() - 2.0 * TRAY_PAD;
            let h = grid.header() + grid.extent(grid.rows);
            for rtl in [false, true] {
                let [x, y, cw, ch] = grid.rect([0.0, 0.0, w, h], rtl, count - 1);
                assert!(x >= 0.0 && x + cw <= w);
                assert_eq!(y + ch, h);
            }
        }
    }

    #[test]
    fn the_card_follows_the_bar_instead_of_fixed_pixels() {
        let grid = |id| TrayGrid::new(&size(id), "medium", 8);
        let (short, medium, tall) = (grid("30"), grid("medium"), grid("large"));
        assert_eq!((medium.icon, medium.cell, medium.gap), (18.0, 24.0, 2.0));
        assert_eq!(short.icon, MIN_TRAY_ICON_SIZE as f32);
        assert!(short.cell < medium.cell && medium.cell < tall.cell);
        assert!(short.width() < medium.width() && medium.width() < tall.width());
        assert!(tall.unit > 1.0 && short.unit < 1.0);
    }

    #[test]
    fn a_fixed_card_scale_ignores_the_bar_height() {
        let mut s = Settings::default();
        let width = |size: &Size| TrayGrid::new(size, "medium", 8).width();
        let (short, medium, tall) = (size("30"), size("medium"), size("large"));
        // By default the card follows the bar.
        assert_eq!(flyout_size(&tall, &s), tall);
        s.tray_flyout_follow_bar = false;
        s.tray_flyout_scale = 1.0;
        // At 100 % the card is the medium bar's, whatever the bar.
        assert_eq!(flyout_size(&tall, &s), medium);
        assert_eq!(flyout_size(&short, &s), medium);
        assert_eq!(width(&flyout_size(&tall, &s)), width(&medium));
        // The scale grows and shrinks the whole card, text included.
        s.tray_flyout_scale = 1.5;
        let big = flyout_size(&short, &s);
        assert!(width(&big) > width(&medium));
        assert!((big.small - medium.small * 1.5).abs() < 0.01);
        s.tray_flyout_scale = 0.8;
        assert!(width(&flyout_size(&tall, &s)) < width(&medium));
    }

    #[test]
    fn tray_icon_size_presets_and_custom_pixels_fit_their_cells() {
        let grid = |pref: &str| TrayGrid::new(&size("medium"), pref, 8);
        let (small, medium, large) = (grid("small"), grid("medium"), grid("large"));
        assert_eq!((small.icon, large.icon), (16.0, 28.0));
        assert!(small.cell < medium.cell && medium.cell < large.cell);
        assert!(small.gap <= medium.gap && medium.gap < large.gap);
        assert!(small.width() < medium.width() && medium.width() < large.width());
        for px in 14..=36 {
            let custom = grid(&px.to_string());
            assert_eq!(custom.icon, px as f32);
            assert!(custom.icon < custom.cell);
        }
        assert_eq!(grid("invalid").width(), medium.width());
    }
}
