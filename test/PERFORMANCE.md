# Bar defaults — analysis and measurements

Base: Lucent Obsidian 3.0.10. Measured on a desktop with an Intel i5-12400F (6C/12T), 32 GB of RAM and an
NVIDIA GeForce RTX 5070, Windows 11 build 26300, one 2560×1440 screen at 100 %.

## 1. A desktop PC no longer shows a power tile

The battery tile read « plugged in » forever on a machine with no battery. `power::has_battery()`
(`GetSystemPowerStatus`, `BATTERY_FLAG_NO_BATTERY`) now drives the widget, the starter recipes and the
settings migration (revision 11).

## 2. Network speed is off by default

Revision 11 turns the « Réseau » module off for existing installs, a fresh install starts with it off, and
the « Win 11 strip » recipe no longer includes it. Settings › Modules adds it back.

## 3. The dock leaves the screen only for a maximized window

« Seulement sur le bureau » used to hide the bar as soon as any app window had focus. It now hides only while
the window in front is maximized or covers the screen; auto-hide, fullscreen and game mode keep their own
rules. `test/dock-behavior.ps1` checks the four states:

```
baseline (desktop/other):  VISIBLE
normal window in front:    VISIBLE   (was HIDDEN before)
maximized window in front: HIDDEN
restored window in front:  VISIBLE
```

## 4. Settings › System › Advanced › GPU: automatic / integrated / discrete

A forced `wgpu::DeviceType` is tried first; the scan-out match, the other adapters and Windows' software
renderer stay behind it as fallbacks, so a driver that refuses the chosen card still gives a bar. The docks
rebuild on the chosen adapter at once, and the row shows the adapter really in use. On the test machine (no iGPU) forcing « integrated » falls back to the RTX 5070 without
failing, and « discrete » uses it.

## Notes

* The app's whole UI presents through DirectComposition, so GDI screenshots and DWM thumbnails of its own
  windows come back empty; the checks above read the app's own state (`perf.log`) and window visibility
  instead. `test/dock-thumbnail.ps1` demonstrates the capture limitation.
* `cargo test --workspace` passes.
