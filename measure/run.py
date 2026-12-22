# Measuring branch only. Runs Lucent in several set-ups and prints what each thread costs.
import json, os, sqlite3, subprocess, sys, time, pathlib
import psutil
exes = {"dist": sys.argv[1], "release": sys.argv[2]}
out = pathlib.Path(sys.argv[3]); out.mkdir(exist_ok=True)
data = pathlib.Path(os.environ["APPDATA"]) / "lucent-obsidian"
WARM, RUN = 20, 40
full = [("apps","auto"),("search","2x1"),("media","2x1"),("claude","2x1"),("calendar","2x1"),("cpu","1x1"),("weather","2x1"),("volume","1x1"),("hidden-tray","auto"),("clock","1x1")]
lean = [w for w in full if w[0] not in ("media","claude")]
nocpu = [w for w in lean if w[0] != "cpu"]
def layout(ws): return json.dumps([{"instanceId": f"{w}-default", "widgetId": w, "span": s} for w, s in ws])
base = {"hasCompletedSetup": True, "launchAtLogin": False, "autoHideDock": False, "language": "zh", "schema": 99, "soundWave": False,
        "automations": {"preMeetingPause": {"enabled": False}, "renewalReminder": {"enabled": False}, "aiLimitWarning": {"enabled": False}, "aiReset": {"enabled": False}, "revenueMilestone": {"enabled": False}}}
S = []
def sc(name, exe="dist", ws=lean, scene=None, env=None, args=(), **st): S.append((name, exe, ws, scene, env or {}, list(args), {**base, "ecoMode": False, **st}))
LIVE = {"LUCENT_FORCE_LIVE": "1"}
G = dict(theme="liquid-glass")
sc("01 today-default solid idle", ws=full, soundWave=True, automations={})
sc("02 after-removal solid idle")
sc("03 after-removal, no cpu tile, solid idle", ws=nocpu)
sc("04 after-removal, lean telemetry, solid idle", env={"LUCENT_TELE_LEAN": "1"})
sc("05 glass idle", env=LIVE, ws=nocpu, **G)
sc("06 glass, brightness changes behind", env=LIVE, ws=nocpu, scene="pulse", **G)
sc("07 glass, brightness changes behind, eased-light capped", env={**LIVE, "LUCENT_LUM_CAP": "1"}, ws=nocpu, scene="pulse", **G)
sc("08 glass, brightness changes behind, eco", env=LIVE, ws=nocpu, scene="pulse", ecoMode=True, **G)
sc("09 glass, brightness changes behind, eco + capped", env={**LIVE, "LUCENT_LUM_CAP": "1"}, ws=nocpu, scene="pulse", ecoMode=True, **G)
sc("10 glass, stripes scroll behind", env=LIVE, ws=nocpu, scene="scroll", **G)
sc("11 glass, change elsewhere on screen", env=LIVE, ws=nocpu, scene="top", **G)
sc("12 solid, brightness changes behind", ws=nocpu, scene="pulse")
sc("13 glass still picture, brightness changes behind", env=LIVE, ws=nocpu, scene="pulse", captureVisible=True, **G)
sc("14 glass, pointer moving on the bar", env=LIVE, ws=nocpu, scene="hover", **G)
sc("15 release build: glass, brightness changes behind", exe="release", env=LIVE, ws=nocpu, scene="pulse", **G)
sc("16 release build: after-removal solid idle", exe="release")
def setup(settings, ws):
    data.mkdir(parents=True, exist_ok=True)
    db = sqlite3.connect(data / "lucent.db")
    db.execute("CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at INTEGER NOT NULL)")
    for k, v in (("settings", json.dumps(settings)), ("layout", layout(ws)), ("notch_hub_added", "1")):
        db.execute("INSERT OR REPLACE INTO kv VALUES (?,?,0)", (k, v))
    db.commit(); db.close()
rows = []
for name, exe, ws, scene, env, args, st in S:
    print("=====", name, flush=True)
    setup(st, ws)
    meter = out / (name[:2] + ".jsonl")
    meter.unlink(missing_ok=True)
    show = subprocess.Popen([sys.executable, str(pathlib.Path(__file__).with_name("scene.py")), scene]) if scene else None
    p = subprocess.Popen([exes[exe], *args], env={**os.environ, **env, "LUCENT_METER": str(meter)}, stderr=open(out / (name[:2] + ".err"), "w"))
    time.sleep(WARM)
    try:
        from PIL import ImageGrab
        ImageGrab.grab().save(out / (name[:2] + ".png"))
    except Exception as e: print("no screenshot", e)
    time.sleep(RUN + 6)
    procs = []
    for q in psutil.process_iter(["pid", "name", "cmdline"]):
        if (q.info["name"] or "").lower().startswith("lucent"):
            m = q.memory_info()
            procs.append((q.info["cmdline"][1:2], round(m.rss/2**20, 1), round(m.private/2**20, 1), round(sum(q.cpu_times()[:2]), 2), q.num_threads(), q.num_handles()))
    subprocess.run([exes[exe], "--quit"], timeout=30)
    if show: show.kill()
    try: p.wait(15)
    except Exception: p.kill()
    lines = [json.loads(l) for l in meter.read_text().splitlines()] if meter.exists() else []
    if len(lines) < 4:
        print("no measurements; exit", p.poll(), (out / (name[:2] + ".err")).read_text()[-1500:]); 
        log = data / "exit.log"
        if log.exists(): print(log.read_text(errors="replace")[-1500:])
        continue
    b = next(l for l in lines if l["at"] >= (WARM - 2) * 1000); a = lines[-1]
    secs = (a["at"] - b["at"]) / 1000
    was = {t[0]: t[2] for t in b["threads"]}
    th = {}
    for tid, n, us in a["threads"]:
        th[n or "(unnamed)"] = th.get(n or "(unnamed)", 0) + us - was.get(tid, 0)
    pct = {k: round(v / secs / 1e4, 3) for k, v in sorted(th.items(), key=lambda x: -x[1]) if v > 0}
    c = {k: a["counters"][k] - b["counters"][k] for k in a["counters"]}
    per = {k: round(v / secs, 2) for k, v in c.items() if v}
    r = {"name": name, "secs": secs, "cpu_total_pct_of_one_core": round(sum(pct.values()), 2), "threads": pct, "per_second": per, "first_show_ms": a["counters"]["first_show_ms"], "memory_mb": [round(x/2**20, 1) for x in a["memory"]], "processes": procs}
    rows.append(r)
    print(json.dumps(r, ensure_ascii=False, indent=1), flush=True)
(out / "summary.json").write_text(json.dumps(rows, ensure_ascii=False, indent=1), encoding="utf-8")
