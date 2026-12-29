//! Profiles (« Travail », « Jeu », « Cours »…): whole dock setups saved under a name and switched in one click.
//! A profile is a copy of the stored pieces that make the dock: the settings, the widget layout, what a screen has of its
//! own, the dock pins, the Start menu pins and its folders / order. Kept in `kv.profiles` as `{ "active": name, "list": [Profile] }`.
//! Switching saves the current setup into the active profile first, so nothing changed since is lost.

use serde::{Deserialize, Serialize};

use super::db::Db;

/// The kv keys a profile copies.
pub const KV_KEYS: [&str; 4] = ["settings", "layout", "pinned_apps", "start_pins"];
/// Each screen's own bar look, and its own widgets (`layout:<screen>`): copied together.
const SCREENS: &str = "screen_settings";
const SCREEN_LAYOUT: &str = "layout:";
/// The notes a profile copies (Start menu folders and order).
pub const NOTE_KEYS: [&str; 2] = ["start-folders", "start-order"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    /// Raw stored text by key (kv keys and note ids); a key missing here is left as it is on switch.
    pub data: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Profiles {
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub list: Vec<Profile>,
}

impl Profiles {
    pub fn load(db: &Db) -> Profiles {
        db.kv_get("profiles").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default()
    }

    pub fn save(&self, db: &Db) -> Result<(), String> {
        let json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        db.kv_set("profiles", &json).map_err(|e| e.to_string())
    }

    pub fn names(&self) -> Vec<String> {
        self.list.iter().map(|p| p.name.clone()).collect()
    }

    /// `p` replaces the profile of the same name (case-insensitive), else joins the end.
    pub fn upsert(&mut self, p: Profile) {
        match self.list.iter_mut().find(|q| q.name.eq_ignore_ascii_case(&p.name)) {
            Some(q) => *q = p,
            None => self.list.push(p),
        }
    }

    pub fn remove(&mut self, name: &str) {
        self.list.retain(|p| !p.name.eq_ignore_ascii_case(name));
        if self.active.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(name)) {
            self.active = None;
        }
    }

    /// Renames `old` to `new` (trimmed, not blank, not taken by another profile). False when refused.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        let new = new.trim();
        if new.is_empty() || self.list.iter().any(|p| p.name.eq_ignore_ascii_case(new) && !p.name.eq_ignore_ascii_case(old)) {
            return false;
        }
        let Some(p) = self.list.iter_mut().find(|p| p.name.eq_ignore_ascii_case(old)) else { return false };
        p.name = new.to_string();
        if self.active.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(old)) {
            self.active = Some(new.to_string());
        }
        true
    }

    /// A free name `<base> N` (N from 1).
    pub fn free_name(&self, base: &str) -> String {
        (1..).map(|n| format!("{base} {n}")).find(|n| !self.list.iter().any(|p| p.name.eq_ignore_ascii_case(n))).unwrap_or_default()
    }
}

/// The current setup as a profile named `name`.
pub fn snapshot(db: &Db, name: &str) -> Profile {
    let mut data = std::collections::BTreeMap::new();
    for k in KV_KEYS {
        if let Some(v) = db.kv_get(k) {
            data.insert(k.to_string(), v);
        }
    }
    // Always there, so that a profile without a look or layout per screen clears those of another one.
    data.insert(SCREENS.to_string(), db.kv_get(SCREENS).unwrap_or_else(|| "{}".into()));
    data.extend(db.kv_prefix(SCREEN_LAYOUT));
    for k in NOTE_KEYS {
        data.insert(format!("note:{k}"), db.get_note(k));
    }
    Profile { name: name.to_string(), data }
}

/// Makes `name` the current setup (the caller then applies it live). What changed since the last switch is kept in the
/// profile being left. All of it is written in one go: after an error, nothing has changed. False: no such profile.
pub fn switch(db: &Db, name: &str) -> Result<bool, String> {
    let mut ps = Profiles::load(db);
    if let Some(a) = ps.active.clone() {
        ps.upsert(snapshot(db, &a));
    }
    // Looked up after that: a switch to the profile in use changes nothing.
    let Some(target) = ps.list.iter().find(|p| p.name == name).cloned() else { return Ok(false) };
    ps.active = Some(target.name.clone());
    let mut kv = vec![("profiles", serde_json::to_string(&ps).map_err(|e| e.to_string())?)];
    let mut notes = Vec::new();
    // Profiles saved before they had the screens' own setups leave those as they are.
    let screens = target.data.contains_key(SCREENS);
    for (k, v) in &target.data {
        match k.strip_prefix("note:") {
            Some(note) if NOTE_KEYS.contains(&note) => notes.push((note, v.as_str())),
            None if KV_KEYS.contains(&k.as_str()) || (screens && (k == SCREENS || k.starts_with(SCREEN_LAYOUT))) => kv.push((k.as_str(), v.clone())),
            // Unknown keys (a later version's) are skipped, never written blind.
            _ => {}
        }
    }
    let old: Vec<String> = if screens { db.kv_prefix(SCREEN_LAYOUT).into_iter().map(|(k, _)| k).filter(|k| !target.data.contains_key(k)).collect() } else { Vec::new() };
    db.write_setup(&kv, &notes, &old.iter().map(String::as_str).collect::<Vec<_>>()).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(n: &str) -> Profile {
        Profile { name: n.into(), data: Default::default() }
    }

    #[test]
    fn names_stay_unique_and_follow_renames() {
        let mut ps = Profiles::default();
        ps.upsert(p("Travail"));
        ps.upsert(p("travail"));
        assert_eq!(ps.list.len(), 1, "same name, any case, replaces");
        ps.upsert(p("Jeu"));
        ps.active = Some("Jeu".into());
        assert!(!ps.rename("Jeu", "TRAVAIL"), "taken");
        assert!(!ps.rename("Jeu", "  "), "blank");
        assert!(ps.rename("Jeu", "Gaming"));
        assert_eq!(ps.active.as_deref(), Some("Gaming"));
        assert_eq!(ps.free_name("Profil"), "Profil 1");
        ps.upsert(p("Profil 1"));
        assert_eq!(ps.free_name("Profil"), "Profil 2");
        ps.remove("gaming");
        assert_eq!(ps.names(), ["travail", "Profil 1"]);
        assert_eq!(ps.active, None);
    }

    /// A database with « A » (two screens with their own setup) in use and « B » (none) saved.
    fn two() -> Db {
        let db = Db::open_file(std::path::Path::new(":memory:")).unwrap();
        let mut ps = Profiles::default();
        for (k, v) in [("settings", "b"), ("layout", "[1]")] {
            db.kv_set(k, v).unwrap();
        }
        db.save_note("start-order", "order b").unwrap();
        ps.upsert(snapshot(&db, "B"));
        for (k, v) in [("settings", "a"), ("layout", "[2]"), ("screen_settings", r#"{"D1":{}}"#), ("layout:D1", "[3]")] {
            db.kv_set(k, v).unwrap();
        }
        db.save_note("start-order", "order a").unwrap();
        ps.upsert(p("A"));
        ps.active = Some("A".into());
        ps.save(&db).unwrap();
        db
    }

    #[test]
    fn a_switch_to_the_profile_in_use_changes_nothing() {
        let db = two();
        assert_eq!(switch(&db, "A"), Ok(true));
        assert_eq!((db.kv_get("settings").as_deref(), db.kv_get("layout:D1").as_deref()), (Some("a"), Some("[3]")));
        assert_eq!(switch(&db, "nobody"), Ok(false));
    }

    #[test]
    fn a_switch_keeps_each_profiles_screens_apart() {
        let db = two();
        assert_eq!(switch(&db, "B"), Ok(true));
        assert_eq!(Profiles::load(&db).active.as_deref(), Some("B"));
        assert_eq!((db.kv_get("settings").as_deref(), db.kv_get("screen_settings").as_deref(), db.kv_get("layout:D1")), (Some("b"), Some("{}"), None));
        assert_eq!(db.get_note("start-order"), "order b");
        assert_eq!(switch(&db, "A"), Ok(true));
        assert_eq!((db.kv_get("settings").as_deref(), db.kv_get("screen_settings").as_deref(), db.kv_get("layout:D1").as_deref()), (Some("a"), Some(r#"{"D1":{}}"#), Some("[3]")));
        assert_eq!(switch(&db, "C"), Ok(false));
    }

    #[test]
    fn an_older_profile_leaves_the_screens_alone() {
        let db = two();
        let mut ps = Profiles::load(&db);
        ps.list[0].data.remove("screen_settings");
        ps.save(&db).unwrap();
        assert_eq!(switch(&db, "B"), Ok(true));
        assert_eq!((db.kv_get("settings").as_deref(), db.kv_get("layout:D1").as_deref()), (Some("b"), Some("[3]")));
    }
}
