# Measuring branch only: real pictures of Settings, and what the window costs.
import ctypes, ctypes.wintypes as wt, json, os, pathlib, sqlite3, subprocess, sys, time
import psutil
from PIL import ImageGrab
u = ctypes.windll.user32
ctypes.windll.shcore.SetProcessDpiAwareness(2)
before, after, out = sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3])
data = pathlib.Path(os.environ["APPDATA"]) / "airybar"

class DEVMODE(ctypes.Structure):
    _fields_ = [("name", wt.WCHAR * 32), ("a", wt.WORD * 4), ("fields", wt.DWORD), ("pos", wt.LONG * 2), ("o", wt.DWORD * 2), ("c", ctypes.c_short * 5), ("form", wt.WCHAR * 32), ("logpix", wt.WORD), ("bpp", wt.DWORD), ("w", wt.DWORD), ("h", wt.DWORD), ("rest", wt.DWORD * 10)]
def modes():
    i, seen = 0, set()
    while True:
        d = DEVMODE(); d.a[2] = ctypes.sizeof(DEVMODE)
        if not u.EnumDisplaySettingsW(None, i, ctypes.byref(d)): return sorted(seen)
        seen.add((d.w, d.h)); i += 1
def screen(w, h):
    d = DEVMODE(); d.a[2] = ctypes.sizeof(DEVMODE); d.fields = 0x180000; d.w, d.h = w, h
    print("mode", w, h, "->", u.ChangeDisplaySettingsW(ctypes.byref(d), 0))
def scale(steps):
    print("scale +", steps, "->", u.SystemParametersInfoW(0x009F, steps, None, 1)); time.sleep(3)

def setup(**st):
    data.mkdir(parents=True, exist_ok=True)
    s = {"hasCompletedSetup": True, "launchAtLogin": False, "autoHideDock": False, "language": "zh", "schema": 99, "theme": "frost", "ecoMode": False, "dockAllMonitors": True, **st}
    db = sqlite3.connect(data / "lucent.db")
    db.execute("CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at INTEGER NOT NULL)")
    ws = [("apps", "auto"), ("hidden-tray", "auto"), ("clock", "1x1")]
    lay = json.dumps([{"instanceId": f"{w}-default", "widgetId": w, "span": z} for w, z in ws])
    for k, v in (("settings", json.dumps(s)), ("layout", lay)):
        db.execute("INSERT OR REPLACE INTO kv VALUES (?,?,0)", (k, v))
    db.commit(); db.close()

def window(pid):
    found = []
    @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def cb(h, _):
        b = ctypes.create_unicode_buffer(64); u.GetClassNameW(h, b, 64)
        p = wt.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == pid and b.value == "LucentObsidianSettings" and u.IsWindowVisible(h): found.append(h)
        return True
    u.EnumWindows(cb, 0)
    return found[0] if found else None

def start(exe, *args):
    err = open(out / "stderr.txt", "a")
    p = subprocess.Popen([exe, "--keep-taskbar", *args], stderr=err)
    if "--open-settings" in args:
        for _ in range(60):
            if window(p.pid): break
            time.sleep(0.5)
        else: print("no Settings window")
    time.sleep(6)
    return p
def stop(exe, p):
    subprocess.run([exe, "--quit"], timeout=30)
    try: p.wait(15)
    except Exception: p.kill()
def rect(h):
    r = wt.RECT(); u.GetWindowRect(h, ctypes.byref(r)); return r.left, r.top, r.right, r.bottom
def click(x, y):
    u.SetCursorPos(int(x), int(y)); time.sleep(0.15); u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.05); u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.2)
def shot(p, name, z):
    h = window(p.pid)
    if not h: return print("no window for", name)
    l, t, r, b = rect(h); pad = 23 * z
    u.SetCursorPos(int(l + pad + 300 * z), int(t + pad + 4)); time.sleep(1.2)
    ImageGrab.grab((int(l + pad - 12 * z), int(t + pad - 12 * z), int(r - pad + 12 * z), int(b - pad + 12 * z))).save(out / f"{name}.png")

PAGES = ["appearance", "dock", "widgets", "modules", "system", "keys", "performance", "advanced", "about"]
def tour(tag, look, z, pages=range(9)):
    setup(settingsLook=look, autoTheme="windows", dayTheme="frost", nightTheme="liquid-glass")
    p = start(after, "--open-settings", "appearance")
    h = window(p.pid)
    if h:
        l, t, r, b = rect(h); pad = 23 * z
        print(tag, look, "window", l, t, r, b, "dpi", u.GetDpiForWindow(h))
        for n in pages:
            click(l + pad + 100 * z, t + pad + (105 + 18 + 38 * n + (15 if n > 3 else 0)) * z)
            shot(p, f"{tag}-{look}-{n}-{PAGES[n]}", z)
    stop(after, p)

def cost(p, secs):
    q = psutil.Process(p.pid); a = sum(q.cpu_times()[:2]); time.sleep(secs); b = sum(q.cpu_times()[:2]); m = q.memory_info()
    return {"cpu_pct_of_one_core": round((b - a) / secs * 100, 2), "private_mb": round(m.private / 2**20, 1), "working_set_mb": round(m.rss / 2**20, 1), "handles": q.num_handles(), "threads": q.num_threads()}

print("modes", modes())
best = [m for m in modes() if m[0] <= 2560]
screen(1920, 1080); time.sleep(3)
rows = []
for turn in range(2):
    for name, exe in (("before", before), ("after", after)):
        setup()
        p = start(exe); rows.append({"what": f"{name}: bar only", **cost(p, 15)}); stop(exe, p)
        p = start(exe, "--open-settings", "appearance"); time.sleep(4)
        rows.append({"what": f"{name}: Settings open, nothing moving", **cost(p, 15)})
        if turn == 0: shot(p, f"cost-{name}", 1)
        h = window(p.pid)
        if h:
            u.PostMessageW(h, 0x0010, 0, 0); time.sleep(4)
            rows.append({"what": f"{name}: Settings closed again", **cost(p, 6)})
        stop(exe, p)
for r in rows: print(json.dumps(r))
(out / "cost.json").write_text(json.dumps(rows, indent=1))
for look in ("light", "dark"): tour("100", look, 1)
big = max((m for m in modes()), key=lambda m: m[0] * m[1]); print("biggest", big)
if big[0] > 1920: screen(*big); time.sleep(3)
for steps in (3, 4, 2):
    scale(steps)
    setup(settingsLook="light"); p = start(after, "--open-settings", "appearance"); h = window(p.pid)
    z = u.GetDpiForWindow(h) / 96 if h else 0; stop(after, p); print("steps", steps, "gives", z)
    if z > 1.2:
        for look in ("light", "dark"): tour(f"{int(z*100)}", look, z, (0, 2, 3))
        break
