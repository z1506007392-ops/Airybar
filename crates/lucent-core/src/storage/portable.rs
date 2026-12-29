//! Portable layout and configuration export/import (`schema_version = 1`).
//!
//! Serializes all dock settings, per-monitor settings and widget layouts, pinned taskbar/Start apps,
//! Start folders/ordering, pinned widgets into a single versioned JSON bundle.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::db::Db;
use super::settings::Settings;

/// Current portable JSON schema version supported by this build.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortableBundle {
    pub schema_version: u32,
    pub exported_at: String,
    pub app_version: String,
    pub settings: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_settings: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub screen_layouts: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned_apps: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_pins: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_folders: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_order: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned_widgets: Option<Value>,
}

/// Summary returned after an atomic import completes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub backup_path: Option<PathBuf>,
    pub skipped_missing_paths: Vec<String>,
    pub applied_keys: usize,
}

fn parse_kv_json(db: &Db, key: &str) -> Result<Option<Value>, String> {
    let Some(raw) = db.kv_get(key) else {
        return Ok(None);
    };
    if raw.trim().is_empty() {
        return Ok(None);
    }
    serde_json::from_str(&raw).map(Some).map_err(|e| format!("invalid stored json for '{key}': {e}"))
}

/// Collects a full portable configuration bundle from `db`.
pub fn export_bundle(db: &Db) -> Result<PortableBundle, String> {
    // Load typed Settings first so defaults fill cleanly when `settings` has not been written yet.
    let settings = match parse_kv_json(db, "settings")? {
        Some(v) => v,
        None => serde_json::to_value(Settings::default()).map_err(|e| e.to_string())?,
    };
    // Collect per-monitor layout overrides (`layout:<monitor>`).
    let mut screen_layouts = BTreeMap::new();
    for (k, raw) in db.kv_prefix("layout:") {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            screen_layouts.insert(k, val);
        }
    }
    let start_folders = db.get_note("start-folders");
    let start_order = db.get_note("start-order");
    Ok(PortableBundle {
        schema_version: SCHEMA_VERSION,
        exported_at: chrono::Utc::now().to_rfc3339(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        settings,
        screen_settings: Some(parse_kv_json(db, "screen_settings")?.unwrap_or_else(|| Value::Object(Default::default()))),
        layout: parse_kv_json(db, "layout")?,
        screen_layouts,
        pinned_apps: parse_kv_json(db, "pinned_apps")?,
        start_pins: parse_kv_json(db, "start_pins")?,
        start_folders: (!start_folders.is_empty()).then_some(start_folders),
        start_order: (!start_order.is_empty()).then_some(start_order),
        // Explicit empty states (here and for the screens) clear an older setup. Omitted fields in partial
        // bundles from older versions still leave their destination unchanged.
        pinned_widgets: Some(parse_kv_json(db, "pinned_widgets")?.unwrap_or_else(|| Value::Array(Vec::new()))),
    })
}

/// Serializes and writes the current dock setup to `path` as formatted JSON.
pub fn export_to_file(db: &Db, path: &Path) -> Result<PortableBundle, String> {
    let bundle = export_bundle(db)?;
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let json = serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| format!("could not write '{}': {e}", path.display()))?;
    Ok(bundle)
}

/// Validates schema version and structural integrity before any database mutation happens.
pub fn validate_bundle(bundle: &PortableBundle) -> Result<(), String> {
    if bundle.schema_version != SCHEMA_VERSION {
        return Err(format!("unsupported layout schema_version {} (expected {})", bundle.schema_version, SCHEMA_VERSION));
    }
    if !bundle.settings.is_object() {
        return Err("bundle 'settings' must be a JSON object".into());
    }
    // Verify typed settings deserialization succeeds so invalid fields fail early.
    serde_json::from_value::<Settings>(bundle.settings.clone()).map_err(|e| format!("invalid settings object: {e}"))?;
    if let Some(screen_settings) = &bundle.screen_settings
        && !screen_settings.is_object()
    {
        return Err("bundle 'screen_settings' must be a JSON object".into());
    }
    for (name, val) in [("layout", &bundle.layout), ("pinned_apps", &bundle.pinned_apps), ("start_pins", &bundle.start_pins), ("pinned_widgets", &bundle.pinned_widgets)] {
        if let Some(v) = val
            && !v.is_array()
        {
            return Err(format!("bundle '{name}' must be a JSON array"));
        }
    }
    if let Some(folders) = &bundle.start_folders {
        clean_folders(folders, &mut Vec::new())?;
    }
    Ok(())
}

// `steam://…`, `https://…`: a link some app opens, not a file. A one-letter scheme is a drive (`c://x`).
fn is_link(target: &str) -> bool {
    target.split_once("://").is_some_and(|(s, _)| s.len() > 1 && !s.eq_ignore_ascii_case("file") && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')))
}

// Distinguish concrete Windows filesystem targets from shell/UWP/URI identifiers before checking `exists()`.
fn is_filesystem_path(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    if lower.starts_with("shell:") || lower.starts_with("ms-") || is_link(target) {
        return false;
    }
    target.contains('\\') || target.contains('/') || matches!(target.as_bytes(), [b'A'..=b'Z' | b'a'..=b'z', b':', ..])
}

// On another computer (`\\server\share`, `file://server/…`). Such a path from someone else's file is dropped without a
// look: only asking if it exists would sign in to that server. `\\?\`, `\\.\` and `\??\` can lead there too, so nothing that
// starts with a `\` is taken (Airybar itself writes none).
fn is_network_path(path: &str) -> bool {
    let p = path.trim().trim_start_matches('"').trim_start().replace('/', "\\").to_ascii_lowercase();
    // An icon stored whole, in letters that may well hold « // ».
    if p.starts_with("data:") {
        return false;
    }
    // `res:<name>|<file>`, an icon inside a program: only from a drive (`apps_enum::resource_icon_key` makes no other).
    if let Some(res) = p.strip_prefix("res:") {
        return !res.split_once('|').is_some_and(|(_, file)| matches!(file.as_bytes(), [b'a'..=b'z', b':', b'\\', ..]));
    }
    // A real link has no `\\` of its own, in any mix of slashes; `//` it may have, further on (`https://a/https://b`).
    let link = is_link(path) && path.split_once("://").is_some_and(|(_, rest)| !rest.starts_with("//") && ![r"\\", r"\/", r"/\"].iter().any(|s| rest.contains(s)));
    let drive = matches!(p.as_bytes(), [b'a'..=b'z', b':', ..]);
    // A place inside Windows' own Network folder, by its name or its two ids.
    let network = ["networkplacesfolder\\", "{208d2c60-3aea-1069-a2d7-08002b30309d}\\", "{f02c1a0d-be21-4350-88b0-7367fc96ef3c}\\"].iter().any(|n| p.contains(n));
    p.starts_with('\\') || p.starts_with("file:") || network || (p.contains("\\\\") && !link && !drive)
}

// An icon is read as soon as it shows, without a click. Next to files, only keys Airybar makes itself and the links whose
// icon is the program that opens them; Windows would look up anything else (`http:`, `search-ms:`…) wherever it leads.
fn icon_is_known(icon: &str) -> bool {
    const KEYS: [&str; 13] = ["data", "res", "lucide", "brand", "media", "metric", "devices", "picker", "stone", "hwnd", "shell", "steam", "ms-settings"];
    let drive = |p: &str| matches!(p.as_bytes(), [b'A'..=b'Z' | b'a'..=b'z', b':', ..]);
    if let Some(picture) = icon.strip_prefix("file:") {
        return drive(picture);
    }
    // No `:`: an app id. Nothing before it: `::{…}`, a place in Windows.
    drive(icon) || icon.split_once(':').is_none_or(|(s, _)| s.is_empty() || KEYS.contains(&s))
}

// On this PC.
fn usable(path: &str) -> bool {
    !is_network_path(path) && Path::new(path).exists()
}

fn text<'a>(item: &'a Value, key: &str) -> Option<&'a str> {
    item.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

// Filters array pin entries (`pinned_apps` / `start_pins`, the apps of a Start folder) that cannot be opened on this PC. What a click opens is judged
// (`target` of a dock pin, `path` of a Start pin, `exe` in older files); every path is checked for another computer, since
// the icon is read from one of them.
fn filter_missing_pin_paths(val: &mut Value, skipped: &mut Vec<String>) {
    let Some(arr) = val.as_array_mut() else {
        return;
    };
    arr.retain_mut(|item| {
        // A pin written as a plain list would be read all the same, with paths nobody looked at.
        if !item.is_object() {
            return false;
        }
        // An icon key may be a picture file behind `file:`; a pin's own paths are plain.
        let paths = ["target", "path", "exe"].iter().filter_map(|k| text(item, k));
        let icons = ["iconKey", "icon"].iter().filter_map(|k| text(item, k)).map(|p| p.strip_prefix("file:").unwrap_or(p));
        if let Some(p) = paths.chain(icons).find(|p| is_network_path(p)) {
            skipped.push(p.to_string());
            return false;
        }
        let opens = ["target", "path", "exe"].iter().find_map(|k| text(item, k));
        if let Some(p) = opens
            && is_filesystem_path(p)
            && !usable(p)
        {
            skipped.push(p.to_string());
            return false;
        }
        // It opens, but the program behind it sits elsewhere here: found again when it runs.
        if text(item, "exe").is_some_and(|p| is_filesystem_path(p) && !usable(p))
            && let Some(o) = item.as_object_mut()
        {
            o.insert("exe".into(), Value::Null);
        }
        for k in ["iconKey", "icon"] {
            if text(item, k).is_some_and(|i| !icon_is_known(i)) {
                item[k] = "lucide:globe".into();
            }
        }
        true
    });
}

// The Start folders (a JSON list kept as text) with their apps filtered like the pins.
fn clean_folders(raw: &str, skipped: &mut Vec<String>) -> Result<String, String> {
    let mut folders: Vec<Value> = serde_json::from_str(raw).map_err(|e| format!("bundle 'start_folders' must hold a JSON list: {e}"))?;
    folders.retain(Value::is_object);
    for apps in folders.iter_mut().filter_map(|f| f.get_mut("apps")) {
        filter_missing_pin_paths(apps, skipped);
    }
    serde_json::to_string(&folders).map_err(|e| e.to_string())
}

// Takes a Start button picture that is a path away, when it leads to another computer or to nothing.
fn clear_missing_picture(settings: &mut Value, skipped: &mut Vec<String>) {
    if let Some(obj) = settings.as_object_mut()
        && let Some(img) = obj.get("startButtonImagePath").and_then(Value::as_str).map(str::to_string)
        && is_filesystem_path(&img)
        && !usable(&img)
    {
        skipped.push(img);
        obj.remove("startButtonImagePath");
    }
}

/// Validates `bundle`, creates an automatic backup if `backup_dir` is provided, sanitizes missing paths,
/// and applies all entries atomically to `db`.
pub fn import_bundle(db: &Db, bundle: &PortableBundle, backup_dir: Option<&Path>) -> Result<ImportReport, String> {
    validate_bundle(bundle)?;

    // Snapshot the active database before mutating any state so the user can always roll back.
    let backup_path = if let Some(dir) = backup_dir {
        let dst = dir.join(format!("lucent.db.backup-{}", chrono::Utc::now().timestamp()));
        db.backup_to(&dst).map_err(|e| format!("failed to create pre-import database backup: {e}"))?;
        Some(dst)
    } else {
        None
    };

    let mut clean = bundle.clone();
    let mut skipped_missing_paths = Vec::new();

    // Clear missing custom Start button image paths instead of keeping broken paths from another machine.
    clear_missing_picture(&mut clean.settings, &mut skipped_missing_paths);
    for look in clean.screen_settings.as_mut().and_then(Value::as_object_mut).into_iter().flat_map(|m| m.values_mut()) {
        clear_missing_picture(look, &mut skipped_missing_paths);
    }
    if let Some(pins) = clean.pinned_apps.as_mut() {
        filter_missing_pin_paths(pins, &mut skipped_missing_paths);
    }
    if let Some(start_pins) = clean.start_pins.as_mut() {
        filter_missing_pin_paths(start_pins, &mut skipped_missing_paths);
    }
    if let Some(folders) = clean.start_folders.as_mut() {
        *folders = clean_folders(folders, &mut skipped_missing_paths)?;
    }

    // Collect every kv entry into one atomic SQLite transaction.
    let mut owned_kv: Vec<(String, String)> = Vec::new();
    owned_kv.push(("settings".into(), serde_json::to_string(&clean.settings).map_err(|e| e.to_string())?));
    if let Some(v) = &clean.screen_settings {
        owned_kv.push(("screen_settings".into(), serde_json::to_string(v).map_err(|e| e.to_string())?));
    }
    if let Some(v) = &clean.layout {
        owned_kv.push(("layout".into(), serde_json::to_string(v).map_err(|e| e.to_string())?));
    }
    for (k, v) in &clean.screen_layouts {
        if k.starts_with("layout:") {
            owned_kv.push((k.clone(), serde_json::to_string(v).map_err(|e| e.to_string())?));
        }
    }
    if let Some(v) = &clean.pinned_apps {
        owned_kv.push(("pinned_apps".into(), serde_json::to_string(v).map_err(|e| e.to_string())?));
    }
    if let Some(v) = &clean.start_pins {
        owned_kv.push(("start_pins".into(), serde_json::to_string(v).map_err(|e| e.to_string())?));
    }
    if let Some(v) = &clean.pinned_widgets {
        owned_kv.push(("pinned_widgets".into(), serde_json::to_string(v).map_err(|e| e.to_string())?));
    }

    let kv_refs: Vec<(&str, String)> = owned_kv.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    let mut notes = Vec::new();
    if let Some(folders) = clean.start_folders.as_deref() {
        notes.push(("start-folders", folders));
    }
    if let Some(order) = clean.start_order.as_deref() {
        notes.push(("start-order", order));
    }
    // A file that knows the screens replaces all of their layouts: one left from before would show on its screen.
    let screens = clean.screen_settings.is_some() || !clean.screen_layouts.is_empty();
    let old: Vec<String> = if screens { db.kv_prefix("layout:").into_iter().map(|(k, _)| k).filter(|k| !clean.screen_layouts.contains_key(k)).collect() } else { Vec::new() };
    db.write_setup(&kv_refs, &notes, &old.iter().map(String::as_str).collect::<Vec<_>>()).map_err(|e| format!("failed to write imported bundle: {e}"))?;
    let applied_keys = kv_refs.len() + notes.len();

    Ok(ImportReport { backup_path, skipped_missing_paths, applied_keys })
}

/// Parses and validates a `.json` portable bundle from `path` and imports it into `db`.
pub fn import_from_file(db: &Db, path: &Path, backup_dir: Option<&Path>) -> Result<ImportReport, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("could not read '{}': {e}", path.display()))?;
    let bundle: PortableBundle = serde_json::from_str(&raw).map_err(|e| format!("invalid portable JSON: {e}"))?;
    import_bundle(db, &bundle, backup_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_creates_backup_and_filters_missing_paths() {
        let root = std::env::temp_dir().join(format!("lucent-portable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let existing_exe = std::env::current_exe().unwrap();
        let src_db = Db::open_file(&root.join("src.db")).unwrap();
        let s = Settings { theme: "aurora".into(), ..Settings::default() };
        src_db.kv_set("settings", &serde_json::to_string(&s).unwrap()).unwrap();
        src_db.kv_set("layout", r#"[{"widget":"clock","instance":"clock-1"}]"#).unwrap();
        src_db.kv_set("layout:DISPLAY1", r#"[{"widget":"weather","instance":"w-1"}]"#).unwrap();
        src_db.save_note("start-folders", r#"[{"name":"Dev","apps":[]}]"#).unwrap();
        src_db.kv_set(
            "pinned_apps",
            &serde_json::json!([
                { "exe": existing_exe.to_string_lossy(), "name": "Existing" },
                { "exe": r"C:\NoSuchDir\MissingApp.exe", "name": "Missing" },
                { "exe": r"\\192.0.2.1\share\tool.exe", "name": "Network" },
                { "exe": "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "name": "UWP" }
            ])
            .to_string(),
        )
        .unwrap();

        let export_path = root.join("dock-backup.json");
        let exported = export_to_file(&src_db, &export_path).unwrap();
        assert_eq!(exported.schema_version, SCHEMA_VERSION);
        assert!(exported.screen_layouts.contains_key("layout:DISPLAY1"));

        let dst_dir = root.join("dst");
        std::fs::create_dir_all(&dst_dir).unwrap();
        let dst_db = Db::open_file(&dst_dir.join("lucent.db")).unwrap();
        dst_db.kv_set("settings", r#"{"theme":"old-theme"}"#).unwrap();

        let report = import_from_file(&dst_db, &export_path, Some(&dst_dir)).unwrap();
        assert!(report.backup_path.as_ref().is_some_and(|p| p.exists() && p.file_name().unwrap().to_string_lossy().starts_with("lucent.db.backup-")));
        assert_eq!(report.skipped_missing_paths, vec![r"C:\NoSuchDir\MissingApp.exe", r"\\192.0.2.1\share\tool.exe"]);
        assert_eq!(Settings::load(&dst_db).theme, "aurora");
        assert_eq!(
            serde_json::from_str::<Value>(&dst_db.kv_get("layout:DISPLAY1").unwrap()).unwrap(),
            serde_json::json!([{"widget": "weather", "instance": "w-1"}])
        );
        assert_eq!(serde_json::from_str::<Value>(&dst_db.get_note("start-folders")).unwrap(), serde_json::json!([{"name": "Dev", "apps": []}]));

        let pins: Value = serde_json::from_str(&dst_db.kv_get("pinned_apps").unwrap()).unwrap();
        assert_eq!(pins.as_array().unwrap().len(), 2, "existing exe and UWP app stay pinned while missing path is skipped");

        drop(src_db);
        drop(dst_db);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pins_are_judged_by_what_they_open_and_never_reach_another_computer() {
        let here = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        let mut pins = serde_json::json!([
            // Opens a file that is gone, though its program is here.
            { "target": r"C:\NoSuchDir\gone.lnk", "exe": here, "name": "Gone" },
            // Opens, with a program that sits elsewhere on this PC.
            { "target": here, "exe": r"C:\NoSuchDir\old.exe", "name": "Moved" },
            // The path to another computer hides behind a good one, in every spelling.
            { "target": r"\\192.0.2.1\s\a.lnk", "exe": here, "name": "Target" },
            { "path": here, "iconKey": "//192.0.2.1/s/a.ico", "name": "Icon" },
            { "path": here, "iconKey": r"file:\\192.0.2.1\s\b.ico", "name": "Picture" },
            { "path": here, "exe": "file://192.0.2.1/s/c.exe", "name": "Link" },
            { "target": here, "exe": r"\\?\UNC\192.0.2.1\s\d.exe", "name": "Long" },
            // An icon inside a program of another computer, dressed up as a link.
            { "path": here, "iconKey": r"res://x|\\192.0.2.1\s\e.dll", "name": "Resource" },
            { "path": here, "iconKey": "res://x|//192.0.2.1/s/f.dll", "name": "Resource 2" },
            { "path": here, "iconKey": r"file:res:#1|\\192.0.2.1\s\g.dll", "name": "Resource 3" },
            { "path": r"any://\\192.0.2.1\s\h.exe", "name": "Scheme" },
            { "path": r"any:///\192.0.2.1/s/h.exe", "name": "Scheme 2" },
            { "path": r"any://\/192.0.2.1/s/h.exe", "name": "Scheme 3" },
            // Windows' own Network folder, and a path as the kernel spells it.
            { "path": here, "iconKey": r"::{208D2C60-3AEA-1069-A2D7-08002B30309D}\\\192.0.2.1\s\j.ico", "name": "Place" },
            { "path": here, "iconKey": r"shell:::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\192.0.2.1\s\k.ico", "name": "Place 2" },
            { "path": here, "iconKey": r"shell:NetworkPlacesFolder\192.0.2.1", "name": "Place 3" },
            { "path": here, "iconKey": r"file:\??\UNC\192.0.2.1\s\l.ico", "name": "Kernel" },
            { "path": here, "iconKey": r"res:#1|::\\192.0.2.1\s\m.dll", "name": "Resource 4" },
            // The same pin without its names.
            [here, "List", r"\\192.0.2.1\s\i.ico", null],
            { "path": here, "iconKey": format!("res:#1|{here}"), "name": "Own icon" },
            { "target": "steam://rungameid/570", "iconKey": "data:image/png;base64,AA//BB==", "name": "Game" },
            { "target": "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "iconKey": "lucide:folder", "name": "UWP" },
            { "target": "https://example.com/a/https://example.org", "iconKey": "https://example.com", "name": "Web" },
            { "target": "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "iconKey": "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "name": "This PC" },
            { "target": here, "iconKey": "search-ms:crumb=location:%5C%5C192.0.2.1", "name": "Search" },
            { "target": here, "iconKey": "file:http://192.0.2.1/n.ico", "name": "Picture 2" },
            { "target": here, "iconKey": format!("file:{here}"), "name": "Own picture" }
        ]);
        let mut skipped = Vec::new();
        filter_missing_pin_paths(&mut pins, &mut skipped);
        let kept: Vec<&str> = pins.as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
        assert_eq!(kept, ["Moved", "Own icon", "Game", "UWP", "Web", "This PC", "Search", "Picture 2", "Own picture"]);
        // Kept, with a picture that asks nobody.
        let icons: Vec<&str> = pins.as_array().unwrap().iter().skip(4).map(|p| p["iconKey"].as_str().unwrap()).collect();
        assert_eq!(icons, ["lucide:globe", "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "lucide:globe", "lucide:globe", format!("file:{here}").as_str()]);
        assert!(pins[0]["exe"].is_null());
        assert_eq!(skipped.len(), 17);

        let mut look = serde_json::json!({ "startButtonImagePath": r"\\192.0.2.1\s\x.png" });
        clear_missing_picture(&mut look, &mut skipped);
        assert!(look.get("startButtonImagePath").is_none());
    }

    #[test]
    fn start_folders_are_filtered_like_the_pins() {
        let here = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        let away = r"\\192.0.2.1\s\a.ico";
        let folders = serde_json::json!([
            { "name": "Mixed", "id": 7, "apps": [
                { "name": "Here", "target": here, "icon": here },
                { "name": "Icon", "target": here, "icon": away },
                { "name": "Target", "target": away, "icon": here },
                ["List", here, away]
            ] },
            ["List", [{ "name": "Icon", "target": here, "icon": away }], 8]
        ]);
        let db = Db::open_file(Path::new(":memory:")).unwrap();
        let mut bundle = export_bundle(&db).unwrap();
        bundle.start_folders = Some(folders.to_string());
        let report = import_bundle(&db, &bundle, None).unwrap();
        assert_eq!(report.skipped_missing_paths, [away, away]);
        let kept: Value = serde_json::from_str(&db.get_note("start-folders")).unwrap();
        assert_eq!(kept, serde_json::json!([{ "name": "Mixed", "id": 7, "apps": [{ "name": "Here", "target": here, "icon": here }] }]));

        bundle.start_folders = Some("not a list".into());
        assert!(import_bundle(&db, &bundle, None).is_err());
    }

    #[test]
    fn import_leaves_no_layout_of_a_screen_behind() {
        let db = Db::open_file(Path::new(":memory:")).unwrap();
        let src = Db::open_file(Path::new(":memory:")).unwrap();
        src.kv_set("layout:D1", "[1]").unwrap();
        db.kv_set("layout:D1", "[8]").unwrap();
        db.kv_set("layout:D2", "[9]").unwrap();
        let mut old = export_bundle(&Db::open_file(Path::new(":memory:")).unwrap()).unwrap();
        // Written by a version that left out what is not set: nothing is known about the screens.
        old.screen_settings = None;
        import_bundle(&db, &old, None).unwrap();
        assert_eq!(db.kv_get("layout:D2").as_deref(), Some("[9]"));
        import_bundle(&db, &export_bundle(&src).unwrap(), None).unwrap();
        assert_eq!((db.kv_get("layout:D1").as_deref(), db.kv_get("layout:D2")), (Some("[1]"), None));
    }

    #[test]
    fn import_replaces_detached_widgets_even_when_the_new_setup_is_empty() {
        let src = Db::open_file(Path::new(":memory:")).unwrap();
        let dst = Db::open_file(Path::new(":memory:")).unwrap();
        dst.kv_set("pinned_widgets", r#"[{"x":12}]"#).unwrap();
        let empty = export_bundle(&src).unwrap();
        src.kv_set("pinned_widgets", r#"[{"x":34}]"#).unwrap();
        import_bundle(&dst, &export_bundle(&src).unwrap(), None).unwrap();
        assert_eq!(dst.kv_get("pinned_widgets"), src.kv_get("pinned_widgets"));
        import_bundle(&dst, &empty, None).unwrap();
        assert_eq!(dst.kv_get("pinned_widgets").as_deref(), Some("[]"));
    }

    #[test]
    fn rejects_unsupported_schema_version_without_touching_db() {
        let root = std::env::temp_dir().join(format!("lucent-portable-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let db = Db::open_file(&root.join("lucent.db")).unwrap();
        db.kv_set("layout", r#"[{"widget":"clock"}]"#).unwrap();

        let bad_file = root.join("bad.json");
        std::fs::write(&bad_file, r#"{"schema_version":99,"exported_at":"2026-01-01T00:00:00Z","app_version":"3.0.16","settings":{}}"#).unwrap();
        assert!(import_from_file(&db, &bad_file, None).is_err());
        assert_eq!(db.kv_get("layout").as_deref(), Some(r#"[{"widget":"clock"}]"#));

        drop(db);
        let _ = std::fs::remove_dir_all(&root);
    }
}
