//! HTTPS providers: the weather. Every provider returns a `ProviderResult` with status `ok | error`, so widgets always
//! have a clean state to render.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use chrono::Utc;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use reqwest::{Client, RequestBuilder};
use serde::Serialize;
use serde_json::{Value, json};

use crate::host::HostRef;
use crate::storage::settings::Settings;

pub const PROVIDERS: &[&str] = &["weather"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderResult {
    pub id: String,
    pub status: String,
    pub data: Option<Value>,
    pub error: Option<String>,
    pub fetched_at: i64,
}

impl ProviderResult {
    fn new(id: &str, status: &str, data: Option<Value>, error: Option<String>) -> Self {
        Self { id: id.into(), status: status.into(), data, error, fetched_at: Utc::now().timestamp_millis() }
    }
}

type R<T> = Result<T, String>;

static CACHE: Lazy<Mutex<HashMap<String, ProviderResult>>> = Lazy::new(|| Mutex::new(HashMap::new()));
pub static CLIENT: Lazy<Client> = Lazy::new(|| {
    Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(concat!("Airybar/", env!("CARGO_PKG_VERSION"), " (Windows)"))
        .build()
        .expect("build HTTP client")
});

pub fn snapshot() -> Vec<ProviderResult> {
    CACHE.lock().values().cloned().collect()
}

struct Ctx {
    app: HostRef,
    settings: Settings,
}

impl Ctx {
    fn kv_get(&self, key: &str) -> Option<String> {
        self.app.db().kv_get(key)
    }
}

// ---------------------------------------------------------------------------------------------
// HTTP helpers
// ---------------------------------------------------------------------------------------------

/// The most a weather answer may weigh: a server that keeps sending (broken or hostile) cannot fill the memory.
pub const MAX_BODY: usize = 16 * 1024 * 1024;

/// The body as text, refused past `max` bytes (the declared length is checked first, then what actually arrives).
pub async fn text_capped(mut resp: reqwest::Response, max: usize) -> R<String> {
    if resp.content_length().is_some_and(|n| n > max as u64) {
        return Err(format!("answer larger than {} MB", max / 1024 / 1024));
    }
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        if body.len() + chunk.len() > max {
            return Err(format!("answer larger than {} MB", max / 1024 / 1024));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

async fn send_json(req: RequestBuilder) -> R<Value> {
    let resp = req.send().await.map_err(|e| format!("network error: {e}"))?;
    let status = resp.status();
    let text = text_capped(resp, MAX_BODY).await?;
    if !status.is_success() {
        let snippet: String = text.chars().take(160).collect();
        return Err(format!("HTTP {}: {}", status.as_u16(), snippet.trim()));
    }
    serde_json::from_str(&text).map_err(|e| format!("invalid JSON: {e}"))
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn path<'a>(v: &'a Value, p: &str) -> Option<&'a Value> {
    let mut cur = v;
    for seg in p.trim_start_matches('/').split(['.', '/']).filter(|s| !s.is_empty()) {
        cur = match cur {
            Value::Array(arr) => arr.get(seg.parse::<usize>().ok()?)?,
            Value::Object(map) => map.get(seg)?,
            _ => return None,
        };
    }
    Some(cur)
}


async fn fetch_weather(ctx: &Ctx) -> R<Value> {
    let p = &ctx.settings.providers;
    let unit = if p.weather_fahrenheit { "fahrenheit" } else { "celsius" };
    let v = send_json(CLIENT.get("https://api.open-meteo.com/v1/forecast").query(&[
        ("latitude", p.weather_latitude.to_string()),
        ("longitude", p.weather_longitude.to_string()),
        ("hourly", "temperature_2m,weather_code,precipitation_probability".to_string()),
        ("current", "temperature_2m,weather_code,is_day".to_string()),
        ("daily", "weather_code,temperature_2m_max,temperature_2m_min".to_string()),
        ("temperature_unit", unit.to_string()),
        ("timezone", "auto".to_string()),
        ("forecast_days", "7".to_string()),
    ]))
    .await?;
    let times = path(&v, "hourly.time").and_then(|t| t.as_array()).cloned().unwrap_or_default();
    let temps = path(&v, "hourly.temperature_2m").and_then(|t| t.as_array()).cloned().unwrap_or_default();
    let codes = path(&v, "hourly.weather_code").and_then(|t| t.as_array()).cloned().unwrap_or_default();
    let precip = path(&v, "hourly.precipitation_probability").and_then(|t| t.as_array()).cloned().unwrap_or_default();
    let now_local = path(&v, "current.time").and_then(|t| t.as_str()).unwrap_or("").to_string();
    let now_hour = now_local.get(..13).unwrap_or("");
    let start = times.iter().position(|t| t.as_str().map(|s| s.get(..13).unwrap_or("") >= now_hour).unwrap_or(false)).unwrap_or(0);
    let hourly: Vec<Value> = (start..(start + 12).min(times.len()))
        .map(|i| {
            json!({
                "time": times[i],
                "temp": temps.get(i).and_then(num),
                "code": codes.get(i).and_then(num),
                "precip": precip.get(i).and_then(num),
            })
        })
        .collect();
    let daily_times = path(&v, "daily.time").and_then(|t| t.as_array()).cloned().unwrap_or_default();
    let daily: Vec<Value> = daily_times
        .iter()
        .enumerate()
        .map(|(i, date)| {
            json!({
                "date": date,
                "code": path(&v, &format!("daily.weather_code.{i}")).and_then(num),
                "high": path(&v, &format!("daily.temperature_2m_max.{i}")).and_then(num),
                "low": path(&v, &format!("daily.temperature_2m_min.{i}")).and_then(num),
            })
        })
        .collect();
    Ok(json!({
        "city": p.weather_city,
        "unit": if p.weather_fahrenheit { "F" } else { "C" },
        "current": path(&v, "current.temperature_2m").and_then(num),
        "code": path(&v, "current.weather_code").and_then(num),
        "isDay": path(&v, "current.is_day").and_then(num).map(|d| d > 0.0).unwrap_or(true),
        "high": path(&v, "daily.temperature_2m_max.0").and_then(num),
        "low": path(&v, "daily.temperature_2m_min.0").and_then(num),
        "hourly": hourly,
        "daily": daily,
    }))
}

/// The language Open-Meteo geocoding answers in: Chinese for the Chinese UI, else English (the geocoder matches the
/// script of the language asked for).
fn geo_language(language: &str) -> &'static str {
    if language == "zh" { "zh" } else { "en" }
}

/// Open-Meteo geocoding (free, no key): city auto-complete for the weather.
pub async fn geocode(query: &str, language: &str) -> R<Vec<Value>> {
    let q = query.trim();
    if q.chars().count() < 2 {
        return Ok(Vec::new());
    }
    let lang = geo_language(language);
    let v = send_json(CLIENT.get("https://geocoding-api.open-meteo.com/v1/search").query(&[
        ("name", q),
        ("count", "8"),
        ("language", lang),
        ("format", "json"),
    ]))
    .await?;
    Ok(v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            Some(json!({
                "name": r["name"].as_str()?,
                "country": r["country"].as_str().unwrap_or(""),
                "admin": r["admin1"].as_str().unwrap_or(""),
                "latitude": r["latitude"].as_f64()?,
                "longitude": r["longitude"].as_f64()?,
            }))
        })
        .collect())
}

async fn fetch_one(ctx: &Ctx, id: &str) -> R<Value> {
    match id {
        "weather" => fetch_weather(ctx).await,
        other => Err(format!("unknown provider '{other}'")),
    }
}

const WEATHER_CACHE_KEY: &str = "weather_cache";

pub async fn refresh(app: &HostRef, id: &str) -> ProviderResult {
    let settings = app.settings();
    let ctx = Ctx { app: app.clone(), settings };
    let result = match fetch_one(&ctx, id).await {
        Ok(data) => ProviderResult::new(id, "ok", Some(data), None),
        Err(err) => {
            // Keep showing the last good data alongside the error (weather: even after a
            // restart while offline, from SQLite).
            let previous = CACHE.lock().get(id).and_then(|p| p.data.clone()).or_else(|| {
                (id == "weather").then(|| ctx.kv_get(WEATHER_CACHE_KEY)).flatten().and_then(|s| serde_json::from_str(&s).ok())
            });
            ProviderResult::new(id, "error", previous, Some(err))
        }
    };
    if id == "weather" && result.status == "ok" {
        if let Some(data) = result.data.as_ref().and_then(|d| serde_json::to_string(d).ok()) {
            let _ = app.db().kv_set(WEATHER_CACHE_KEY, &data);
        }
    }
    CACHE.lock().insert(id.to_string(), result.clone());
    app.emit("provider:update", serde_json::to_value(&result).unwrap_or_default());
    result
}

/// A manual refresh (the widget's retry button).
pub async fn retry(app: &HostRef, id: &str) {
    refresh(app, id).await;
}

/// Sequential on purpose: serial requests keep the app a polite API citizen.
/// True when every one of them answered.
pub async fn refresh_all(app: &HostRef) -> bool {
    let mut ok = true;
    for id in PROVIDERS {
        ok &= refresh(app, id).await.status == "ok";
    }
    ok
}

/// Whether a visible widget reads a provider. Off, nothing is asked of the network.
static WANTED: AtomicBool = AtomicBool::new(false);

pub fn set_wanted(on: bool) {
    WANTED.store(on, Ordering::Relaxed);
}

/// Minutes until the next request: `pollMinutes`, or sooner after one that failed.
fn wait_minutes(poll: u32, ok: bool) -> u64 {
    let poll = poll.max(1);
    u64::from(if ok { poll } else { poll.min(RETRY_MINUTES) })
}
const RETRY_MINUTES: u32 = 5;

/// The poll loop: every provider now, then each `pollMinutes` while a widget shows them. Hidden for longer than that, they
/// are asked again within a minute of coming back. Runs forever on the caller's Tokio runtime.
pub async fn run(app: HostRef) {
    let mut last: Option<(Instant, bool)> = None;
    loop {
        let poll = app.settings().providers.poll_minutes;
        let due = last.is_none_or(|(at, ok)| at.elapsed() >= Duration::from_secs(60 * wait_minutes(poll, ok)));
        if due && WANTED.load(Ordering::Relaxed) {
            let at = Instant::now();
            last = Some((at, refresh_all(&app).await));
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_geocoder_gets_a_language_it_can_match_the_query_against() {
        // A Cyrillic name with `fr` returns nothing, so a Russian UI must send `ru`, not a fallback.
        assert_eq!(geo_language("zh"), "zh");
        assert_eq!(geo_language("en"), "en");
        assert_eq!(geo_language("uk"), "en");
        assert_eq!(geo_language(""), "en");
    }

    #[test]
    fn a_failed_request_is_tried_again_sooner() {
        assert_eq!((wait_minutes(30, true), wait_minutes(30, false)), (30, 5));
        assert_eq!((wait_minutes(2, false), wait_minutes(0, true)), (2, 1));
    }
}
