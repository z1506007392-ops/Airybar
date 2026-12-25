//! Backend-side strings (Start menu, settings labels) in the two UI languages, English and Simplified Chinese. Everything
//! else is localized through the dictionaries (`i18n/translations.ts`, `i18n/locales/zh.ts`); keep them in sync when wording
//! changes. The table is `[[&str; TEXTS]; LANGS]`: a missing translation does not compile.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

/// Settings codes (`Settings.language`), same order as `Lang`.
const CODES: [&str; 2] = ["en", "zh"];
#[cfg(test)]
const LANGS: [Lang; 2] = [Lang::En, Lang::Zh];

impl Lang {
    /// Case-insensitive. Any Chinese code (zh, zh-CN, zh-TW, zh-Hant…) is Simplified Chinese; every other code, including
    /// a language Lucent no longer ships (fr, de, ar…) saved by an older version, is English.
    pub fn parse(code: &str) -> Lang {
        let code = code.trim();
        if code.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("zh")) { Lang::Zh } else { Lang::En }
    }

    /// Windows' display language, for a fresh profile: Chinese (any region) is Simplified Chinese, anything else English.
    pub fn system() -> Option<Lang> {
        Lang::from_langid(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() })
    }

    /// A Windows LANGID by its primary language (zh-CN and zh-TW alike). Pure.
    fn from_langid(id: u16) -> Option<Lang> {
        Some(if id & 0x3FF == 0x04 { Lang::Zh } else { Lang::En })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Text {
    /// Start menu (lucent-obsidian SystemMenu): its All apps list and quick folders.
    AllApps,
    Documents,
    Pictures,
    /// Settings (lucent-obsidian): native-only labels.
    Shortcuts,
    StartButton,
    ButtonWidth,
    About,
}

/// One row per `Lang`, one column per `Text`, in declaration order.
const TABLE: [[&str; 7]; 2] = [
    // en
    [
        "All apps",
        "Documents",
        "Pictures",
        "Keyboard shortcuts",
        "Start button",
        "Width",
        "About",
    ],
    // zh (简体)
    [
        "所有应用",
        "文档",
        "图片",
        "键盘快捷键",
        "开始按钮",
        "宽度",
        "关于",
    ],
];

pub fn tr(lang: Lang, text: Text) -> &'static str {
    TABLE[lang as usize][text as usize]
}

/// Strings of the native dock (lucent-obsidian): the webview dictionary keys in DOCK_KEYS, same order, same
/// wording in both languages (checked against the dictionaries by dock_strings_match_the_dictionaries).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dock {
    Open,
    NewWindow,
    Pin,
    Unpin,
    CloseWindow,
    CloseWindows,
    NoApps,
    Settings,
    RestoreQuit,
    ShowDesktop,
    StartButton,
    /// Window preview card: a minimized window (no live thumbnail).
    Minimized,
}

/// The i18n/translations.ts key of each Dock string.
pub const DOCK_KEYS: [&str; 12] = ["apps.open", "apps.newWindow", "apps.pin", "apps.unpin", "apps.closeWindow", "apps.closeWindows", "apps.none", "menu.settings", "menu.quit", "dock.showDesktop", "sysmenu.button", "preview.minimized"];

const DOCK_TABLE: [[&str; 12]; 2] = [
    // en
    [
        "Open",
        "New window",
        "Pin to Airybar",
        "Unpin from Airybar",
        "Close window",
        "Close all windows",
        "No apps",
        "Settings",
        "Restore Windows Taskbar & Quit",
        "Show desktop",
        "Start and system",
        "Minimized",
    ],
    // zh
    [
        "打开",
        "新窗口",
        "固定到 Airybar",
        "从 Airybar 取消固定",
        "关闭窗口",
        "关闭所有窗口",
        "没有应用",
        "设置",
        "还原任务栏并退出",
        "显示桌面",
        "开始和系统",
        "已最小化",
    ],
];

pub fn dock(lang: Lang, text: Dock) -> &'static str {
    DOCK_TABLE[lang as usize][text as usize]
}

impl Lang {
    /// The settings code ("en" or "zh").
    pub fn code(self) -> &'static str {
        CODES[self as usize]
    }
}
mod dict;
pub use dict::{bi, ui, ui_dyn, ui_fill};

#[cfg(test)]
mod tests {
    use super::*;
    use super::dict::pairs;

    #[test]
    fn windows_display_languages_map_to_ours() {
        // zh-CN, zh-TW, zh-HK, en-US, en-GB, de-DE, fr-FR, ar-SA: Chinese is Simplified, the rest English.
        let got: Vec<&str> = [0x0804u16, 0x0404, 0x0C04, 0x0409, 0x0809, 0x0407, 0x040C, 0x0401].iter().map(|&id| Lang::from_langid(id).unwrap().code()).collect();
        assert_eq!(got, ["zh", "zh", "zh", "en", "en", "en", "en", "en"]);
    }

    const TEXTS: [Text; 7] = [Text::AllApps, Text::Documents, Text::Pictures, Text::Shortcuts, Text::StartButton, Text::ButtonWidth, Text::About];

    #[test]
    fn both_languages_parse_and_the_removed_ones_fall_back() {
        for (i, code) in CODES.iter().enumerate() {
            assert_eq!(Lang::parse(code), LANGS[i]);
            assert_eq!(LANGS[i] as usize, i, "LANGS out of order at {code}");
        }
        assert_eq!(Lang::parse("EN"), Lang::En);
        assert_eq!(Lang::parse("zh-TW"), Lang::Zh);
        assert_eq!(Lang::parse("zh-Hant"), Lang::Zh);
        for old in ["", "xx", "fr", "de", "es", "ar", "he", "ja", "ko", "ru"] {
            assert_eq!(Lang::parse(old), Lang::En, "{old}");
        }
    }

    #[test]
    fn every_language_has_every_string() {
        for lang in LANGS {
            for text in TEXTS {
                assert!(!tr(lang, text).trim().is_empty(), "{lang:?} {text:?} is empty");
            }
        }
        assert_ne!(tr(Lang::En, Text::AllApps), tr(Lang::Zh, Text::AllApps));
    }

    fn placeholders(v: &str) -> Vec<&str> {
        let mut out: Vec<&str> = v
            .match_indices('{')
            .filter_map(|(i, _)| {
                let rest = &v[i + 1..];
                let end = rest.find('}')?;
                let name = &rest[..end];
                (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some(name)
            })
            .collect();
        out.sort_unstable();
        out
    }

    #[test]
    fn chinese_has_every_key_with_the_same_placeholders() {
        let en = pairs(include_str!("../i18n/translations.ts"), "const en = {");
        assert!(en.len() > 400, "only {} English keys parsed", en.len());
        let zh = pairs(include_str!("../i18n/locales/zh.ts"), "= {");
        let en_map: std::collections::HashMap<_, _> = en.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let mut seen = std::collections::HashSet::new();
        for (k, v) in &zh {
            assert!(seen.insert(k.as_str()), "zh: duplicate key {k}");
            let en_v = en_map.get(k.as_str()).unwrap_or_else(|| panic!("zh: unknown key {k}"));
            assert!(!v.trim().is_empty(), "zh: {k} is empty");
            assert_eq!(placeholders(v), placeholders(en_v), "zh: {k} placeholders differ");
        }
        let missing: Vec<_> = en.iter().map(|(k, _)| k.as_str()).filter(|k| !seen.contains(k)).collect();
        assert!(missing.is_empty(), "zh: missing {missing:?}");
        assert_eq!(placeholders("Hi {name}, {n} × {w}"), ["n", "name", "w"]);
    }

    #[test]
    fn dock_strings_match_the_dictionaries() {
        let dicts = [("en", pairs(include_str!("../i18n/translations.ts"), "const en = {")), ("zh", pairs(include_str!("../i18n/locales/zh.ts"), "= {"))];
        let texts = [Dock::Open, Dock::NewWindow, Dock::Pin, Dock::Unpin, Dock::CloseWindow, Dock::CloseWindows, Dock::NoApps, Dock::Settings, Dock::RestoreQuit, Dock::ShowDesktop, Dock::StartButton, Dock::Minimized];
        for (code, dict) in &dicts {
            let lang = Lang::parse(code);
            assert_eq!(lang.code(), *code);
            for text in texts {
                let key = DOCK_KEYS[text as usize];
                let ts = &dict.iter().find(|(k, _)| k == key).unwrap_or_else(|| panic!("{code}: no {key}")).1;
                assert_eq!(dock(lang, text), ts, "{code} {key}");
            }
        }
    }
}
