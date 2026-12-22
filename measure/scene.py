# What moves on screen while Lucent is measured.
import ctypes, math, sys, time, tkinter as tk
kind = sys.argv[1]
root = tk.Tk(); root.overrideredirect(True)
w, h = root.winfo_screenwidth(), root.winfo_screenheight()
if kind == "top": root.geometry(f"{w}x{h//3}+0+0")
else: root.geometry(f"{w}x{h//2}+0+{h - h//2}")
c = tk.Canvas(root, width=w, height=h, highlightthickness=0, bg="#446688"); c.pack()
bars = [c.create_rectangle(x, 0, x + 40, h, fill="#ddeeff", width=0) for x in range(-80, w + 80, 80)]
if kind == "pulse":
    for b in bars: c.delete(b)
t0 = time.time()
def step():
    t = time.time() - t0
    if kind in ("pulse", "top"):
        v = int(127 + 120 * math.sin(t * 2.0)); c.configure(bg=f"#{v:02x}{v:02x}{v:02x}")
    elif kind == "scroll":
        for i, b in enumerate(bars): x = -80 + i * 80 + (t * 200) % 80; c.coords(b, x, 0, x + 40, h)
    elif kind == "jump":
        v = 40 if int(t / 3) % 2 else 215; c.configure(bg=f"#{v:02x}{v:02x}{v:02x}")
    elif kind == "rest":
        if t < 1: ctypes.windll.user32.SetCursorPos(w // 2, h - 40)
    elif kind == "beside":
        ctypes.windll.user32.SetCursorPos(int(w/2 + 200 * math.sin(t * 2)), h - 110 + int(3 * math.sin(t * 9)))
    elif kind == "hover":
        ctypes.windll.user32.SetCursorPos(int(w/2 + 200 * math.sin(t * 2)), h - 40)
    root.after(10, step)
step(); root.mainloop()
