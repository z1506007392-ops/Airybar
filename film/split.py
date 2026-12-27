from lib import *
desk(); slow(8)
setup(BASE, PINS); p = start(wait=10); u.SetCursorPos(1150, 840); time.sleep(4); shot("bar0", (420, 900, 1500, 1080))
r = Rec("split", BOX); r.mark("go"); nap(0.3)
r.mark("edge"); glide(place(2, 7, 7), Y, 0.55); nap(0.12); r.mark("edge-click"); click(); nap(0.15); glide(1150, 900, 0.45); wait_window("旅行相册"); r.mark("edge-open"); nap(1.2); time.sleep(2)
r.mark("chrome"); glide(place(1, 6, 7), Y, 0.55); nap(0.12); r.mark("chrome-click"); click(); nap(0.15); glide(1150, 900, 0.45); wait_window("本周计划"); r.mark("chrome-open"); nap(1.3); time.sleep(2)
h = u.GetForegroundWindow(); l, t, rr, b = rect(h); log("front", title(h), l, t, rr, b)
r.mark("close"); glide(rr - 34, t + 24, 0.6); nap(0.15); r.mark("close-click"); click(); nap(1.2); r.mark("end")
r.stop(); stop(p); log(open("stderr.txt").read()[-1500:])
