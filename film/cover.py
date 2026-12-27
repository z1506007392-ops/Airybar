# The rented Windows prints its edition in the corner of the desktop: this lays the same piece of wallpaper over it, under the bar.
import ctypes, sys, tkinter as tk
from PIL import Image, ImageTk
ctypes.windll.shcore.SetProcessDpiAwareness(2)
r = tk.Tk(); r.overrideredirect(True); x, y = 1320, 860; r.geometry(f"{1920 - x}x{1080 - y}+{x}+{y}")
im = ImageTk.PhotoImage(Image.open(sys.argv[1]).convert("RGB").resize((1920, 1080)).crop((x, y, 1920, 1080)))
tk.Label(r, image=im, bd=0, highlightthickness=0).pack()
def low(): ctypes.windll.user32.SetWindowPos(int(r.frame(), 16), 1, 0, 0, 0, 0, 0x13); r.after(400, low)
r.after(100, low); r.mainloop()
