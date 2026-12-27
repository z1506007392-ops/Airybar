from lib import *
desk(3, "d1.jpg", (300, 20, 560, 360)); dpi(); u.SetCursorPos(30, 300); time.sleep(1); shot("native", (0, 780, 1920, 1080)); shot("native-full", None, 0.5, 85)
open_app("Microsoft Edge"); open_app("Google Chrome"); u.SetCursorPos(30, 300); cover("d1.jpg")
TH = ["liquid-glass", "matte-glass", "transparent", "frost", "beige", "orange", "rose", "purple", "cobalt", "cerulean", "teal", "obsidian", "black"]
for i, t in enumerate(TH):
    setup(BASE, PINS, theme=t, size="96"); p = start(wait=5 if i else 9); u.SetCursorPos(30, 300); time.sleep(0.6)
    if i == 0: shot("full", None, 0.5, 85)
    shot("th-" + t, (0, 860, 1920, 1080)); stop(p); time.sleep(1)
for w in ("d2", "d3", "d4"):
    wallpaper(HERE / (w + ".jpg")); cover(w + ".jpg"); setup(BASE, PINS, size="96"); p = start(wait=7); u.SetCursorPos(30, 300); time.sleep(0.6); shot("wall-" + w, (0, 860, 1920, 1080)); stop(p); time.sleep(1)
