from lib import *
desk(); open_app("Google Chrome 2"); open_app("Google Chrome"); open_app("Microsoft Edge"); slow(8)
setup(BASE, PINS); p = start(wait=10); u.SetCursorPos(1150, 900); time.sleep(4); list_windows()
x = place(5, 5, 7); r = Rec("preview", BOX); r.mark("go"); nap(0.25)
glide(x, Y, 0.55); r.mark("on"); nap(1.1); shot("popup", (420, 0, 1500, 1080), 1, 88)
glide(x - 160, 830, 0.45); nap(0.55); glide(x + 160, 830, 0.45); nap(0.4); r.mark("click"); click(); time.sleep(1.5); r.mark("switched"); nap(0.3); glide(x + 330, 640, 0.5); nap(0.8)
r.mark("end"); r.stop(); shot("after", (420, 0, 1500, 1080), 1, 88); stop(p)
