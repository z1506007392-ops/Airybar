from lib import *
desk(); u.SetCursorPos(30, 300); time.sleep(1); shot("native", (420, 0, 1500, 1080), 1, 92)
setup(BASE, PINS); r = Rec("switch", BOX, mouse=0); time.sleep(1); log("launch"); p = start(wait=5); r.stop(); shot("airy", (420, 0, 1500, 1080), 1, 92); stop(p)
for a, b, ws in (("azure", 0.0, 1), ("clear", 0.0, 1), ("clear", 0.45, 1)):
    setup(BASE, PINS, glassTint=a, glassFrostLevel=b); p = start(wait=4); shot(f"glass-{a}-{b}", (420, 930, 1500, 1080)); stop(p); time.sleep(1)
