from lib import *
desk(2, "d1.jpg"); dpi()
SP = json.dumps([{"name": q["name"], "path": q["target"], "iconKey": q["iconKey"]} for q in PINS] + [{"name": n, "path": S32 + "\\" + e, "iconKey": S32 + "\\" + e} for n, e in (("任务管理器", "Taskmgr.exe"), ("截图工具", "SnippingTool.exe"))])
slow(6)
setup(BASE, PINS[:3], kv={"start_pins": SP}); p = start(wait=10); u.SetCursorPos(1130, 900); time.sleep(8)
w = 53 + 44 * 3 + 146; sx = round(960 + 1.5 * (-w / 2 + 11 + 21))
r = Rec("search", (230, 0, 1080, 1080)); r.mark("go"); nap(0.2); glide(sx, Y, 0.4); nap(0.08); r.mark("open"); click(); nap(0.7); shot("menu", (230, 0, 1310, 1080), 1, 88)
glide(1255, 640, 0.3); r.mark("type-app"); typing("画图", 0.16 * S); time.sleep(1.5); nap(0.7); shot("hit", (230, 0, 1310, 1080), 1, 88)
r.mark("clear"); key(8); nap(0.08); key(8); nap(0.25)
r.mark("type-sum"); typing("128*6.5", 0.09 * S); time.sleep(1.5); nap(1.0); shot("sum", (230, 0, 1310, 1080), 1, 88)
r.mark("end"); r.stop(); stop(p)
P = PINS[:3]; WD = [("apps", "auto"), ("weather", "2x1"), ("cpu", "1x1"), ("ram", "1x1"), ("clock", "1x1")]
setup(WD, P, **WEATHER); p = start(wait=15); u.SetCursorPos(1150, 840); time.sleep(4); shot("bar", (380, 900, 1540, 1080))
r = Rec("weather", (380, 0, 1160, 1080)); r.mark("go"); nap(0.2); glide(888, Y, 0.45); nap(0.1); r.mark("click"); click(); nap(1.4); shot("fly", (380, 0, 1540, 1080), 1, 88); r.mark("end"); r.stop(); stop(p)
