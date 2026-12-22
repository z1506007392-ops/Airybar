//! Toasts for results that come back as events: a failed act, an ejected drive.

use lucent_core::i18n::{Lang, ui, ui_dyn, ui_fill};
use serde_json::Value;

use crate::toast::Toast;
use crate::widgets::data::text;

/// The act's code name in Simplified Chinese: the failure toast read « volume失败 », half English. No dictionary has
/// these names yet; the other languages keep the code name, as before.
fn act_name_zh(lang: Lang, what: &str) -> Option<&'static str> {
    if lang != Lang::Zh {
        return None;
    }
    Some(match what {
        "launcher" => "启动器",
        "floating picture" => "悬浮图片",
        "wifi" => "Wi-Fi",
        "wifi page" => "Wi-Fi 页面",
        "volume" => "调整音量",
        "run as administrator" => "以管理员身份运行",
        "open" => "打开",
        "open path" => "打开路径",
        "desktop" => "桌面",
        "new desktop" => "新建桌面",
        "brightness" => "调整亮度",
        "uninstall" => "卸载",
        "tray icon" => "托盘图标",
        "task view" => "任务视图",
        "start image" => "开始按钮图片",
        "show player" => "显示播放器",
        "settings" => "设置",
        "seek" => "调整播放进度",
        "recent" => "最近打开",
        "radio" => "无线开关",
        "power" => "电源操作",
        "paste" => "粘贴",
        "output device" => "切换输出设备",
        "notifications" => "通知",
        "notification" => "通知",
        "note" => "保存笔记",
        "mute" => "静音",
        "microphone" => "麦克风",
        "media" => "媒体控制",
        "liner" => "Liner",
        "launch" => "启动应用",
        "launch game" => "启动游戏",
        "keyboard layout" => "切换键盘布局",
        "image frame" => "图片相框",
        "hotspot" => "热点",
        "folder picture" => "文件夹图片",
        "event" => "添加日程",
        "dark mode" => "深色模式",
        "copy" => "复制",
        "battery saver" => "省电模式",
        "app volume" => "调整应用音量",
        "app mute" => "应用静音",
        "app icon" => "应用图标",
        "eject" => "弹出",
        _ => return None,
    })
}

pub fn from_event(topic: &str, v: &Value, usb: &Value, lang: Lang) -> Option<Toast> {
    match topic {
        "act:failed" => {
            let what = text(v, "what");
            // The act's code name, in the UI language when it has one.
            let action = ui_dyn(lang, &format!("act.{what}")).or_else(|| act_name_zh(lang, what)).unwrap_or(what);
            Some(Toast::new(format!("act-{what}"), "warning", ui_fill(lang, "sysmenu.failed", &[("action", action)]), Some(text(v, "error").to_string())))
        }
        "usb:ejected" => {
            let id = text(v, "id");
            let drive = usb.as_array().into_iter().flatten().find(|d| text(d, "id") == id).map(|d| {
                let label = [text(d, "label"), ui(lang, "usb.drive")].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
                format!("{label} ({})", text(d, "letter"))
            });
            Some(match v.get("error").and_then(Value::as_str) {
                None => Toast::new(format!("usb-{id}"), "success", ui(lang, "usb.safe"), drive),
                Some("Device is currently in use") => Toast::new(format!("usb-{id}"), "warning", ui(lang, "usb.inUse"), drive),
                Some(e) => Toast::new(format!("usb-{id}"), "warning", ui_fill(lang, "sysmenu.failed", &[("action", ui(lang, "usb.eject"))]), Some(e.to_string())),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn eject_results_name_the_drive() {
        let usb = json!([{ "id": "USB\\1", "letter": "E:", "label": "KEY" }]);
        let ok = from_event("usb:ejected", &json!({ "id": "USB\\1", "error": null }), &usb, Lang::En).unwrap();
        assert_eq!((ok.kind.as_deref(), ok.subtitle.as_deref()), (Some("success"), Some("KEY (E:)")));
        let busy = from_event("usb:ejected", &json!({ "id": "USB\\1", "error": "Device is currently in use" }), &usb, Lang::En).unwrap();
        assert_eq!(busy.kind.as_deref(), Some("warning"));
        let failed = from_event("act:failed", &json!({ "what": "volume", "error": "no device" }), &Value::Null, Lang::En).unwrap();
        assert_eq!(failed.title, "volume failed");
        let zh = from_event("act:failed", &json!({ "what": "volume", "error": "no device" }), &Value::Null, Lang::Zh).unwrap();
        assert_eq!(zh.title, "调整音量失败");
    }
}
