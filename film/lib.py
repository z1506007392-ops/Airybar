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
def start(*args, wait=4):
    p = subprocess.Popen([EXE, *args], stderr=open("stderr.txt", "a"), env={**os.environ, "LUCENT_FORCE_LIVE": "1"})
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
    def __init__(self, name, box, fps=60, mouse=1):
        self.name, (x, y, w, h) = name, box
        self.path = OUT / (name + ".mkv")
        src = f"ddagrab=framerate={fps}:video_size={w}x{h}:offset_x={x}:offset_y={y}:draw_mouse={mouse}:dup_frames=0"
        self.p = subprocess.Popen([FF, "-hide_banner", "-y", "-loglevel", "info", "-f", "lavfi", "-i", src + ",hwdownload,format=bgra", "-fps_mode", "passthrough", "-c:v", "libx264rgb", "-preset", "ultrafast", "-crf", "8", "-threads", "2", str(self.path)], stdin=subprocess.PIPE, stderr=open(OUT / (name + ".log"), "w"))
        time.sleep(2.5); log("rec", name, "started")
    def stop(self, crf=14, send=True):
        time.sleep(0.5); self.p.communicate(b"q", timeout=60); log("rec", self.name, "stopped")
        t = (OUT / (self.name + ".log")).read_text(errors="replace"); log("rec log", t[-600:].replace("\r", "\n").strip().splitlines()[-4:])
        if send:
            m = OUT / (self.name + ".mp4")
            r = subprocess.run([FF, "-hide_banner", "-y", "-loglevel", "error", "-i", str(self.path), "-fps_mode", "passthrough", "-c:v", "libx264", "-pix_fmt", "yuv444p", "-preset", "slow", "-crf", str(crf), str(m)], capture_output=True, text=True)
            log("enc", r.returncode, r.stderr[-300:]); emit(m)

def pos():
    p = wt.POINT(); u.GetCursorPos(ctypes.byref(p)); return p.x, p.y
def glide(x, y, t=0.6):
    """The pointer moves like a hand: eased, on a slight arc."""
    import math
    x0, y0 = pos(); a = time.perf_counter(); d = math.hypot(x - x0, y - y0); nx, ny = (-(y - y0) / d, (x - x0) / d) if d else (0, 0)
    while True:
        k = min(1, (time.perf_counter() - a) / t); e = k * k * k * (k * (6 * k - 15) + 10); b = math.sin(math.pi * e) * d * 0.04
        u.SetCursorPos(round(x0 + (x - x0) * e + nx * b), round(y0 + (y - y0) * e + ny * b))
        u.mouse_event(1, 0, 0, 0, 0)
        if k >= 1: break
        time.sleep(0.004)
def click(hold=0.07): u.mouse_event(2, 0, 0, 0, 0); time.sleep(hold); u.mouse_event(4, 0, 0, 0, 0)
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
