from lib import *
desk(); open_app("Microsoft Edge"); open_app("Google Chrome"); u.SetCursorPos(30, 300)
TH = ["liquid-glass", "matte-glass", "transparent", "frost", "beige", "orange", "rose", "purple", "cobalt", "cerulean", "teal", "obsidian", "black"]
for i, t in enumerate(TH):
    setup(BASE, PINS, theme=t); p = start(wait=5 if i else 8); u.SetCursorPos(30, 300); time.sleep(0.5)
    if i == 0: shot("full", (420, 0, 1500, 1080))
    shot("th-" + t, (420, 930, 1500, 1080)); stop(p); time.sleep(1)
