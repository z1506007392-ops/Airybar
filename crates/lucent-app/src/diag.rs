//! The GPU adapters in use, for Settings › Advanced.

use parking_lot::Mutex;
use serde_json::{Value, json};

/// Each wgpu adapter in use, noted when its device is made.
static GPUS: Mutex<Vec<Value>> = Mutex::new(Vec::new());

pub fn note_gpu(name: &str, backend: &str, kind: &str, driver: &str, driver_info: &str) {
    let mut g = GPUS.lock();
    if !g.iter().any(|v| v["name"] == name) {
        g.push(json!({ "name": name, "backend": backend, "type": kind, "driver": driver, "driverInfo": driver_info }));
    }
}

/// The adapters in use, « name (type) »; « — » before the first device.
pub fn gpu_line() -> String {
    let g = GPUS.lock();
    if g.is_empty() { return "—".into(); }
    g.iter().map(|v| format!("{} ({})", v["name"].as_str().unwrap_or_default(), v["type"].as_str().unwrap_or("?"))).collect::<Vec<_>>().join(", ")
}
