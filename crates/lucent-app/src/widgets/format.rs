//! Locale-aware numbers, sizes, times and dates (src/lib/format.ts). Names of days and months come from Windows'
//! own locale data for the Gregorian calendar (`GetCalendarInfoEx`), times from `GetTimeFormatEx`, so every UI
//! language reads like the WebView's `Intl` output without a locale table of our own.

use chrono::{Datelike, NaiveDate, Timelike};
use lucent_core::i18n::Lang;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{CAL_GREGORIAN, CAL_SABBREVDAYNAME1, CAL_SABBREVMONTHNAME1, CAL_SDAYNAME1, CAL_SMONTHNAME1, DATE_LONGDATE, DATE_SHORTDATE, ENUM_DATE_FORMATS_FLAGS, GetCalendarInfoEx, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
use windows::core::{HSTRING, PCWSTR};

/// `LANGUAGES[].locale` of translations.ts.
pub fn locale(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "en-US",
        Lang::Zh => "zh-CN",
    }
}

/// `v` with exactly `digits` decimals (both UI languages write `3.5`).
pub fn decimal(_lang: Lang, v: f64, digits: usize) -> String {
    format!("{v:.digits$}")
}

/// At most `digits` decimals (Intl `maximumFractionDigits`).
pub fn max_decimal(_lang: Lang, v: f64, digits: usize) -> String {
    let s = format!("{v:.digits$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

/// `formatPercent`: "12%".
pub fn percent(_lang: Lang, v: f64) -> String {
    format!("{}%", v.round() as i64)
}

/// `formatGb`.
pub fn gb(lang: Lang, v: f64) -> String {
    let digits = if v >= 100.0 { 0 } else { 1 };
    format!("{} {}", max_decimal(lang, v, digits), "GB")
}

/// `formatBytesPerSecond`.
pub fn bps(lang: Lang, v: f64) -> String {
    // From 1023.5 KB/s, which would round to « 1024 KB/s », on to MB/s.
    if v >= 1024.0 * 1024.0 - 512.0 {
        format!("{} {}", decimal(lang, v / (1024.0 * 1024.0), 1), "MB/s")
    } else if v >= 1024.0 {
        format!("{} {}", decimal(lang, v / 1024.0, 0), "KB/s")
    } else {
        format!("{} {}", v.round(), "B/s")
    }
}

/// Short minute label ("5 min" / "5 мин" / "5 分"), using the locale's dictionary.
pub fn minutes_short(lang: Lang, minutes: i64) -> String {
    lucent_core::i18n::ui_fill(lang, "fmt.minutesShort", &[("minutes", &minutes.to_string())])
}

/// Short (hour, minute, second, spaced) units matching each locale's `fmt.*` strings.
fn time_units(lang: Lang) -> (&'static str, &'static str, &'static str, bool) {
    match lang {
        Lang::Zh => ("小时", "分", "秒", false),
        _ => ("h", "m", "s", false),
    }
}

/// `formatDuration`: 21900 -> "6h 5m" (en) / "6小时 5分" (zh).
pub fn duration(lang: Lang, secs: f64) -> String {
    let s = secs.max(0.0).round() as i64;
    let (h, m) = (s / 3600, (s % 3600) / 60);
    let (hu, mu, su, spaced) = time_units(lang);
    let sp = if spaced { " " } else { "" };
    if h > 0 {
        format!("{h}{sp}{hu} {m}{sp}{mu}")
    } else if m > 0 {
        format!("{m}{sp}{mu}")
    } else {
        format!("{s}{sp}{su}")
    }
}

/// Whole number with thousands grouped ("12,345").
pub fn int(_lang: Lang, v: f64) -> String {
    let n = v.round() as i64;
    let digits = n.unsigned_abs().to_string();
    let sep = ",";
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push_str(sep);
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}


/// `formatCountdown`: "In 5 min", "In 2h 10m", "Now", "Started 3 min ago"; `short` = "5 min", "2h 10m" (1x1).
pub fn countdown(lang: Lang, minutes: f64, short: bool) -> String {
    let fill = |k: &'static str, a: &[(&str, &str)]| lucent_core::i18n::ui_fill(lang, k, a);
    let total = minutes.ceil() as i64;
    // Branch on the rounded-up minutes: 59.3 min reads « 1h 00 », not « 60 min ».
    if short && minutes > 0.0 {
        if total < 60 {
            return minutes_short(lang, total.max(1));
        }
        let h = total / 60;
        if h < 24 {
            let (hu, mu, _, spaced) = time_units(lang);
            let sp = if spaced { " " } else { "" };
            return format!("{h}{sp}{hu} {:02}{sp}{mu}", total % 60);
        }
        return format!("{} {}", (h as f64 / 24.0).round(), lucent_core::i18n::ui(lang, "fmt.unitDay"));
    }
    if minutes <= 0.0 && minutes > -1.0 {
        return lucent_core::i18n::ui(lang, "fmt.now").to_string();
    }
    if minutes < 0.0 {
        return fill("fmt.startedAgo", &[("n", &(-minutes).round().to_string())]);
    }
    if total < 60 {
        return fill("fmt.inMinutes", &[("n", &total.max(1).to_string())]);
    }
    let (h, m) = (total / 60, total % 60);
    if h >= 24 {
        return fill("fmt.inDays", &[("d", &((h as f64 / 24.0).round()).to_string())]);
    }
    if m == 0 {
        return fill("fmt.inHours", &[("h", &h.to_string())]);
    }
    fill("fmt.inHoursMinutes", &[("h", &h.to_string()), ("m", &m.to_string())])
}

/// `formatHour`: "16h" (24 h) / "4pm" / "16时".
pub fn hour(lang: Lang, time_format: &str, h: u32) -> String {
    // Chinese: 24 h by default, like Windows' own zh-CN clock, with its hour sign (« 16时 »,
    // « 下午4时 »), never an English « 4pm ».
    if lang == Lang::Zh {
        let (sign, am, pm) = ("时", "上午", "下午");
        if time_format == "12h" {
            let h12 = if h % 12 == 0 { 12 } else { h % 12 };
            return format!("{}{h12}{sign}", if h < 12 { am } else { pm });
        }
        return format!("{h}{sign}");
    }
    if time_format == "24h" {
        format!("{h}h")
    } else {
        let h12 = if h % 12 == 0 { 12 } else { h % 12 };
        format!("{h12}{}", if h < 12 { "am" } else { "pm" })
    }
}

/// `formatMonthYear`, capitalized: "November 2026" / "2026年11月".
pub fn month_year(lang: Lang, y: i32, m: u32) -> String {
    match lang {
        Lang::Zh => format!("{y}年{m}月"),
        _ => {
            let name = month(lang, m);
            let mut c = name.chars();
            let cap = c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str());
            format!("{cap} {y}")
        }
    }
}

/// `formatLongDate`: month and day ("October 20" / "10月20日").
pub fn month_day(lang: Lang, d: NaiveDate) -> String {
    let mo = month(lang, d.month());
    match lang {
        Lang::En => format!("{mo} {}", d.day()),
        Lang::Zh => format!("{}月{}日", d.month(), d.day()),
    }
}

/// `firstDayOfWeek` as days from Monday: Monday in Chinese (a week starts on Monday in China, as in Windows' zh-CN
/// calendar), Sunday in English.
pub fn first_weekday(lang: Lang) -> u32 {
    if lang == Lang::Zh { 0 } else { 6 }
}

/// `formatRelativeDay`: "today" / "tomorrow" / "on Thursday".
pub fn relative_day(lang: Lang, d: NaiveDate, today: NaiveDate) -> String {
    match (d - today).num_days() {
        0 => lucent_core::i18n::ui(lang, "fmt.today").to_string(),
        1 => lucent_core::i18n::ui(lang, "fmt.tomorrow").to_string(),
        _ => lucent_core::i18n::ui_fill(lang, "fmt.onWeekday", &[("weekday", &weekday(lang, d.weekday().num_days_from_monday()))]),
    }
}

/// `startTimeFormatted`: "4:00 PM" today, "Tomorrow · 4:00 PM", else "Mon, Oct 20 · 4:00 PM"; all-day events
/// read "All day today" or their date.
pub fn start_time(lang: Lang, time_format: &str, start: chrono::NaiveDateTime, all_day: bool, today: NaiveDate) -> String {
    let days = (start.date() - today).num_days();
    let word = match days {
        0 => Some("fmt.today"),
        1 => Some("fmt.tomorrow"),
        _ => None,
    };
    if all_day {
        return match word {
            Some(w) => lucent_core::i18n::ui_fill(lang, "fmt.allDay", &[("day", lucent_core::i18n::ui(lang, w))]),
            None => medium_date(lang, start.date()),
        };
    }
    let t = time(lang, time_format, &start);
    match days {
        0 => t,
        1 => lucent_core::i18n::ui_fill(lang, "fmt.tomorrowAt", &[("time", &t)]),
        _ => format!("{} · {t}", medium_date(lang, start.date())),
    }
}

fn system_time(t: &impl Timelike, d: &impl Datelike) -> SYSTEMTIME {
    SYSTEMTIME {
        wYear: d.year() as u16,
        wMonth: d.month() as u16,
        wDayOfWeek: d.weekday().num_days_from_sunday() as u16,
        wDay: d.day() as u16,
        wHour: t.hour() as u16,
        wMinute: t.minute() as u16,
        wSecond: t.second() as u16,
        wMilliseconds: 0,
    }
}

/// `formatTime`: `timeFormat` "24h" / "12h" force the clock, "auto" is the locale's default.
pub fn time(lang: Lang, time_format: &str, t: &(impl Timelike + Datelike)) -> String {
    format_time(lang, time_format, t, false)
}

/// `formatTime` with seconds: respects `timeFormat` ("24h" / "12h" / "auto").
pub fn time_with_seconds(lang: Lang, time_format: &str, t: &(impl Timelike + Datelike)) -> String {
    format_time(lang, time_format, t, true)
}

fn format_time(lang: Lang, time_format: &str, t: &(impl Timelike + Datelike), show_seconds: bool) -> String {
    let st = system_time(t, t);
    let picture = match (time_format, lang, show_seconds) {
        ("24h", _, false) => Some("HH:mm"),
        ("12h", _, false) => Some("h:mm tt"),
        ("24h", _, true) => Some("HH:mm:ss"),
        ("12h", _, true) => Some("h:mm:ss tt"),
        _ => None,
    };
    let loc = HSTRING::from(locale(lang));
    let pic = picture.map(HSTRING::from);
    let mut buf = [0u16; 64];
    let flags = if !show_seconds && picture.is_none() { TIME_NOSECONDS } else { Default::default() };
    let n = unsafe {
        GetTimeFormatEx(&loc, flags, Some(&st), pic.as_ref().map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())), Some(&mut buf))
    };
    if n > 1 {
        String::from_utf16_lossy(&buf[..n as usize - 1])
    } else if show_seconds {
        format!("{:02}:{:02}:{:02}", t.hour(), t.minute(), t.second())
    } else {
        format!("{:02}:{:02}", t.hour(), t.minute())
    }
}

/// `formatTimeSeconds`: "16:05:09" (24 h in every language, as the WebView).
pub fn time_seconds(lang: Lang, t: &(impl Timelike + Datelike)) -> String {
    let st = system_time(t, t);
    let loc = HSTRING::from(locale(lang));
    let pic = HSTRING::from("HH:mm:ss");
    let mut buf = [0u16; 64];
    let n = unsafe { GetTimeFormatEx(&loc, Default::default(), Some(&st), PCWSTR(pic.as_ptr()), Some(&mut buf)) };
    if n > 1 { String::from_utf16_lossy(&buf[..n as usize - 1]) } else { format!("{:02}:{:02}:{:02}", t.hour(), t.minute(), t.second()) }
}

fn windows_date(lang: Lang, d: NaiveDate, flags: ENUM_DATE_FORMATS_FLAGS) -> String {
    let st = SYSTEMTIME { wYear: d.year() as u16, wMonth: d.month() as u16, wDayOfWeek: d.weekday().num_days_from_sunday() as u16, wDay: d.day() as u16, ..Default::default() };
    let loc = HSTRING::from(locale(lang));
    let mut buf = [0u16; 96];
    let n = unsafe { GetDateFormatEx(&loc, flags, Some(&st), PCWSTR::null(), Some(&mut buf), None) };
    if n > 1 { String::from_utf16_lossy(&buf[..n as usize - 1]) } else { d.format("%Y-%m-%d").to_string() }
}

/// The date in the order picked in Settings (`date_format`); None = the language's own (`auto`).
pub fn ordered_date(order: &str, d: NaiveDate) -> Option<String> {
    Some(match order {
        "dmy" => d.format("%d/%m/%Y").to_string(),
        "mdy" => d.format("%m/%d/%Y").to_string(),
        "ymd" => d.format("%Y-%m-%d").to_string(),
        _ => return None,
    })
}

/// A numeric date with its year taken out ("18/12/2026" -> "18/12", "2026-12-18" -> "12-18"); unchanged when the year
/// is not written in full.
pub fn without_year(date: &str, year: i32) -> String {
    let y = year.to_string();
    if !date.contains(&y) {
        return date.to_string();
    }
    date.replacen(&y, "", 1).trim_matches(|c: char| !c.is_alphanumeric()).to_string()
}

/// `formatNumericDate`: the locale's short date ("05/12/2026", "12/5/2026").
pub fn numeric_date(lang: Lang, d: NaiveDate) -> String {
    windows_date(lang, d, DATE_SHORTDATE)
}

/// `formatFullDate`: weekday, day, month and year in the locale's long form.
pub fn full_date(lang: Lang, d: NaiveDate) -> String {
    windows_date(lang, d, DATE_LONGDATE)
}

/// `formatMediumDate`: short weekday, short month, day ("Sat, Dec 5" / "12月5日周六").
pub fn medium_date(lang: Lang, d: NaiveDate) -> String {
    ordered(lang, d, weekday_short(lang, d.weekday().num_days_from_monday()), month_short(lang, d.month()))
}

/// `"{h}:{mm}:{ss}"` or `"{m}:{ss}"` (timers, stopwatch).
pub fn clock(secs: f64) -> String {
    let s = secs.max(0.0).floor() as i64;
    let (h, m, s) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
}

fn calendar_name(lang: Lang, caltype: u32) -> String {
    let loc = HSTRING::from(locale(lang));
    let mut buf = [0u16; 80];
    let n = unsafe { GetCalendarInfoEx(&loc, CAL_GREGORIAN, PCWSTR::null(), caltype, Some(&mut buf), None) };
    if n > 1 { String::from_utf16_lossy(&buf[..n as usize - 1]) } else { String::new() }
}

/// Full month name, `m` 1..12.
pub fn month(lang: Lang, m: u32) -> String {
    calendar_name(lang, CAL_SMONTHNAME1 + m.clamp(1, 12) - 1)
}

pub fn month_short(lang: Lang, m: u32) -> String {
    calendar_name(lang, CAL_SABBREVMONTHNAME1 + m.clamp(1, 12) - 1)
}

/// Weekday name, `d` = days from Monday (0..6).
pub fn weekday(lang: Lang, d: u32) -> String {
    calendar_name(lang, CAL_SDAYNAME1 + d.min(6))
}

pub fn weekday_short(lang: Lang, d: u32) -> String {
    calendar_name(lang, CAL_SABBREVDAYNAME1 + d.min(6))
}

/// Weekday, day and month names in each language's order.
fn ordered(lang: Lang, d: NaiveDate, wd: String, mo: String) -> String {
    let (day, m) = (d.day(), d.month());
    match lang {
        Lang::En => format!("{wd}, {mo} {day}"),
        Lang::Zh => format!("{m}月{day}日{wd}"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_date_follows_the_chosen_order() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
        assert_eq!(super::ordered_date("dmy", d).as_deref(), Some("03/12/2026"));
        assert_eq!(super::ordered_date("mdy", d).as_deref(), Some("12/03/2026"));
        assert_eq!(super::ordered_date("ymd", d).as_deref(), Some("2026-12-03"));
        assert_eq!(super::ordered_date("auto", d), None);
        assert_eq!(super::without_year("18/12/2026", 2026), "18/12");
        assert_eq!(super::without_year("2026-12-18", 2026), "12-18");
        assert_eq!(super::without_year("18.12.2026", 2026), "18.12");
        assert_eq!(super::without_year("18/12/26", 2026), "18/12/26");
    }

    use super::*;

    #[test]
    fn numbers_follow_the_webview_format() {
        assert_eq!(percent(Lang::En, 12.4), "12%");
        assert_eq!(percent(Lang::En, 99.6), "100%");
        assert_eq!(gb(Lang::Zh, 11.24), "11.2 GB");
        assert_eq!(gb(Lang::En, 4.0), "4 GB");
        assert_eq!(gb(Lang::En, 476.4), "476 GB");
        assert_eq!(bps(Lang::En, 2.5 * 1024.0 * 1024.0), "2.5 MB/s");
        assert_eq!(bps(Lang::Zh, 3000.0), "3 KB/s");
        assert_eq!(duration(Lang::En, 21900.0), "6h 5m");
        assert_eq!(duration(Lang::Zh, 21900.0), "6小时 5分");
        assert_eq!(int(Lang::En, 1234567.0), "1,234,567");
        assert_eq!(countdown(Lang::En, 4.2, false), "In 5 min");
        assert_eq!(countdown(Lang::En, 119.6, true), "2h 00m");
        assert_eq!(countdown(Lang::En, -3.0, false), "Started 3 min ago");
        assert_eq!(minutes_short(Lang::En, 5), "5 min");
        assert_eq!(minutes_short(Lang::Zh, 5), "5 分钟");
        assert_eq!(countdown(Lang::Zh, 4.2, true), "5 分钟");
        assert_eq!(hour(Lang::En, "auto", 16), "4pm");
        assert_eq!(hour(Lang::En, "24h", 16), "16h");
        assert_eq!(hour(Lang::Zh, "auto", 16), "16时");
        assert_eq!(hour(Lang::Zh, "12h", 16), "下午4时");
        assert_eq!(hour(Lang::Zh, "12h", 0), "上午12时");
        assert_eq!(month_year(Lang::En, 2026, 11), "November 2026");
        assert_eq!(month_year(Lang::Zh, 2026, 11), "2026年11月");
    }

    #[test]
    fn times_and_names_come_from_windows() {
        let t = chrono::NaiveDate::from_ymd_opt(2026, 12, 4).unwrap().and_hms_opt(16, 5, 0).unwrap();
        assert_eq!(time(Lang::Zh, "auto", &t), "16:05");
        assert_eq!(time(Lang::En, "24h", &t), "16:05");
        assert!(time(Lang::En, "12h", &t).starts_with("4:05"), "{}", time(Lang::En, "12h", &t));
        assert_eq!(month(Lang::En, 12), "December");
        assert_eq!(weekday(Lang::En, 4), "Friday");
        assert!(!month(Lang::Zh, 1).is_ascii());
        assert_eq!(time_seconds(Lang::En, &t), "16:05:00");
        assert_eq!(time_with_seconds(Lang::Zh, "auto", &t), "16:05:00");
        assert_eq!(time_with_seconds(Lang::En, "24h", &t), "16:05:00");
        assert!(time_with_seconds(Lang::En, "12h", &t).starts_with("4:05:00"), "{}", time_with_seconds(Lang::En, "12h", &t));
        assert_eq!(numeric_date(Lang::En, t.date()), "12/4/2026");
        assert!(full_date(Lang::En, t.date()).contains("2026"));
        assert_eq!(medium_date(Lang::En, t.date()), "Fri, Dec 4");
        assert_eq!(clock(3725.0), "1:02:05");
        assert_eq!(clock(65.0), "01:05");
    }
}
