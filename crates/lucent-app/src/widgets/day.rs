//! « Lever et coucher du soleil » (DayWidgets.tsx). The sun times are computed on this PC from the weather location
//! (`Need::Sun`, no network). The sun's arc never mirrors right to left.

use chrono::{Local, TimeZone};
use lucent_render::Quad;
use serde_json::Value;

use super::data::{num, text};
use super::ui::{AMBER, Ui, glyph};
use super::{Cx, DockWidget, Need, Span, brand, format};
use crate::ui::paint::Align;

pub fn make(id: &str) -> Option<Box<dyn DockWidget>> {
    Some(match id {
        "sun" => Box::new(Sun),
        _ => return None,
    })
}

const HOUR: i64 = 3_600_000;

struct Sun;

/// One day of `SunTimes`: (sunrise, sunset) ms, or the polar state.
fn sun_day(v: &Value) -> Result<(i64, i64), &str> {
    match text(v, "polar") {
        "" => Ok((num(v, "sunrise").unwrap_or(0.0) as i64, num(v, "sunset").unwrap_or(0.0) as i64)),
        p => Err(p),
    }
}

impl DockWidget for Sun {
    fn tile(&mut self, ui: &mut Ui, r: [f32; 4], span: Span) {
        let cx = ui.cx;
        ui.card(r, false);
        let sun = cx.data.get("sun");
        let (text_c, muted) = (cx.theme.text, cx.theme.muted);
        let cy = r[1] + r[3] / 2.0;
        let (font, small) = (cx.size.font, cx.size.small);
        let iw = r[2] - 20.0;
        if sun.is_null() {
            ui.label(cx.t("common.loading"), font, 400, ui.at(r, 10.0, iw), iw, cy, Align::Start, muted);
            return;
        }
        let tf = &cx.settings.time_format;
        let (rise, set) = match sun_day(&sun["today"]) {
            Ok(t) => t,
            Err(p) => {
                let day = p == "day";
                let g = if day { glyph::SUN } else { glyph::MOON };
                let label = if day { cx.t("sun.polarDay") } else { cx.t("sun.polarNight") };
                if span == Span::One {
                    ui.glyph(g, 17.0, r[0] + r[2] / 2.0, cy, AMBER);
                } else {
                    ui.glyph(g, 17.0, ui.at(r, 10.0, 17.0) + 8.5, cy, AMBER);
                    ui.label(label, font, 600, ui.at(r, 35.0, iw - 25.0), iw - 25.0, cy, Align::Start, text_c);
                }
                return;
            }
        };
        let now = cx.now.timestamp_millis();
        let daytime = now >= rise && now < set;
        let next_at = if now < rise {
            rise
        } else if daytime {
            set
        } else {
            sun_day(&sun["tomorrow"]).ok().and_then(|t| (t.0 > 0).then_some(t.0)).unwrap_or(rise + 24 * HOUR)
        };
        let at = |ms: i64| Local.timestamp_millis_opt(ms).single().map(|t| format::time(cx.lang, tf, &t)).unwrap_or_default();
        // shortcut: sunrise and sunset share the Fluent sunrise glyph (no sunset glyph checked in the font yet).
        let g = glyph::SUNRISE;
        if span == Span::One {
            ui.glyph(g, 15.0, r[0] + r[2] / 2.0, cy - crate::widgets::ls(8.0), AMBER);
            ui.label_ltr(&at(next_at), small, 600, r[0], r[2], cy + crate::widgets::ls(8.0), Align::Center, text_c);
            return;
        }
        let label = if daytime { cx.t("sun.sunset") } else { cx.t("sun.sunrise") };
        let countdown = format::countdown(cx.lang, (next_at - now) as f64 / 60_000.0, false);
        let daylight = cx.tf("sun.daylight", &[("d", &format::duration(cx.lang, (set - rise) as f64 / 1000.0))]);

        // The arc, 44 x 24: horizon, dotted day path, the part the sun has run in amber.
        let ax = ui.at(r, 10.0, 44.0);
        let (c, rad) = ((ax + 22.0, cy + crate::widgets::ls(8.0)), 17.0);
        ui.quad(Quad::new(ax + 1.0, c.1 - 0.5, 42.0, 1.0, cx.theme.faint));
        let track = cx.theme.track;
        let mut a = -90.0;
        while a < 90.0 {
            brand::arc(ui, c, rad, a, (a + 7.0).min(90.0), 1.6, track);
            a += 15.0;
        }
        if daytime {
            let p = (now - rise) as f32 / (set - rise).max(1) as f32;
            let end = -90.0 + 180.0 * p;
            brand::arc(ui, c, rad, -90.0, end, 1.8, AMBER);
            let e = end.to_radians();
            let (sx, sy) = (c.0 + rad * e.sin(), c.1 - rad * e.cos());
            ui.quad(Quad::new(sx - 3.6, sy - 3.6, 7.2, 7.2, AMBER).radius(3.6));
        }
        let x = 10.0 + 44.0 + 8.0;
        let w = r[2] - x - 10.0;
        ui.glyph(g, 12.0, ui.at(r, x, 12.0) + 6.0, cy - crate::widgets::ls(7.0), AMBER);
        ui.label(&format!("{label} {}", at(next_at)), font, 600, ui.at(r, x + 16.0, w - 16.0), w - 16.0, cy - crate::widgets::ls(7.0), Align::Start, text_c);
        let sub = if span == Span::Three { format!("{countdown} · {daylight}") } else { countdown };
        ui.label(&sub, small, 400, ui.at(r, x, w), w, cy + crate::widgets::ls(8.0), Align::Start, muted);
    }

    fn needs(&self, _open: bool) -> Vec<Need> {
        vec![Need::Sun]
    }

    fn tick(&self, cx: &Cx, _open: bool) -> Option<f32> {
        // The arc moves and the countdown counts down by the minute.
        Some(super::clock::to_next_minute(cx))
    }
}
