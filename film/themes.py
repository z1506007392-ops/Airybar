from lib import *
desk(); open_app("Google Chrome"); open_app("Microsoft Edge"); u.SetCursorPos(30, 300)
TH = ["liquid-glass", "matte-glass", "transparent", "frost", "beige", "orange", "rose", "purple", "cobalt", "cerulean", "teal", "obsidian", "black"]
for i, t in enumerate(TH):
    setup(BASE, PINS, theme=t); p = start(wait=3.5 if i else 6); u.SetCursorPos(30, 300); time.sleep(0.5); shot("th-" + t, (420, 930, 1500, 1080)); stop(p); time.sleep(1)
    if i == 0: close_all(); open_app("Google Chrome"); open_app("Microsoft Edge")
