from lib import *
desk(); P = PINS[:3]
WD = [("apps", "auto"), ("weather", "2x1"), ("cpu", "1x1"), ("ram", "1x1"), ("clock", "1x1")]
WB = (380, 0, 1160, 1080)
slow(6); setup(WD, P, **WEATHER); p = start(wait=15); u.SetCursorPos(1150, 840); time.sleep(4); shot("bar", (380, 900, 1540, 1080))
r = Rec("weather", WB); r.mark("go"); nap(0.2); glide(888, Y, 0.55); nap(0.1); r.mark("click"); click(); nap(1.6); shot("fly", (380, 0, 1540, 1080), 1, 88); r.mark("end"); r.stop(); stop(p)
