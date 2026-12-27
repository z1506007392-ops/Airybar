from lib import *
desk(); P = PINS[:4]
seq = [("clock", "1x1")]
for i, w in enumerate([None, ("weather", "2x1"), ("pomodoro", "2x1"), ("cpu", "1x1")]):
    if w: seq.insert(len(seq) - 1, w)
    setup([("apps", "auto")] + seq, P, **WEATHER); p = start(wait=12 if i else 6); u.SetCursorPos(1180, 700); time.sleep(0.5); shot(f"w{i}", (420, 900, 1500, 1080))
    if i < 3: stop(p); time.sleep(1)
im = ImageGrab.grab()
r = Rec("widgets", BOX); glide(1060, Y, 0.7); time.sleep(0.4); click(); time.sleep(2.2); shot("fly1", (420, 0, 1500, 1080), 1, 88); key(0x1B); time.sleep(1); glide(1180, Y, 0.5); time.sleep(0.3); click(); time.sleep(2); shot("fly2", (420, 0, 1500, 1080), 1, 88); key(0x1B); time.sleep(1); rest(); time.sleep(1); r.stop(); stop(p)
log("picker"); screen(1920, 1080, 0); setup([("apps", "auto"), ("clock", "1x1")], P, **WEATHER); p = start("--open-picker", wait=8); shot("picker", None, 1, 85); list_windows("picker"); stop(p)
p = start("--open-settings", "appearance", wait=6); shot("settings", None, 1, 88); stop(p)
