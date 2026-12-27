from lib import *
desk(); open_app("Google Chrome 2"); open_app("Google Chrome"); open_app("Microsoft Edge")
setup(BASE, PINS); p = start(wait=6); u.SetCursorPos(1180, 760); time.sleep(1); shot("before", (420, 0, 1500, 1080), 1, 88); list_windows()
x = place(5, 5, 7); r = Rec("preview", BOX)
glide(x, Y, 0.7); time.sleep(1.8); shot("popup", (420, 0, 1500, 1080), 1, 88)
glide(x - 160, 830, 0.5); time.sleep(1.0); glide(x + 160, 830, 0.5); time.sleep(0.9); click(); time.sleep(0.5); rest(); time.sleep(2)
glide(place(6, 5, 7), Y, 0.7); time.sleep(1.8); rest(); time.sleep(1.2)
r.stop(); shot("after", (420, 0, 1500, 1080), 1, 88); stop(p)
