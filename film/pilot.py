from lib import *
subprocess.run([FF, "-hide_banner", "-version"])
desk()
setup(BASE, PINS); p = start(); u.SetCursorPos(1180, 760); time.sleep(1); shot("bar0", (420, 900, 1500, 1080))
r = Rec("sweep", BOX); y = Y
glide(place(0, 7, 7), y, 0.6); glide(place(6, 7, 7), y, 1.6); time.sleep(0.5); rest(); time.sleep(0.6)
log("click edge"); glide(place(2, 7, 7), y, 0.6); time.sleep(0.15); click(); time.sleep(0.12); rest(); time.sleep(6); list_windows("edge")
log("click chrome"); glide(place(1, 6, 7), y, 0.6); time.sleep(0.15); click(); time.sleep(0.12); rest(); time.sleep(6); shot("two", (420, 0, 1500, 1080), 1, 88); list_windows("both")
log("close"); h = u.GetForegroundWindow(); l, t, rr, b = rect(h); log("front", title(h), l, t, rr, b); glide(rr - 34, t + 24, 0.6); time.sleep(0.2); click(); time.sleep(3)
r.stop(); stop(p); log(open("stderr.txt").read()[-1500:])
