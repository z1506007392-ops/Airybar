# Filming branch only, never merge: drives the real Airybar on a clean cloud Windows and records it.
import base64, ctypes, ctypes.wintypes as wt, hashlib, io, json, os, pathlib, sqlite3, subprocess, sys, threading, time, winreg
from PIL import Image, ImageGrab
sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
u = ctypes.windll.user32
ctypes.windll.shcore.SetProcessDpiAwareness(2)
EXE = sys.argv[1]
HERE = pathlib.Path(__file__).parent
OUT = pathlib.Path("out"); OUT.mkdir(exist_ok=True)
data = pathlib.Path(os.environ["APPDATA"]) / "airybar"
W = os.environ["WINDIR"]; PF = os.environ["ProgramFiles"]; PF86 = os.environ["ProgramFiles(x86)"]; LOCAL = os.environ["LOCALAPPDATA"]
T0 = time.perf_counter()
def log(*a): print("OUT %.3f" % (time.perf_counter() - T0), *a)

class DEVMODE(ctypes.Structure):
    _fields_ = [("name", wt.WCHAR * 32), ("a", wt.WORD * 4), ("fields", wt.DWORD), ("pos", wt.LONG * 2), ("o", wt.DWORD * 2), ("c", ctypes.c_short * 5), ("form", wt.WCHAR * 32), ("logpix", wt.WORD), ("bpp", wt.DWORD), ("w", wt.DWORD), ("h", wt.DWORD), ("flags", wt.DWORD), ("hz", wt.DWORD), ("rest", wt.DWORD * 8)]
def modes():
    s = set(); i = 0; d = DEVMODE(); d.a[2] = ctypes.sizeof(DEVMODE)
    while u.EnumDisplaySettingsW(None, i, ctypes.byref(d)): s.add((d.w, d.h, d.hz)); i += 1
    return sorted(s)
def screen(w, h, steps):
    d = DEVMODE(); d.a[2] = ctypes.sizeof(DEVMODE); d.fields = 0x180000; d.w, d.h = w, h
    log("mode", w, h, "->", u.ChangeDisplaySettingsW(ctypes.byref(d), 0)); time.sleep(1)
    log("scale", u.SystemParametersInfoW(0x009F, steps, None, 1)); time.sleep(3)
def wallpaper(path):
    p = str(pathlib.Path(path).resolve()); log("wallpaper", u.SystemParametersInfoW(20, 0, p, 3)); time.sleep(1)
def reg(root, path, name, val):
    with winreg.CreateKeyEx(root, path, 0, winreg.KEY_WRITE) as k:
        winreg.SetValueEx(k, name, 0, winreg.REG_DWORD if isinstance(val, int) else winreg.REG_SZ, val)

def cls(h):
    b = ctypes.create_unicode_buffer(128); u.GetClassNameW(h, b, 128); return b.value
def title(h):
    b = ctypes.create_unicode_buffer(256); u.GetWindowTextW(h, b, 256); return b.value
def pid(h):
    q = wt.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(q)); return q.value
def rect(h):
    r = wt.RECT(); u.GetWindowRect(h, ctypes.byref(r)); return r.left, r.top, r.right, r.bottom
def tops(visible=True):
    found = []
    @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def cb(h, _):
        if not visible or u.IsWindowVisible(h): found.append(h)
        return True
    u.EnumWindows(cb, 0); return found
def list_windows(note=""):
    for h in tops():
        t = title(h)
        if t: log("win", note, h, cls(h), repr(t), rect(h), pid(h))
def clean_desktop():
    u.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(1), 3)  # animations on
    for h in tops():
        if cls(h) in ("CASCADIA_HOSTING_WINDOW_CLASS", "ConsoleWindowClass", "CabinetWClass", "#32770"): u.ShowWindow(h, 0); log("hidden", cls(h), repr(title(h)))
def icons_off():
    reg(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideIcons", 1)
    # A tidy Windows taskbar for the « before » picture: no search box, no task view.
    reg(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Search", "SearchboxTaskbarMode", 0)
    reg(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowTaskViewButton", 0)
def explorer_restart():
    subprocess.run(["taskkill", "/f", "/im", "explorer.exe"], capture_output=True); time.sleep(3)
    if not any(cls(h) == "Shell_TrayWnd" for h in tops()): subprocess.Popen([W + r"\explorer.exe"])
    time.sleep(6)

def setup(ws, pins, kv={}, **st):
    data.mkdir(parents=True, exist_ok=True)
    s = {"hasCompletedSetup": True, "launchAtLogin": False, "autoHideDock": False, "language": "zh", "schema": 99, "theme": "liquid-glass", "ecoMode": False, "captureVisible": True, "startButtonWidth": 1.0, **st}
    db = sqlite3.connect(data / "lucent.db")
    db.execute("CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at INTEGER NOT NULL)")
    lay = json.dumps([{"instanceId": f"{w}-default", "widgetId": w, "span": z} for w, z in ws])
    for k, v in {"settings": json.dumps(s), "layout": lay, "pinned_apps": json.dumps(pins), **kv}.items():
        db.execute("INSERT OR REPLACE INTO kv VALUES (?,?,0)", (k, v))
    db.commit(); db.close()
def bars(p): return [h for h in tops() if pid(h) == p.pid and cls(h) == "LucentObsidianDock"]
S = 1.0  # how many times slower the take runs
def slow(n):
    global S
    S = float(n)
def nap(t): time.sleep(t * S)
def start(*args, wait=4):
    p = subprocess.Popen([EXE, *args], stderr=open("stderr.txt", "a"), env={**os.environ, "USERNAME": "Airybar", "FILM_SPEED": str(1 / S)})
    for _ in range(60):
        if bars(p): break
        time.sleep(0.2)
    time.sleep(wait); log("bar", [rect(h) for h in bars(p)]); return p
def stop(p):
    subprocess.run([EXE, "--quit"], timeout=30)
    try: p.wait(10)
    except Exception: p.kill()

def emit(path, name=None):
    b = pathlib.Path(path).read_bytes(); name = name or pathlib.Path(path).name; t = base64.b64encode(b).decode()
    for i in range(0, len(t), 16000): print("FILE", name, i // 16000, t[i:i + 16000])
    log("file", name, len(b), hashlib.sha256(b).hexdigest()[:16])
def shot(name, box=None, scale=1.0, q=0):
    im = ImageGrab.grab(box).convert("RGB")
    if scale != 1: im = im.resize((int(im.width * scale), int(im.height * scale)), Image.LANCZOS)
    p = OUT / (name + (".jpg" if q else ".png")); im.save(p, **({"quality": q} if q else {})); emit(p)

FF = os.environ.get("FFMPEG", "ffmpeg")
class Rec:
    """Records a part of the screen, the cursor drawn in."""
    how = None
    def __init__(self, name, box, fps=30, mouse=0):
        PTR.clear(); PTR.append((time.time(), *pos(), 0)); self.marks = []
        self.box = box; self.name, (x, y, w, h) = name, box
        self.path = OUT / (name + ".mkv")
        ways = {"dd": ["-init_hw_device", "d3d11va", "-filter_complex", f"ddagrab=framerate={fps}:video_size={w}x{h}:offset_x={x}:offset_y={y}:draw_mouse={mouse}:dup_frames=0,hwdownload,format=bgra"],
                "gdi": ["-f", "gdigrab", "-framerate", str(fps), "-draw_mouse", str(mouse), "-offset_x", str(x), "-offset_y", str(y), "-video_size", f"{w}x{h}", "-i", "desktop"]}
        for how in ("gdi",):
            lf = OUT / (name + "." + how + ".log")
            self.p = subprocess.Popen([FF, "-hide_banner", "-y", "-loglevel", "info", *ways[how], "-fps_mode", "passthrough", "-c:v", "libx264rgb", "-preset", "ultrafast", "-crf", "8", "-threads", "2", str(self.path)], stdin=subprocess.PIPE, stderr=open(lf, "w"))
            time.sleep(2.5); self.lf = lf
            if self.p.poll() is None: Rec.how = how; break
            log("rec failed", how, lf.read_text(errors="replace")[-900:])
        log("rec", name, Rec.how, "started")
    def mark(self, n): self.marks.append((time.time(), n)); log("mark", n)
    def stop(self, crf=12, send=True):
        time.sleep(0.5)
        try: self.p.communicate(b"q", timeout=60)
        except Exception as e: log("rec stop", e); return
        log("rec", self.name, "stopped"); log("rec log", self.lf.read_text(errors="replace")[-400:].replace("\r", "\n").strip().splitlines()[-2:])
        import re
        t0 = float(re.search(r"start: ([0-9.]+)", self.lf.read_text(errors="replace"))[1])
        j = OUT / (self.name + ".json"); j.write_text(json.dumps({"S": S, "box": self.box, "ptr": [(round(a - t0, 3), x, y, d) for a, x, y, d in PTR], "marks": [(round(a - t0, 3), n) for a, n in self.marks]})); emit(j)
        if send:
            m = OUT / (self.name + ".mp4")
            r = subprocess.run([FF, "-hide_banner", "-y", "-loglevel", "error", "-i", str(self.path), "-fps_mode", "passthrough", "-c:v", "libx264", "-pix_fmt", "yuv444p", "-preset", "medium", "-crf", str(crf), str(m)], capture_output=True, text=True)
            log("enc", r.returncode, r.stderr[-300:]); emit(m)

HK = 3.5  # the bar at its largest height setting (96) on a 175 % screen
def hplace(i, shelf, total, tail=146): return round(960 + (place(i, shelf, total, tail) - 960) / K * HK)
HY = 1080 - 101
COV = None
def cover(name):
    global COV
    if COV: COV.kill()
    COV = subprocess.Popen([sys.executable, str(HERE / "cover.py"), str(HERE / name)]); time.sleep(3)
def dpi(): log("dpi", u.GetDpiForSystem(), [u.GetDpiForWindow(h) for h in tops()][:3])
def pos():
    p = wt.POINT(); u.GetCursorPos(ctypes.byref(p)); return p.x, p.y
PTR = []
def at(x, y): u.SetCursorPos(x, y); PTR.append((time.time(), x, y, 0))
def glide(x, y, t=0.6):
    """The pointer moves like a hand: eased, on a slight arc."""
    import math
    t *= S; x0, y0 = pos(); a = time.perf_counter(); d = math.hypot(x - x0, y - y0); nx, ny = (-(y - y0) / d, (x - x0) / d) if d else (0, 0)
    while True:
        k = min(1, (time.perf_counter() - a) / t); e = k * k * k * (k * (6 * k - 15) + 10); b = math.sin(math.pi * e) * d * 0.04
        at(round(x0 + (x - x0) * e + nx * b), round(y0 + (y - y0) * e + ny * b))
        u.mouse_event(1, 0, 0, 0, 0)
        if k >= 1: break
        time.sleep(0.004 if S == 1 else 0.02)
def click(hold=0.07): PTR.append((time.time(), *pos(), 1)); u.mouse_event(2, 0, 0, 0, 0); time.sleep(hold); u.mouse_event(4, 0, 0, 0, 0)
def key(vk, up=None):
    if up is None: u.keybd_event(vk, 0, 0, 0); time.sleep(0.04); u.keybd_event(vk, 0, 2, 0)
    else: u.keybd_event(vk, 0, 2 if up else 0, 0)
class KI(ctypes.Structure): _fields_ = [("vk", wt.WORD), ("scan", wt.WORD), ("flags", wt.DWORD), ("time", wt.DWORD), ("extra", ctypes.c_size_t)]
class INP(ctypes.Structure): _fields_ = [("type", wt.DWORD), ("ki", KI), ("pad", ctypes.c_byte * 8)]
def typing(s, gap=0.12):
    for c in s:
        for f in (4, 6):
            i = INP(1, KI(0, ord(c), f, 0, 0)); u.SendInput(1, ctypes.byref(i), ctypes.sizeof(INP))
        time.sleep(gap)

# ---- the set
CHROME = PF + r"\Google\Chrome\Application\chrome.exe"; EDGE = PF86 + r"\Microsoft\Edge\Application\msedge.exe"; FIREFOX = PF + r"\Mozilla Firefox\firefox.exe"
S32 = W + r"\System32"; DEMO = pathlib.Path(r"C:\demo")
def lnk(path, exe, args="", icon=None):
    final = pathlib.Path(path); path = DEMO / "tmp.lnk"  # the script host only writes plain names
    q = lambda t: "'" + str(t).replace("'", "''") + "'"
    subprocess.run(["powershell", "-NoProfile", "-Command", f"$s=(New-Object -ComObject WScript.Shell).CreateShortcut({q(path)});$s.TargetPath={q(exe)};$s.Arguments={q(args)};$s.Save()"], check=True)
    os.replace(path, final)
def web(exe, prof, page, x, y, w, h):
    return f'--no-first-run --no-default-browser-check --disable-sync --hide-crash-restore-bubble --lang=zh-CN --user-data-dir={DEMO}\\{prof} --app=file:///C:/demo/{page}.html --window-position={x},{y} --window-size={w},{h}'
def pin(n, target, exe=None, icon=None): return {"target": str(target), "name": n, "iconKey": icon or exe or str(target), "exe": exe or str(target)}
def desk(steps=2, wall="wall.jpg", win=None):
    """A clean Chinese-time desktop: wallpaper, no icons, no console, demo pages, the browsers' first run done."""
    import shutil
    subprocess.run(["tzutil", "/s", "China Standard Time"])
    clean_desktop(); icons_off(); wallpaper(HERE / wall); screen(1920, 1080, steps); explorer_restart(); clean_desktop()
    shutil.copytree(HERE / "demo", DEMO, dirs_exist_ok=True)
    lnk(DEMO / "Google Chrome.lnk", CHROME, web(CHROME, "c", "plan", *(win or (350, 175, 640, 420))))
    lnk(DEMO / "Google Chrome 2.lnk", CHROME, web(CHROME, "c", "read", 300, 145, 640, 420))
    lnk(DEMO / "Microsoft Edge.lnk", EDGE, web(EDGE, "e", "photos", *(win or (295, 130, 640, 420))))
    sm = pathlib.Path(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs")
    for n, e in (("画图", "mspaint"), ("计算器", "win32calc"), ("记事本", "notepad")): lnk(sm / (n + ".lnk"), S32 + "\\" + e + ".exe")
    for l in ("Google Chrome", "Microsoft Edge"): os.startfile(DEMO / (l + ".lnk"))
    time.sleep(12); list_windows("warm"); close_all()
def close_all():
    for h in tops():
        if cls(h) in ("Chrome_WidgetWin_1", "CabinetWClass", "Notepad", "MozillaWindowClass"): u.PostMessageW(h, 0x10, 0, 0)
    time.sleep(2)
    for n in ("chrome.exe", "msedge.exe", "notepad.exe", "firefox.exe"): subprocess.run(["taskkill", "/f", "/im", n], capture_output=True)
    time.sleep(1)
def open_app(l, wait=5): os.startfile(DEMO / (l + ".lnk")); time.sleep(wait)
PINS = [pin("文件资源管理器", W + r"\explorer.exe"), pin("Google Chrome", DEMO / "Google Chrome.lnk", CHROME), pin("Microsoft Edge", DEMO / "Microsoft Edge.lnk", EDGE), pin("Firefox", FIREFOX), pin("记事本", S32 + r"\notepad.exe"), pin("计算器", S32 + r"\win32calc.exe"), pin("画图", S32 + r"\mspaint.exe")]
K, Y = 1.5, 1080 - 58
def place(i, shelf, total, tail=146):
    """The i-th app icon's centre: `shelf` closed ones, the divider, the open ones."""
    split = 15 if 0 < shelf < total else 0
    w = 53 + 44 * total + tail + split
    return round(960 + K * (-w / 2 + 53 + 21 + 44 * i + (split if i >= shelf else 0)))
BOX = (420, 0, 1080, 1080)
WEATHER = {"providers": {"weatherLatitude": 31.2304, "weatherLongitude": 121.4737, "weatherCity": "上海", "weatherFahrenheit": False}}
BASE = [("apps", "auto"), ("clock", "1x1")]
def rest(x=1150, y=840, t=0.5): glide(x, y, t)
def wait_window(name, limit=20):
    a = time.time()
    while time.time() - a < limit:
        if any(title(h) == name for h in tops()): return
        time.sleep(0.05)
