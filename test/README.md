# test/ — generated checks for this patch

Everything created for the Airybar (then Lucent Obsidian) work of 2026-12-12 (performance + the six requested
changes) lives here, next to the app's own unit tests (those stay inside the modules they test,
per the project's convention).

| File | What it does |
| --- | --- |
| `dock-behavior.ps1` | Checks the dock rule: with a normal window in front the bar stays, with a maximized one it leaves, back again when restored. Expected: `VISIBLE, VISIBLE, HIDDEN, VISIBLE`. |
| `dock-state.ps1` | Lists the app's top-level windows (class, rect, visibility) and prints which one is the dock. |
| `dock-thumbnail.ps1` | Shows a window through a DWM thumbnail (the dock presents with DirectComposition, which GDI screen captures miss — this tool exists to prove that, screenshots of the app's own UI are not reliable). |
| `PERFORMANCE.md` | The measurements, the diagnosis and the fix. |
| `*.png` | Captures taken while checking the items (not kept in the repository: run a script to take one). |

## The perf log

`LUCENT_PERF=1` makes the app append to `%APPDATA%\airybar\perf.log`:

```
dock dock on NVIDIA GeForce RTX 5070 (DiscreteGpu) choice=Auto scanout=Some((4318, 12036))
bar widgets=search,apps,hidden-tray,volume,clock
bar dock shown=true visible=true auto_hidden=false full=false peek=false frame=32x16 ... slide=0.00
dock dock render 16.3ms
```

Nothing is written unless the variable is set, and nothing is sent anywhere.
