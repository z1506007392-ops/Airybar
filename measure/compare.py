# Comparison build on the build machine: one whole run of it, then the same still picture through both ways.
import os, pathlib, subprocess, sys, time
import tkinter as tk
from PIL import Image, ImageChops, ImageGrab
exe = pathlib.Path(sys.argv[1]).resolve(); out = pathlib.Path("measure-out"); out.mkdir(exist_ok=True)
env = {**os.environ, "LUCENT_FORCE_LIVE": "1", "LUCENT_SAME_CARD": "1"}
def log():
    p = pathlib.Path(os.environ["APPDATA"]) / "lucent" / "exit.log"
    for q in (p, pathlib.Path(os.environ["APPDATA"]) / "lucent-obsidian" / "exit.log"):
        if q.exists(): print("---", q, "\n", q.read_text(errors="replace")[-2500:])
p = subprocess.Popen([str(exe)], env={**env, "LUCENT_COMPARE_AUTO": "1"})
for i in range(13):
    time.sleep(8)
    if p.poll() is not None: break
    ImageGrab.grab().save(out / f"run{i:02}.png")
print("exit", p.wait(120))
r = exe.with_name("玻璃对比结果.txt")
sys.stdout.reconfigure(encoding="utf-8")
print(r.read_text(encoding="utf-8-sig") if r.exists() else "NO RESULT")
print("left running:", subprocess.run('tasklist | findstr /i airybar', shell=True, capture_output=True, text=True).stdout)
log()
# the same still backdrop, old and new
root = tk.Tk(); root.overrideredirect(True); W, H = root.winfo_screenwidth(), root.winfo_screenheight()
root.geometry(f"{W}x{H*3//4}+0+{H - H*3//4}")
c = tk.Canvas(root, width=W, height=H, highlightthickness=0); c.pack()
cols = ["#ff5a3c", "#f4f4f4", "#5ab432", "#281e1e", "#288ce6", "#f0c814", "#b43ca0", "#c8c8f0"]
for x in range(0, W, 60): c.create_rectangle(x, 0, x + 60, H, fill=cols[x // 60 % 8], width=0)
for y in range(0, H, 48): c.create_line(0, y, W, y, fill="#ffffff", width=3)
def spin(t):
    end = time.time() + t
    while time.time() < end: root.update(); time.sleep(0.01)
shots = {}
for name, mode in (("old", 1), ("new", 0), ("old2", 1)):
    d = out.resolve() / ("still-" + name); d.mkdir(exist_ok=True); (d / "mode").write_text(str(mode))
    root.attributes("-topmost", False); root.lift(); spin(1)
    b = subprocess.Popen([str(exe), "--compare-bar"], env={**env, "LUCENT_COMPARE_STILL": "1", "LUCENT_COMPARE_DIR": str(d), "LUCENT_COMPARE_PARENT": str(os.getpid())})
    spin(14)
    shots[name] = ImageGrab.grab().convert("RGB"); shots[name].save(out / f"still-{name}.png")
    print(name, "taken / on the card / drawn:", (d / "stats").read_text())
    subprocess.run([str(exe), "--quit"]); spin(2)
for a, b in (("old", "old2"), ("old", "new")):
    diff = ImageChops.difference(shots[a], shots[b])
    h = diff.convert("L").histogram()
    print(a, "against", b, ": box", diff.getbbox(), "largest", max(i for i, n in enumerate(h) if n), "pixels off by more than 2:", sum(h[3:]))
    diff.point(lambda v: min(255, v * 20)).save(out / f"diff-{a}-{b}.png")
import base64, io
def show(name, im):
    b = io.BytesIO(); im.convert("RGB").save(b, "JPEG", quality=60); s = base64.b64encode(b.getvalue()).decode()
    print("IMG", name, len(s))
    for i in range(0, len(s), 4000): print("B64", name, s[i:i + 4000])
runs = sorted(out.glob("run*.png"))
for f in (runs[1], runs[-1]): show(f.stem, Image.open(f))
for n in ("old", "new"): show("still-" + n, shots[n].crop((0, H - 180, W, H)))
show("diff", Image.open(out / "diff-old-new.png").crop((0, H - 180, W, H)))
