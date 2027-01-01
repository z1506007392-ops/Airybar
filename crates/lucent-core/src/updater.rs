//! A newer version of the app: what this repository's latest GitHub release is, and its installer on this PC.
//!
//! GitHub works out the SHA-256 of every file of a release and tells it beside the file's size, so a release needs nothing
//! but the installer under its usual name. The file is run only when both are right. That catches a download that was cut,
//! damaged or swapped on its way; it does not prove who published the release, as the installer carries no signature.
//! Nothing that GitHub answers is used as an address or a path: both are put together here from the version's numbers.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

const API: &str = "https://api.github.com/repos/z1506007392-ops/Airybar/releases/latest";
const RELEASES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");
/// For whoever installs by hand.
pub const LATEST_PAGE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");
/// Ten times an installer's usual size: more is not one.
const MAX_SIZE: u64 = 64 << 20;

pub type Version = [u32; 3];

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    /// `v1.0.5`, or without the v.
    tag: String,
    /// None: a release without an installer this app could check.
    pub installer: Option<Installer>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Installer {
    pub size: u64,
    sha256: [u8; 32],
}

impl Release {
    fn file_name(&self) -> String {
        format!("Airybar_{}_x64-setup.exe", self.version)
    }

    /// What is new in it.
    pub fn page(version: &str) -> String {
        format!("{RELEASES}/tag/v{version}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Failure {
    /// GitHub did not answer, or the download stopped.
    Network,
    /// Not the file the release has.
    Damaged,
    /// Windows did not let it be saved.
    Disk,
}

/// `1.0.5`: three numbers and nothing else.
pub fn version(v: &str) -> Option<Version> {
    let mut parts = v.split('.').map(|n| n.parse().ok().filter(|_| n.len() < 7 && n.bytes().all(|b| b.is_ascii_digit())));
    let out = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(out)
}

pub fn newer(current: &str, latest: &str) -> bool {
    version(current).zip(version(latest)).is_some_and(|(c, l)| l > c)
}

/// GitHub's answer about the latest release.
fn parse(answer: &str) -> Result<Release, String> {
    let v: Value = serde_json::from_str(answer).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().unwrap_or_default();
    let number = tag.strip_prefix('v').unwrap_or(tag);
    version(number).ok_or_else(|| format!("no version in the tag {tag:?}"))?;
    let mut release = Release { version: number.into(), tag: tag.into(), installer: None };
    let name = release.file_name();
    let file = v["assets"].as_array().into_iter().flatten().find(|a| a["name"] == name.as_str() && a["state"] == "uploaded");
    release.installer = file.and_then(|a| {
        let size = a["size"].as_u64().filter(|s| (1..=MAX_SIZE).contains(s))?;
        Some(Installer { size, sha256: unhex(a["digest"].as_str()?.strip_prefix("sha256:")?)? })
    });
    Ok(release)
}

fn unhex(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// Every address of this module, those GitHub sends on to included, is https.
fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .user_agent(concat!("Airybar/", env!("CARGO_PKG_VERSION"), " (Windows)"))
        .build()
        .map_err(|e| e.to_string())
}

/// The latest release when it is newer than `current`.
pub async fn check(current: &str) -> Result<Option<Release>, String> {
    let ask = client()?.get(API).header("Accept", "application/vnd.github+json").timeout(Duration::from_secs(30));
    let answer = ask.send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?;
    let release = parse(&crate::providers::api_poller::text_capped(answer, 1024 * 1024).await?)?;
    Ok(newer(current, &release.version).then_some(release))
}

/// The installer of `release`, whole and checked, on this PC. `progress`: the bytes received so far.
pub async fn download(release: &Release, installer: &Installer, progress: impl Fn(u64)) -> Result<PathBuf, Failure> {
    let network = |e: reqwest::Error| {
        crate::win32::exit_log(&format!("airybar: update download: {e}"));
        Failure::Network
    };
    let name = release.file_name();
    let url = format!("{RELEASES}/download/{}/{name}", release.tag);
    // Long enough for a very slow line; one that stands still ends after the client's 30 s.
    let ask = client().map_err(|_| Failure::Network)?.get(url).timeout(Duration::from_secs(3600));
    let mut answer = ask.send().await.and_then(|r| r.error_for_status()).map_err(network)?;
    let mut bytes = Vec::with_capacity(installer.size as usize);
    while let Some(chunk) = answer.chunk().await.map_err(network)? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() as u64 > installer.size {
            return Err(Failure::Damaged);
        }
        progress(bytes.len() as u64);
    }
    if !is_it(&bytes, installer) {
        return Err(Failure::Damaged);
    }
    save(&folder(), &name, &bytes).map_err(|e| {
        crate::win32::exit_log(&format!("airybar: update download: {e}"));
        Failure::Disk
    })
}

fn is_it(bytes: &[u8], installer: &Installer) -> bool {
    bytes.len() as u64 == installer.size && sha256(bytes) == Some(installer.sha256)
}

fn sha256(bytes: &[u8]) -> Option<[u8; 32]> {
    use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
    let mut out = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut out) }.is_ok().then_some(out)
}

/// A folder of its own, made empty each time: an installer loads what lies beside it. packaging/nsis/installer.nsi removes
/// it too, when the app is uninstalled.
fn folder() -> PathBuf {
    std::env::temp_dir().join("airybar-update")
}

fn save(folder: &Path, name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    clear(folder)?;
    std::fs::create_dir_all(folder)?;
    let path = folder.join(name);
    std::fs::write(&path, bytes)?;
    Ok(path)
}

fn clear(folder: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(folder) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Deletes what an update downloaded. False while Windows still holds it (the installer has just started this version).
pub fn clean_up() -> bool {
    clear(&folder()).is_ok()
}

/// Installs over this copy without a question, closes it (`--quit`) and starts the new one (packaging/nsis/installer.nsi).
pub fn run(installer: &Path) -> std::io::Result<std::process::Child> {
    std::process::Command::new(installer).args(["/S", "/RELAUNCH"]).spawn()
}

/// This copy is the one Windows lists as installed: the installer replaces that one, not a copy run from elsewhere.
pub fn installed_here() -> bool {
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;
    let listed = crate::win32::uninstall::reg_value(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Airybar", "InstallLocation");
    let here = std::env::current_exe().ok().and_then(|exe| exe.parent()?.canonicalize().ok());
    listed.and_then(|p| Path::new(p.trim_matches('"')).canonicalize().ok()).is_some_and(|p| Some(p) == here)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn answer(tag: &str, file: &str) -> String {
        format!(r#"{{"tag_name":"{tag}","html_url":"https://elsewhere/","assets":[{{"name":"notes.txt","state":"uploaded","size":3,"digest":"sha256:{ABC}"}},{file}]}}"#)
    }

    fn file(name: &str, size: u64, digest: &str) -> String {
        format!(r#"{{"name":"{name}","state":"uploaded","size":{size},"digest":{digest},"browser_download_url":"https://elsewhere/x.exe"}}"#)
    }

    #[test]
    fn the_api_and_the_pages_are_of_the_same_repository() {
        assert_eq!(API.replace("api.github.com/repos", "github.com"), LATEST_PAGE);
        assert_eq!(Release::page("1.0.5"), "https://github.com/z1506007392-ops/Airybar/releases/tag/v1.0.5");
    }

    #[test]
    fn only_a_higher_number_is_newer() {
        for (a, b, is) in [("1.0.4", "1.0.5", true), ("1.0.9", "1.0.10", true), ("1.9.9", "2.0.0", true), ("1.0.4", "1.0.4", false), ("1.1.0", "1.0.9", false)] {
            assert_eq!(newer(a, b), is, "{a} {b}");
        }
        for odd in ["", "1", "1.0", "1.0.5.1", "1.0.5-beta", "1.0.x", "v1.0.5", "1.0.+5", "1..5", "1.0.99999999999", "../../x"] {
            assert!(version(odd).is_none() && !newer("1.0.4", odd), "{odd}");
        }
    }

    #[test]
    fn a_release_is_its_version_and_its_installer() {
        let digest = format!("\"sha256:{ABC}\"");
        let r = parse(&answer("v1.0.5", &file("Airybar_1.0.5_x64-setup.exe", 3, &digest))).unwrap();
        assert_eq!((r.version.as_str(), r.tag.as_str(), r.installer.as_ref().unwrap().size), ("1.0.5", "v1.0.5", 3));
        assert!(is_it(b"abc", r.installer.as_ref().unwrap()));
        for (what, f) in [
            ("another version's", file("Airybar_1.0.4_x64-setup.exe", 3, &digest)),
            ("no digest", file("Airybar_1.0.5_x64-setup.exe", 3, "null")),
            ("another digest", file("Airybar_1.0.5_x64-setup.exe", 3, "\"sha512:00\"")),
            ("empty", file("Airybar_1.0.5_x64-setup.exe", 0, &digest)),
            ("far too big", file("Airybar_1.0.5_x64-setup.exe", 1 << 40, &digest)),
            ("still uploading", file("Airybar_1.0.5_x64-setup.exe", 3, &digest).replace("uploaded", "starter")),
        ] {
            assert_eq!(parse(&answer("v1.0.5", &f)).unwrap().installer, None, "{what}");
        }
        for tag in ["", "latest", "v1.0", "v1.0.5/../../other", "vv1.0.5"] {
            assert!(parse(&answer(tag, &file("x", 1, &digest))).is_err(), "{tag}");
        }
        assert!(parse("<html>").is_err());
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let it = Installer { size: 3, sha256: unhex(ABC).unwrap() };
        assert!(is_it(b"abc", &it));
        assert!(!is_it(b"abd", &it) && !is_it(b"ab", &it) && !is_it(b"abcd", &it));
        assert_eq!(unhex(&ABC[1..]), None);
        assert_eq!(unhex(&format!("+{}", &ABC[1..])), None);
    }

    #[test]
    fn a_download_is_alone_in_its_folder() {
        let dir = std::env::temp_dir().join(format!("airybar-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("version.dll"), "planted").unwrap();
        let path = save(&dir, "a.exe", b"abc").unwrap();
        assert_eq!(std::fs::read(path).unwrap(), b"abc");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        clear(&dir).unwrap();
        assert!(!dir.exists());
        clear(&dir).unwrap();
    }
}
