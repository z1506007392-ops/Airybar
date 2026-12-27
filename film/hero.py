from lib import *
desk(3, "d1.jpg", (300, 20, 560, 360)); dpi(); u.SetCursorPos(30, 300)
slow(8); setup(BASE, PINS, size="96"); p = start(wait=12); u.SetCursorPos(1150, 700); time.sleep(5); shot("rest", (0, 780, 1920, 1080))
r = Rec("wave", (0, 780, 1920, 300)); r.mark("go"); nap(0.15)
glide(hplace(0, 7, 7) - 40, HY, 0.35); r.mark("sweep"); glide(hplace(6, 7, 7) + 20, HY, 1.3); r.mark("back"); glide(hplace(2, 7, 7), HY, 0.7); r.mark("off"); glide(1150, 700, 0.35); nap(0.4); r.mark("end"); r.stop()
r = Rec("jump", (0, 780, 1920, 300)); r.mark("go"); nap(0.2)
r.mark("edge"); glide(hplace(2, 7, 7), HY, 0.4); nap(0.1); r.mark("edge-click"); click(); nap(0.12); glide(1150, 700, 0.35); wait_window("旅行相册"); r.mark("edge-open"); nap(1.0); time.sleep(2)
r.mark("chrome"); glide(hplace(1, 6, 7), HY, 0.4); nap(0.1); r.mark("chrome-click"); click(); nap(0.12); glide(1150, 700, 0.35); wait_window("本周计划"); r.mark("chrome-open"); nap(1.0); time.sleep(2)
r.mark("end"); r.stop(); shot("open", (0, 0, 1920, 1080), 0.5, 85); shot("opened", (0, 780, 1920, 1080)); stop(p); log(open("stderr.txt").read()[-800:])
