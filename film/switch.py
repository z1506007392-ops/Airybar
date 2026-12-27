from lib import *
desk(); u.SetCursorPos(30, 300); time.sleep(1); shot("native", (420, 0, 1500, 1080)); shot("native-wide", None, 0.5, 80)
setup(BASE, PINS); p = start(wait=8); shot("airy", (420, 0, 1500, 1080)); stop(p)
for a, b in (("clear", 0.0), ("clear", 0.45), ("azure", 0.2)):
    setup(BASE, PINS, glassTint=a, glassFrostLevel=b); p = start(wait=6); shot(f"glass-{a}-{b}", (420, 930, 1500, 1080)); stop(p); time.sleep(1)
