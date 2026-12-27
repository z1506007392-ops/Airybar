from lib import *
import glob
log("modes", modes()); log("cpu", os.cpu_count())
C = {"chrome": PF + r"\Google\Chrome\Application\chrome.exe", "edge": PF86 + r"\Microsoft\Edge\Application\msedge.exe", "firefox": PF + r"\Mozilla Firefox\firefox.exe", "notepad": W + r"\System32\notepad.exe",
     "calc": W + r"\System32\calc.exe", "win32calc": W + r"\System32\win32calc.exe", "mspaint": W + r"\System32\mspaint.exe", "7zip": PF + r"\7-Zip\7zFM.exe", "wmp": PF + r"\Windows Media Player\wmplayer.exe", "taskmgr": W + r"\System32\Taskmgr.exe", "wordpad": PF + r"\Windows NT\Accessories\wordpad.exe", "snip": W + r"\System32\SnippingTool.exe"}
for g in (PF + r"\Microsoft VS Code\Code.exe", LOCAL + r"\Programs\*\*.exe", PF + r"\*\*.exe", PF86 + r"\*\*.exe"): log("glob", glob.glob(g)[:60])
C = {k: v for k, v in C.items() if os.path.exists(v)}; log("have", C)
clean_desktop(); icons_off(); wallpaper(HERE / "wall.jpg"); screen(1920, 1080, 2); explorer_restart(); clean_desktop(); list_windows("start")
shot("native-taskbar", None, 0.5, 85)
def pin(n, p): return {"target": p, "name": n, "iconKey": p, "exe": p}
pins = [pin("文件资源管理器", W + r"\explorer.exe")] + [pin(k, v) for k, v in C.items()]
setup([("apps", "auto"), ("clock", "1x1")], pins); p = start(); u.SetCursorPos(30, 300); time.sleep(1); shot("all-pins", None, 0.5, 85); stop(p)
pins = [pin("文件资源管理器", W + r"\explorer.exe"), pin("Google Chrome", C["chrome"]), pin("Microsoft Edge", C["edge"]), pin("记事本", C["notepad"])]
for th in ("liquid-glass", "frost"):
    setup([("apps", "auto"), ("clock", "1x1")], pins, theme=th); p = start(); u.SetCursorPos(500, 700)
    l, t, r, b = rect(bars(p)[0]); log("bar", l, t, r, b)
    rec = Rec("sweep-" + th, (420, 220, 1080, 860)); y = 1080 - 58
    glide(700, y, 0.6); glide(1250, y, 1.6); time.sleep(0.6); glide(760, y, 1.2); time.sleep(0.8)
    log("open notepad"); subprocess.Popen([C["notepad"]]); time.sleep(3); log("close notepad"); subprocess.run(["taskkill", "/f", "/im", "notepad.exe"], capture_output=True); time.sleep(2.5)
    if th == "frost": key(0x5B); time.sleep(2.5); shot("start-menu", None, 0.5, 85)
    rec.stop(crf=20); stop(p)
log(open("stderr.txt").read()[-1500:])
