import base64, glob, hashlib, os
for p in sorted(glob.glob("upgrade-log/*.png")):
    b = open(p, "rb").read(); t = base64.b64encode(b).decode(); n = os.path.basename(p)
    for i in range(0, len(t), 16000): print("FILE", n, i // 16000, t[i:i + 16000])
    print("DONE", n, len(b), hashlib.sha256(b).hexdigest()[:16])
