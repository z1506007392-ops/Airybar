//! « A new version is out »: GitHub is asked a minute after the start, then once a day (Settings › About turns that off), and
//! the answer is a card with « Update ». One click downloads the installer, checks it (`lucent_core::updater`) and runs it:
//! it closes this copy, puts the new one in its place and starts it. Nothing is downloaded before that click.
//!
//! This copy stays open until the installer closes it, so a download or an installer that fails leaves the bar as it was.
//! Where things stand is the topic `update` (Settings › About); the cards are `update:card` (main.rs shows them).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use lucent_core::host::HostRef;
use lucent_core::i18n::{Lang, bi};
use lucent_core::updater::{self, Failure, Release};
use lucent_core::win32::exit_log;
use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::time::sleep;

use crate::toast::{Toast, ToastAction};
use crate::widgets::act;
use crate::widgets::data::{num, text};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The card of an update: each step takes the place of the one before.
pub const CARD: &str = "update";
/// Kept over the restart: the version the installer was started for.
const STARTED: &str = "update_started";
/// « 1.0.5 1798761600 »: the version last offered, and when.
const OFFERED: &str = "update_offered";

const MINUTE: Duration = Duration::from_secs(60);
const DAY: u64 = 24 * 3600;
/// An update that was not taken is offered again after this many seconds.
const AGAIN: u64 = 3 * DAY;

/// What the last check found, newer than this version.
static FOUND: Mutex<Option<Release>> = Mutex::new(None);
/// A check, a download or an installer at a time.
static BUSY: AtomicBool = AtomicBool::new(false);
/// The offer is on the screen (never over a game or a fullscreen app: main.rs tells).
static SEEN: AtomicBool = AtomicBool::new(false);

pub fn seen() {
    SEEN.store(true, Ordering::SeqCst);
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `version` was not offered yet, or long enough ago (`last`: the value of `OFFERED`). Pure.
fn due(last: Option<&str>, version: &str, now: u64) -> bool {
    let Some((v, at)) = last.and_then(|l| l.split_once(' ')) else { return true };
    // A date still to come: the clock was set back.
    v != version || at.parse::<u64>().map_or(true, |at| at > now || now - at >= AGAIN)
}

fn card(host: &HostRef, step: &str, version: &str) {
    host.emit("update:card", json!({ "step": step, "version": version }));
}

pub async fn watch(host: HostRef) {
    // The bar first. The installer that started this copy ends meanwhile.
    sleep(Duration::from_secs(10)).await;
    report_last(&host);
    for _ in 0..30 {
        // Busy: « Update » was clicked already, the folder is its own.
        if BUSY.load(Ordering::SeqCst) || updater::clean_up() {
            break;
        }
        sleep(MINUTE).await;
    }
    if !updater::installed_here() {
        return;
    }
    sleep(MINUTE).await;
    loop {
        // Turned off: nothing is asked, only the switch is looked at again.
        let on = host.settings().update_check;
        let asked = on && check(&host, false).await;
        if on {
            offer(&host).await;
        }
        sleep(if asked { Duration::from_secs(DAY) } else { 60 * MINUTE }).await;
    }
}

/// The card, once the screen is free for it.
async fn offer(host: &HostRef) {
    let Some(version) = FOUND.lock().as_ref().map(|r| r.version.clone()) else { return };
    if !due(host.db().kv_get(OFFERED).as_deref(), &version, now()) {
        return;
    }
    SEEN.store(false, Ordering::SeqCst);
    while host.settings().update_check && !BUSY.load(Ordering::SeqCst) {
        card(host, "offer", &version);
        sleep(Duration::from_secs(3)).await;
        if SEEN.load(Ordering::SeqCst) {
            act::report("settings", host.db().kv_set(OFFERED, &format!("{version} {}", now())).map_err(|e| e.to_string()));
            return;
        }
        sleep(10 * MINUTE).await;
    }
}

/// How the update before this start went: the installer starts the app again either way.
fn report_last(host: &HostRef) {
    let Some(version) = host.db().kv_get(STARTED).filter(|v| !v.is_empty()) else { return };
    let _ = host.db().kv_set(STARTED, "");
    if version == VERSION {
        card(host, "done", VERSION);
    } else if updater::newer(VERSION, &version) {
        exit_log(&format!("airybar: update to {version} did not install"));
        card(host, "install", &version);
    }
}

/// Asks GitHub. `manual`: « Check now », every outcome shows. False when there was no answer.
pub async fn check(host: &HostRef, manual: bool) -> bool {
    if BUSY.swap(true, Ordering::SeqCst) {
        return false;
    }
    if manual {
        host.emit("update", json!({ "state": "checking" }));
    }
    let r = updater::check(VERSION).await;
    BUSY.store(false, Ordering::SeqCst);
    match r {
        Ok(found) => {
            let state = found.as_ref().map_or(json!({ "state": "latest" }), |r| json!({ "state": "available", "version": r.version, "byHand": by_hand(r) }));
            *FOUND.lock() = found;
            host.emit("update", state);
            true
        }
        Err(e) => {
            exit_log(&format!("airybar: update check: {e}"));
            if manual {
                host.emit("update", json!({ "state": "unknown" }));
            }
            false
        }
    }
}

/// Not for this app to install: a release without an installer it can check, or a copy run from elsewhere than where the
/// installed one is.
fn by_hand(r: &Release) -> bool {
    r.installer.is_none() || !updater::installed_here()
}

/// « Update ».
pub async fn install(host: HostRef) {
    let asked = FOUND.lock().is_some();
    if !asked {
        // « Try again » on the card of an update that failed before this start.
        check(&host, true).await;
    }
    let Some(release) = FOUND.lock().clone() else { return };
    let version = release.version.clone();
    let Some(installer) = release.installer.as_ref().filter(|_| !by_hand(&release)) else {
        act::open_page(updater::LATEST_PAGE);
        return;
    };
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    exit_log(&format!("airybar: update {VERSION} -> {version}"));
    let step = |got: u64| host.emit("update", json!({ "state": "downloading", "version": version, "got": got, "total": installer.size }));
    step(0);
    card(&host, "downloading", &version);
    let last = Mutex::new(Instant::now());
    let file = updater::download(&release, installer, |got| {
        // A few times a second is enough to see it move.
        let mut at = last.lock();
        if at.elapsed() >= Duration::from_millis(250) {
            *at = Instant::now();
            step(got);
        }
    })
    .await;
    match file {
        Ok(path) => {
            host.emit("update", json!({ "state": "installing", "version": version }));
            card(&host, "installing", &version);
            let _ = host.db().kv_set(STARTED, &version);
            // Waited for on a thread of its own. Still here once it has ended: it did not get to closing this copy.
            let _ = std::thread::Builder::new().name("lucent-update".into()).spawn(move || {
                let end = updater::run(&path).and_then(|mut child| child.wait());
                exit_log(&format!("airybar: the installer of {version} ended: {end:?}"));
                let _ = host.db().kv_set(STARTED, "");
                updater::clean_up();
                failed(&host, "install", &version);
            });
        }
        Err(why) => failed(&host, match why { Failure::Network => "network", Failure::Damaged => "damaged", Failure::Disk => "install" }, &version),
    }
}

fn failed(host: &HostRef, why: &str, version: &str) {
    BUSY.store(false, Ordering::SeqCst);
    exit_log(&format!("airybar: update to {version} failed: {why}"));
    host.emit("update", json!({ "state": why, "version": version }));
    card(host, why, version);
}

/// « 2.1 / 6.3 MB » of a download under way.
pub fn amount(v: &Value) -> String {
    let mb = |key| num(v, key).unwrap_or(0.0) / 1_048_576.0;
    format!("{:.1} / {:.1} MB", mb("got"), mb("total"))
}

/// Where things stand, for Settings › About, and whether that is bad news. Empty before the first check.
pub fn line(lang: Lang, v: &Value) -> (String, bool) {
    let version = text(v, "version");
    let fill = |s: &str| s.replace("{version}", version);
    match text(v, "state") {
        "checking" => (bi(lang, "", "Checking…").into(), false),
        "latest" => (bi(lang, "", "This is the latest version").into(), false),
        "unknown" => (bi(lang, "", "GitHub did not answer. Try again later").into(), true),
        "available" => (fill(bi(lang, "", "Version {version} is out")), false),
        "downloading" => (format!("{} · {}", fill(bi(lang, "", "Downloading {version}")), amount(v)), false),
        "installing" => (fill(bi(lang, "", "Installing {version}")), false),
        "" => (String::new(), false),
        why => (why_not(lang, why).into(), true),
    }
}

fn why_not(lang: Lang, why: &str) -> &'static str {
    bi(lang, "", match why {
        "network" => "The download did not finish",
        "damaged" => "The download was damaged",
        _ => "The update could not be installed",
    })
}

/// The card of a step (`update:card`).
pub fn toast(lang: Lang, v: &Value) -> Toast {
    let version = text(v, "version");
    let t = |en: &'static str| bi(lang, "", en).to_string();
    let named = |en: &'static str| t(en).replace("{version}", version);
    let new = |kind: &str, title: String, sub: &'static str| Toast::new(CARD, kind, title, Some(t(sub)));
    match text(v, "step") {
        "offer" => Toast {
            action_label: Some(t("Update")),
            action: Some(ToastAction::Update),
            secondary_label: Some(t("Later")),
            secondary_action: Some(ToastAction::Dismiss),
            ..new("update", named("Airybar {version} is out"), "Installs and restarts, settings are kept").lasting(60_000)
        },
        // Until the next step: a slow line takes its time.
        "downloading" => Toast::new(CARD, "update", named("Downloading Airybar {version}"), Some(String::from("…"))).lasting(3_600_000),
        "installing" => new("update", named("Installing Airybar {version}"), "The bar is away for a few seconds").lasting(120_000),
        "done" => Toast {
            action_label: Some(t("What's new")),
            action: Some(ToastAction::Open { target: Release::page(version) }),
            ..new("success", named("Updated to Airybar {version}"), "Your settings are as they were").lasting(15_000)
        },
        why => Toast {
            action_label: Some(t("Try again")),
            action: Some(ToastAction::Update),
            secondary_label: Some(t("Download page")),
            secondary_action: Some(ToastAction::Open { target: updater::LATEST_PAGE.into() }),
            ..new("warning", why_not(lang, why).into(), "This version keeps working").lasting(60_000)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_not_taken_comes_back_after_three_days() {
        let now = 1_800_000_000;
        assert!(due(None, "1.0.5", now));
        assert!(!due(Some(&format!("1.0.5 {now}")), "1.0.5", now + AGAIN - 1));
        assert!(due(Some(&format!("1.0.5 {now}")), "1.0.5", now + AGAIN));
        assert!(due(Some(&format!("1.0.5 {now}")), "1.0.6", now + 1), "a newer one is news");
        assert!(due(Some(&format!("1.0.5 {now}")), "1.0.5", now - DAY), "the clock was set back");
        assert!(due(Some("1.0.5"), "1.0.5", now) && due(Some("1.0.5 x"), "1.0.5", now));
    }

    #[test]
    fn every_step_says_what_it_is_in_both_languages() {
        for step in ["offer", "downloading", "installing", "done", "network", "damaged", "install"] {
            let v = json!({ "step": step, "state": step, "version": "9.8.7", "got": 2_202_009, "total": 6_606_028 });
            let (en, zh) = (toast(Lang::En, &v), toast(Lang::Zh, &v));
            assert!(en.id == CARD && zh.id == CARD && en.title != zh.title && zh.title != zh.subtitle.clone().unwrap(), "{step}");
            for t in [&en, &zh] {
                assert!(!t.title.contains('{'), "{step}");
                assert_eq!(t.action_label.is_some(), t.action.is_some(), "{step}");
            }
            assert!(step != "offer" || !en.is_system(), "not while « Do not disturb » is on");
        }
        for state in ["checking", "latest", "unknown", "available", "downloading", "installing", "network", "damaged", "install"] {
            let v = json!({ "state": state, "version": "9.8.7", "got": 2_202_009, "total": 6_606_028 });
            let (en, zh) = (line(Lang::En, &v), line(Lang::Zh, &v));
            assert!(en.0 != zh.0 && en.1 == zh.1 && !zh.0.contains('{'), "{state}");
        }
        assert_eq!(line(Lang::Zh, &Value::Null), (String::new(), false));
        assert_eq!(amount(&json!({ "got": 2_202_009, "total": 6_606_028 })), "2.1 / 6.3 MB");
    }
}
