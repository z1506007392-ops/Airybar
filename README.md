<img src="docs/icon.png" width="96" alt="Airybar 图标">

# Airybar

用来替换 Windows 10 / 11 自带任务栏的轻量任务栏，中文名「轻栏」。原生 Rust 程序，不带浏览器内核。

Airybar 基于 [Lucent-Obsidian](https://github.com/Ayoub-Yone/Lucent-Obsidian)（MIT 许可，作者 Ayoub-Yone）修改而来，方向是精简：去掉用不上的功能，减少占用。

## 能做什么

**任务栏**

- 固定的应用和已打开的应用分两边放，中间一条分隔线：固定的应用打开后移到另一边，关掉后回到原位。想让图标固定不动，可以在设置里关掉。
- 悬停看窗口预览，可以直接在预览里切换和关闭窗口。
- 把快捷方式（`.lnk`、`.url`）、程序（`.exe`）或文件夹从桌面拖到栏上就能固定。原文件要留在原处。
- 栏可以放在屏幕的上、下、左、右，悬浮或铺满整条边，可以自动隐藏，也可以每个屏幕各放一条。
- 全屏应用和游戏在前台时自动让开；开着游戏模式时，会同时降低自己的占用。

**开始菜单、搜索和切换窗口**

- 自己的开始菜单，按 Windows 键打开；想用回 Windows 的也可以在设置里关掉。
- 搜索应用、文件和 Windows 设置，也能直接算数、换算单位和汇率。
- 自己的 Alt+Tab 切换器，带实时窗口预览，同样可以关掉。

**小组件**，用得上的才放到栏上：

| 类别 | 有哪些 |
|---|---|
| 系统 | CPU、内存、GPU、CPU 温度、网速、占用最高的应用、可用空间、电池、外设电量 |
| 控制 | 音量、亮度、麦克风、Wi-Fi、快捷开关、键盘布局、虚拟桌面、弹出 USB、隐藏的托盘图标 |
| 效率 | 待办、快速笔记、番茄钟、剪贴板历史、通知、文件架、应用文件夹 |
| 其他 | 时钟、世界时钟、秒表、天气、日出日落、最近打开、快速文件夹 |

**外观**

- 13 套主题：玻璃、石纹和纯色，可以按白天黑夜自动切换。
- 开始按钮能换成自己的图片或 GIF。
- 界面有简体中文和英文。

## 安装

需要 64 位的 Windows 10 或 11。实时玻璃效果要 Windows 10 2004 或更新的版本，旧一些的系统显示磨砂效果。

1. 打开 [Releases 页](https://github.com/z1506007392-ops/Airybar/releases/latest)，在 Assets 里下载 `Airybar_<版本>_x64-setup.exe`，然后运行。不需要管理员权限。
2. 安装包没有签名，SmartScreen 弹出提醒时，点「更多信息」，再点「仍要运行」。
3. 装好后栏会出现在屏幕底部。

**随时按 `Ctrl + Alt + Shift + R`，就能恢复 Windows 自带的任务栏。**

### 从 Lucent Obsidian 或 Lucent 升级

直接运行安装包。旧版会被关掉并卸载，设置、固定的应用、小组件和图片在第一次启动时自动搬过来。搬完并确认能正常打开后，旧版留下的设置文件夹、缓存和登记也会一起清掉。没搬成功就保留旧的，下次启动再试。

### 更新

Airybar 每天向 GitHub 查一次有没有新版本，有就弹个提示。点「更新」，它会下载安装包、核对、覆盖安装，再重新打开，设置都保留；点「以后再说」，三天后再提醒。不点就不会下载。下载失败或安装包不对时，现在的版本照常能用，也可以去下载页手动装。

- 随时手动检查：「设置 › 关于 › 检查更新」。不想要提醒，关掉同一页的「有新版本时提醒我」。
- 1.0.4 和更早的版本没有这个功能，要在 Releases 页下载新的安装包，手动覆盖安装一次。手动安装时换了文件夹，旧文件夹里的程序会删掉。
- 核对的是 GitHub 公布的文件大小和 SHA-256，能挡住下载不完整、损坏或途中被换掉的文件。安装包没有签名，所以挡不住有人盗用发布者的 GitHub 账号发版本。

## 卸载

在 Windows 的「设置 › 应用」里找到 Airybar，点卸载，Windows 任务栏会恢复原样。

设置默认会保留，以后重装还能接着用。不想留，就在卸载页勾选「同时清除我的设置」：主题、固定的应用、小组件、待办和笔记（`%APPDATA%\airybar`）会一起删掉，无法恢复。「文档」里的 `Airybar` 文件夹不会动。

## 隐私

- 没有统计，也不上传数据，设置和笔记都只存在 `%APPDATA%\airybar`。
- 会联网的只有三处：天气（[Open-Meteo](https://open-meteo.com)）、搜索里的汇率换算（[Frankfurter](https://frankfurter.dev)）和检查更新（GitHub，可以关掉）。检查更新时只会发出当前的版本号，和任何网站一样，GitHub 能看到来访的 IP 地址。
- 剪贴板历史里固定住的内容会原样（不加密）存进 `%APPDATA%\airybar` 的 `lucent.db`，密码之类的内容请不要固定。
- 拖进文件架的文字会存成文本文件，放在“文档”里的 `Airybar` 文件夹，卸载时不会删除。
- 打开“在管理员应用上方也可用”时，会经 Windows 授权把一个小助手放进 `C:\Program Files\Airybar Keys`；关掉它或正常卸载时一并移除。

## 自己编译

需要 Windows 10 / 11 x64、Rust stable（MSVC），打安装包还要 NSIS 3。

```powershell
cargo test --workspace
cargo run --release -p lucent-app
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1
```

编译结果在 `C:\BuildCache\lucent-optimized`（见 `.cargo/config.toml`）。代码内部的模块仍叫 `lucent-*`，沿用原项目的名字。

图标只有一张原图 `design/app-icon.png`，换掉它再运行 `python scripts/gen_icon.py`，各个尺寸和开始按钮上的羽毛会一起更新。

## 被杀毒软件误报？

没有签名的程序有时会被误报。下面是程序用到的敏感系统接口和用途：

| 接口 | 用途 |
|---|---|
| DXGI 桌面复制、`WDA_EXCLUDEFROMCAPTURE` | 玻璃主题要显示栏后面的画面。画面只在内存里，不保存也不发送。 |
| `SetWinEventHook` | 知道哪个窗口在最前面，好给全屏游戏让位。 |
| `SetWindowsHookEx` | 键盘：Windows 键和 Alt+Tab，不记录按键。鼠标：只在开启「双击桌面隐藏图标」时使用。 |
| `SendInput` | 粘贴剪贴板历史、切换虚拟桌面和 Windows 键。 |
| `AddClipboardFormatListener` | 剪贴板历史，会跳过密码管理器复制的内容。 |

程序不读写其他程序的内存，也不注入代码。

## 许可和致谢

[MIT 许可](LICENSE)，原版权归 Ayoub-Yone 所有。原项目的贡献者和用到的开源库见 [CREDITS.md](CREDITS.md)。
