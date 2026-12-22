//! Image Frame (MediaFrameWidget.tsx): your GIF, WebP or picture in a glass frame.

use lucent_render::Quad;
use serde_json::{Value, json};

use super::data::{num, text};
use super::ui::{Ui, glyph};
use super::{Act, Cx, DockWidget, Span, tile_height};
use crate::dock::Measure;
use crate::ui::paint::Align;
use crate::ui::theme::{Size, oklch, with_alpha};

pub fn make(id: &str) -> Option<Box<dyn DockWidget>> {
    match id {
        "media-frame" => Some(Box::new(Frame::default())),
        _ => None,
    }
}

/// `FrameConfig` of the note `media-frame:<instance>`.
#[derive(Clone, Debug, PartialEq)]
struct FrameConfig {
    /// `file` (a frame file name), `url`, `preset` (aurora / dusk / mono) or none.
    source: Option<(String, String)>,
    /// `cover` (fills, but a frame far wider than the picture shows it over its blurred copy), `fill` (always fills, at the
    /// zoom and place chosen) or `contain` (whole).
    fit: &'static str,
    ratio: f32,
    /// `fill`: how close (1..`MAX_ZOOM`) and which part, 0..1 across and down.
    zoom: f32,
    at: (f32, f32),
}

const MAX_ZOOM: f32 = 4.0;

impl Default for FrameConfig {
    fn default() -> FrameConfig {
        FrameConfig { source: Some(("preset".into(), "aurora".into())), fit: "cover", ratio: 1.0, zoom: 1.0, at: (0.5, 0.5) }
    }
}

fn shape_ratio(shape: &str) -> f32 {
    match shape {
        "banner" => 5.0 / 2.0,
        "wide" => 16.0 / 9.0,
        _ => 1.0,
    }
}

/// Widest an Image widget gets: 5x the widest shape (banner, 5:2).
pub const FRAME_MAX_RATIO: f32 = 12.5;

/// The picture file an Image widget shows, from its note in `data`.
pub fn frame_file(data: &crate::widgets::Data, instance: &str) -> Option<String> {
    let raw = data.get(&format!("note:media-frame:{instance}")).as_str()?;
    parse_frame(raw).source.filter(|(k, _)| k == "file").map(|(_, n)| n)
}

pub fn frame_ratio(data: &crate::widgets::Data, instance: &str) -> f32 {
    data.get(&format!("note:media-frame:{instance}")).as_str().map_or(1.0, |raw| if raw.is_empty() { 1.0 } else { parse_frame(raw).ratio })
}

/// The note with its width (`ratio`, tile heights) replaced; the rest kept as written.
pub fn frame_with_ratio(data: &crate::widgets::Data, instance: &str, ratio: f32) -> String {
    let raw = data.get(&format!("note:media-frame:{instance}")).as_str().unwrap_or_default();
    let mut v = serde_json::from_str::<Value>(raw).ok().filter(Value::is_object).unwrap_or_else(|| frame_json(&FrameConfig::default(), "square").parse().unwrap_or_default());
    v["ratio"] = json!(ratio.clamp(1.0, FRAME_MAX_RATIO));
    v.to_string()
}

fn parse_frame(raw: &str) -> FrameConfig {
    let Ok(v) = serde_json::from_str::<Value>(raw) else { return FrameConfig::default() };
    let d = FrameConfig::default();
    let source = match v.get("source") {
        None => d.source,
        Some(Value::Null) => None,
        Some(s) => match text(s, "kind") {
            "file" => Some(("file".into(), text(s, "name").into())),
            "url" => Some(("url".into(), text(s, "url").into())),
            "preset" => Some(("preset".into(), text(s, "id").into())),
            _ => None,
        },
    };
    let ratio = num(&v, "ratio").map(|r| r as f32).unwrap_or_else(|| shape_ratio(text(&v, "shape"))).clamp(1.0, FRAME_MAX_RATIO);
    let fit = FITS.iter().find(|f| f.0 == text(&v, "fit")).map_or("cover", |f| f.0);
    let part = |key: &str| num(&v, key).map_or(0.5, |p| (p as f32).clamp(0.0, 1.0));
    FrameConfig { source, fit, ratio, zoom: num(&v, "zoom").map_or(1.0, |z| (z as f32).clamp(1.0, MAX_ZOOM)), at: (part("x"), part("y")) }
}

fn frame_json(c: &FrameConfig, shape: &str) -> String {
    let source = match &c.source {
        Some((k, v)) if k == "file" => json!({ "kind": "file", "name": v }),
        Some((k, v)) if k == "url" => json!({ "kind": "url", "url": v }),
        Some((_, v)) => json!({ "kind": "preset", "id": v }),
        None => Value::Null,
    };
    json!({ "source": source, "fit": c.fit, "shape": shape, "ratio": c.ratio, "zoom": c.zoom, "x": c.at.0, "y": c.at.1 }).to_string()
}

/// The three preset gradients (`.lb-frame-*`, 120deg in OKLCH).
fn preset_colors(id: &str) -> [lucent_render::Rgba; 3] {
    match id {
        "dusk" => [oklch(0.58, 0.19, 25.0, 1.0), oklch(0.42, 0.17, 320.0, 1.0), oklch(0.74, 0.13, 70.0, 1.0)],
        "mono" => [oklch(0.22, 0.01, 270.0, 1.0), oklch(0.48, 0.01, 270.0, 1.0), oklch(0.30, 0.01, 270.0, 1.0)],
        _ => [oklch(0.62, 0.17, 160.0, 1.0), oklch(0.48, 0.20, 265.0, 1.0), oklch(0.70, 0.15, 200.0, 1.0)],
    }
}

const PRESETS: [(&str, &str); 3] = [("aurora", "frame.preset.aurora"), ("dusk", "frame.preset.dusk"), ("mono", "frame.preset.mono")];
const FITS: [(&str, &str); 3] = [("cover", "settings.timeAuto"), ("fill", "frame.cover"), ("contain", "frame.contain")];
const SHAPES: [(&str, &str); 3] = [("square", "frame.square"), ("wide", "frame.wide"), ("banner", "frame.banner")];

#[derive(Default)]
struct Frame {
    /// Parsed from the note; parsed again whenever the note changes (a picked picture, an edge drag).
    config: Option<FrameConfig>,
    raw: Option<String>,
    asked: bool,
    /// Changed by a slider still held: saved once, when it is let go.
    unsaved: bool,
}

impl Frame {
    fn config(&mut self, cx: &Cx) -> FrameConfig {
        if let Some(raw) = cx.data.get(&format!("note:media-frame:{}", cx.instance)).as_str() {
            if self.raw.as_deref() != Some(raw) {
                self.raw = Some(raw.to_string());
                self.config = Some(if raw.is_empty() { FrameConfig::default() } else { parse_frame(raw) });
            }
        }
        self.config.clone().unwrap_or_default()
    }
}

impl DockWidget for Frame {
    fn width(&mut self, cx: &Cx, _m: &mut dyn Measure, _span: Span, size: &Size) -> f32 {
        tile_height(size) * self.config(cx).ratio
    }

    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], _span: Span) {
        let cx = ui.cx;
        if !self.asked {
            self.asked = true;
            ui.act(Act::LoadNote(format!("media-frame:{}", cx.instance)));
        }
        let c = self.config(cx);
        let radius = cx.card_radius;
        if ui.card(r, true) {
            ui.toggle_flyout = true;
        }
        match &c.source {
            Some((k, id)) if k == "preset" => {
                let [a, b, d] = preset_colors(id);
                ui.quad(Quad::new(r[0], r[1], r[2], r[3], a).radius(radius).ramp(2.0, [0.0, 0.5, 1.0], [a, b, d]));
            }
            Some((k, name)) if k == "file" => {
                let key = format!("frame:{name}");
                let shown = match c.fit {
                    "fill" => ui.picture_part(&key, name, r, radius, c.zoom, c.at),
                    "contain" => ui.picture(&key, name, r, false, radius),
                    _ => ui.picture_framed(&key, name, r, radius),
                };
                if !shown {
                    ui.glyph(glyph::PHOTO, 16.0, r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, cx.theme.muted);
                }
            }
            // shortcut: web image URLs are not fetched by the native dock (placeholder); fetch through the providers' HTTP client if wanted.
            _ => ui.glyph(glyph::PHOTO, 16.0, r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, cx.theme.muted),
        }
        // Concentric glass rim.
        ui.quad(Quad::new(r[0], r[1], r[2], r[3], [0.0; 4]).radius(radius).border(1.0, [1.0, 1.0, 1.0, 0.14]));
    }

    fn flyout_width(&self, _cx: &Cx) -> Option<f32> {
        Some(260.0)
    }

    fn flyout(&mut self, ui: &mut Ui, r: [f32; 4]) -> f32 {
        let cx = ui.cx;
        let mut c = self.config(cx);
        let (text_c, muted_c, track, hover, accent) = (cx.theme.text, cx.theme.muted, cx.theme.track, cx.theme.card_hover, cx.theme.accent);
        let small = cx.size.small;
        let mut y = r[1];
        let before = c.clone();
        // Presets: three swatches.
        ui.label(cx.t("frame.presets"), small, 600, r[0], r[2], y + 8.0, Align::Start, muted_c);
        y += 20.0;
        let sw = (r[2] - 16.0) / 3.0;
        for (i, (id, label)) in PRESETS.iter().enumerate() {
            let b = [ui.at(r, i as f32 * (sw + 8.0), sw), y, sw, 52.0];
            let [a, m, d] = preset_colors(id);
            ui.quad(Quad::new(b[0], b[1], b[2], 36.0, a).radius(8.0).ramp(2.0, [0.0, 0.5, 1.0], [a, m, d]));
            if c.source.as_ref().is_some_and(|(k, v)| k == "preset" && v == id) {
                ui.quad(Quad::new(b[0], b[1], b[2], 36.0, [0.0; 4]).radius(8.0).border(2.0, accent));
            }
            ui.label(cx.t(label), small, 500, b[0], b[2], b[1] + 46.0, Align::Center, text_c);
            if ui.clicked(b) {
                c.source = Some(("preset".into(), (*id).into()));
            }
        }
        y += 64.0;
        // Shape, then fit: segmented rows.
        let segmented = |ui: &mut Ui, y: f32, items: &[(&str, &'static str)], on: &dyn Fn(&str) -> bool| -> Option<String> {
            let w = (r[2] - 4.0 * (items.len() as f32 - 1.0)) / items.len() as f32;
            let mut out = None;
            for (i, (id, label)) in items.iter().enumerate() {
                let b = [ui.at(r, i as f32 * (w + 4.0), w), y, w, 28.0];
                let sel = on(id);
                ui.quad(Quad::new(b[0], b[1], b[2], b[3], if sel { with_alpha(accent, 0.9) } else if ui.hovered(b) { hover } else { track }).radius(8.0));
                ui.label(cx.t(label), small, 600, b[0], b[2], b[1] + 14.0, Align::Center, if sel { crate::ui::theme::ink_on(accent) } else { text_c });
                if ui.clicked(b) {
                    out = Some((*id).to_string());
                }
            }
            out
        };
        let ratio = c.ratio;
        let picked_shape = segmented(ui, y, &SHAPES, &|id| (shape_ratio(id) - ratio).abs() < 0.01);
        y += 36.0;
        let fit = c.fit;
        let picked_fit = segmented(ui, y, &FITS, &|id| id == fit);
        y += 28.0;
        let mut shape = SHAPES.iter().find(|(id, _)| (shape_ratio(id) - c.ratio).abs() < 0.01).map_or("square", |s| s.0).to_string();
        if let Some(s) = picked_shape {
            c.ratio = shape_ratio(&s);
            shape = s;
        }
        if let Some(f) = picked_fit.and_then(|f| FITS.iter().find(|x| x.0 == f)) {
            c.fit = f.0;
        }
        // The part of the picture that shows; the tile beside the card follows live.
        if c.fit == "fill" && c.source.as_ref().is_some_and(|s| s.0 == "file") {
            y += 8.0;
            let rtl = cx.rtl;
            let rows: [(&str, &mut f32, f32, f32); 3] = [("frame.zoom", &mut c.zoom, 1.0, MAX_ZOOM), ("frame.moveX", &mut c.at.0, 0.0, 1.0), ("frame.moveY", &mut c.at.1, 0.0, 1.0)];
            for (i, (label, value, min, max)) in rows.into_iter().enumerate() {
                let lw = 104.0;
                ui.label(cx.t(label), small, 500, ui.at(r, 0.0, lw), lw, y + 13.0, Align::Start, text_c);
                let w = r[2] - lw - 14.0;
                // Across follows the picture, left to right in every language.
                if let Some(v) = ui.slider(40 + i as u64, [ui.at(r, lw + 7.0, w), y + 11.0, w, 4.0], (*value - min) / (max - min), accent, rtl && i == 0, 0.05) {
                    *value = min + v * (max - min);
                }
                y += 26.0;
            }
        }
        if c != before {
            self.config = Some(c.clone());
            self.unsaved = true;
        }
        if self.unsaved && !ui.input.down {
            self.unsaved = false;
            ui.act(Act::NoteSave(format!("media-frame:{}", cx.instance), frame_json(&c, &shape)));
        }
        y - r[1]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_shows_the_part_of_the_picture_asked_for() {
        use crate::widgets::ui::crop_picture;
        // A picture twice as wide as high, on the middle band of its square layer, in a square frame.
        let b = [0.0, 0.25, 1.0, 0.75];
        let r = [0.0, 0.0, 60.0, 60.0];
        assert_eq!(crop_picture(r, b, 1.0, (0.5, 0.5)), [0.25, 0.25, 0.75, 0.75], "centred, full height");
        assert_eq!(crop_picture(r, b, 1.0, (0.0, 1.0)), [0.0, 0.25, 0.5, 0.75], "left end; nothing left over down");
        assert_eq!(crop_picture(r, b, 2.0, (1.0, 1.0)), [0.75, 0.5, 1.0, 0.75], "twice closer, bottom right corner");
    }

    #[test]
    fn frame_notes_round_trip() {
        let c = parse_frame(r#"{"source":{"kind":"file","name":"frame-1.gif"},"fit":"contain","shape":"wide"}"#);
        assert_eq!(c.source, Some(("file".into(), "frame-1.gif".into())));
        assert!(c.fit == "contain" && (c.ratio - 16.0 / 9.0).abs() < 1e-6);
        assert_eq!(parse_frame(&frame_json(&c, "wide")), c);
        assert_eq!(parse_frame("{bad"), FrameConfig::default());
        let fill = FrameConfig { fit: "fill", zoom: 2.5, at: (0.25, 1.0), ..c };
        assert_eq!(parse_frame(&frame_json(&fill, "wide")), fill);
        assert_eq!(parse_frame(r#"{"fit":"fill","zoom":99,"x":-3}"#), FrameConfig { fit: "fill", zoom: MAX_ZOOM, at: (0.0, 0.5), ..FrameConfig::default() });
        assert_eq!(parse_frame(r#"{"fit":"cover"}"#).fit, "cover", "frames saved by an older version look the same");
        assert_eq!(parse_frame(r#"{"source":null,"ratio":40}"#).ratio, FRAME_MAX_RATIO);
    }
}
