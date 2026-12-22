"""The stones and the glass of the Start button, from the user's renders in design/obsidian/.

- assets/stones/<id>.jpg: the stone of each app-icon theme, a 1760 x 88 slab. The Start button shows its middle,
  more of it as it widens.
- assets/capsules/<id>-capsule.png: the glass capsule in that stone's tint, shortened to the icon's proportions
  (only its straight middle is cut: both ends stay as rendered).
Prints the bar colour of each theme (`matte` in ui/theme.rs).

Run: python scripts/gen_obsidian.py
"""

import glob
import os

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "design", "obsidian")
APP = os.path.join(ROOT, "crates", "lucent-app")
STONE_CENTRE = 0.26  # the part of the render in the slab's middle: what a square button shows
RIM_RADII = [0.3, 0.35, 0.4, 0.45, 0.5]  # squircle to pill: `GLASS_RIMS` in widgets/brand.rs
THEMES = ["obsidian", "cobalt", "purple", "teal", "frost", "rose", "orange", "cerulean", "beige"]


def load(name: str) -> Image.Image:
    return Image.open(glob.glob(os.path.join(SRC, name + ".*"))[0]).convert("RGB")


def bar_colour(rgb: np.ndarray) -> np.ndarray:
    """The stone's own body colour: the mean of its lit half (the mean of everything is nearly black)."""
    px = rgb.reshape(-1, 3)
    lum = px @ [0.2126, 0.7152, 0.0722]
    c = px[lum >= np.median(lum)].mean(axis=0)
    # Mid tones (beige) go down until white text reads at 6:1; a light stone (frost) takes dark ink instead.
    contrast = lambda v: 1.05 / (((v / 255) ** 2.2) @ [0.2126, 0.7152, 0.0722] + 0.05)
    while 2.5 < contrast(c) < 6:
        c = c * 0.98
    return c


def stone(rgb: np.ndarray) -> Image.Image:
    """One long slab (20:1) that never shows the same motif twice. The render only holds one motif, so the slab walks
    through it: a window of under half its height drifts up and down and bends along the way, at unrelated periods."""
    src = rgb[:632].astype(np.float64)
    # The render already loops, bar a small step in tone: that step is spread out on both sides. Never a crossfade,
    # which mixes two shifted parts of the stone and reads as a cut.
    step = src[:, :3].mean(axis=1) - src[:, -3:].mean(axis=1)
    step = np.apply_along_axis(lambda c: np.convolve(np.pad(c, 12, mode="edge"), np.ones(25) / 25, "valid"), 0, step)[:, None, :]
    ramp = np.linspace(0.5, 0, 120)[None, :, None]
    src[:, :120] -= step * ramp
    src[:, -120:] += step * ramp[:, ::-1]
    src = np.clip(src, 0, 255)
    h, w = src.shape[:2]
    oh, ow, zoom = 256, 5120, 0.44
    y, x = np.mgrid[0:oh, 0:ow].astype(np.float64)
    x = x - ow / 2
    y = y / oh - 0.5
    s = x / oh  # along the slab, in button heights
    u = STONE_CENTRE * w + s * h * zoom + h * (0.16 * np.sin(s * 0.83) + 0.10 * np.sin(s * 1.93 + y * 1.6))
    v = h * (0.5 + y * zoom + 0.17 * np.sin(s * 0.47 + 0.6) + 0.09 * np.sin(s * 1.21 + 2.0))
    v = np.clip(v, 0, h - 1.001)
    u += 0.7 * (v - h / 2)  # the render has two upright soft edges: leaned over, they run with the veins
    u0, v0 = np.floor(u), np.floor(v)
    fu, fv = (u - u0)[..., None], (v - v0)[..., None]
    a, b, c = u0.astype(int) % w, (u0.astype(int) + 1) % w, v0.astype(int)
    out = (src[c, a] * (1 - fu) + src[c, b] * fu) * (1 - fv) + (src[c + 1, a] * (1 - fu) + src[c + 1, b] * fu) * fv
    return Image.fromarray(out.round().astype(np.uint8)).resize((1760, 88), Image.LANCZOS)  # under 2x the button's px: no mips, hairlines would dot


def capsule(tint: np.ndarray) -> Image.Image:
    """1024 px tile canvas: contact shadow, smoked body, then the render's light as alpha (it sits on black)."""
    src = load("capsule").crop((98, 242, 1247, 514))
    h = src.height
    mid = 2 * h - 2 * 200
    left, right = src.crop((0, 0, 200, h)), src.crop((src.width - 200, 0, src.width, h))
    centre = src.crop((src.width // 2 - mid // 2, 0, src.width // 2 + mid // 2, h))
    short = Image.new("RGB", (400 + mid, h))
    short.paste(left, (0, 0))
    short.paste(centre, (200, 0))
    short.paste(right, (200 + mid, 0))
    w = 737
    short = short.resize((w, round(h * w / short.width)), Image.LANCZOS)
    x, y = (1024 - w) // 2, (1024 - short.height) // 2

    light = np.zeros((1024, 1024))
    light[y:y + short.height, x:x + w] = np.asarray(short.convert("L")) / 255
    light = np.clip((light - 0.07) / 0.93, 0, 1)  # the render's dark centre is not quite black
    light = np.clip(light * 1.15, 0, 1)

    mask = Image.new("L", (1024, 1024), 0)
    ImageDraw.Draw(mask).rounded_rectangle((x + 5, y + 5, x + w - 6, y + short.height - 6), short.height // 2 - 5, fill=255)
    shadow = np.asarray(mask.filter(ImageFilter.GaussianBlur(26)).transform((1024, 1024), Image.AFFINE, (1, 0, 0, 0, 1, -22))) / 255 * 0.42
    body = np.asarray(mask.filter(ImageFilter.GaussianBlur(1.5))) / 255
    dark = shadow * (1 - body) + 0.20 * body

    # Highlights stay near white and take a third of the stone's hue.
    hue = tint / max(tint.max(), 1)
    colour = 0.67 + 0.33 * hue
    a = light + dark * (1 - light)
    rgb = colour * 255 * (light / np.maximum(a, 1e-4))[..., None]
    out = Image.fromarray(np.dstack([rgb, a * 255]).round().astype(np.uint8), "RGBA")
    # Resample premultiplied, so the edges do not darken.
    return out.convert("RGBa").resize((256, 256), Image.LANCZOS).convert("RGBA")


def white(alpha: np.ndarray) -> Image.Image:
    """White light of that alpha (0..1)."""
    a = np.clip(alpha, 0, 1)
    return Image.fromarray(np.dstack([np.full(a.shape, 255), a * 255]).round().astype(np.uint8), "LA")


def sd_tile(x: np.ndarray, y: np.ndarray, r: float) -> np.ndarray:
    """Signed distance to a unit tile with corner radius r: sd_round_box of ui.wgsl."""
    t = min(max((0.5 - r) / (0.528 * r), 0), 1)
    n, k = 2 + 3 * t, r * (1 + 0.528 * t)
    qx, qy = np.abs(x) - 0.5 + k, np.abs(y) - 0.5 + k
    corner = k * ((np.maximum(qx, 0) / k) ** n + (np.maximum(qy, 0) / k) ** n + 1e-12) ** (1 / n)
    return corner + np.minimum(np.maximum(qx, qy), 0) - k


def normal(x: np.ndarray, y: np.ndarray, r: float) -> tuple[np.ndarray, np.ndarray]:
    e = 1e-3
    gx, gy = sd_tile(x + e, y, r) - sd_tile(x - e, y, r), sd_tile(x, y + e, r) - sd_tile(x, y - e, r)
    m = np.maximum(np.hypot(gx, gy), 1e-9)
    return gx / m, gy / m


def rounded(rim: Image.Image, r: float) -> Image.Image:
    """The rim bent onto a tile of corner radius r: each point keeps its depth under the edge and its direction from
    the centre."""
    n = rim.width
    y, x = (np.mgrid[0:n, 0:n] + 0.5) / n - 0.5
    d = sd_tile(x, y, r)
    nx, ny = normal(x, y, r)
    a = np.arctan2(y - ny * d, x - nx * d)
    lo, hi = np.zeros_like(a), np.full_like(a, 0.8)
    for _ in range(24):
        mid = (lo + hi) / 2
        out = sd_tile(mid * np.cos(a), mid * np.sin(a), RIM_RADII[0]) > 0
        lo, hi = np.where(out, lo, mid), np.where(out, mid, hi)
    bx, by = lo * np.cos(a), lo * np.sin(a)
    mx, my = normal(bx, by, RIM_RADII[0])
    u, v = np.clip((bx + mx * d + 0.5) * n - 0.5, 0, n - 1.001), np.clip((by + my * d + 0.5) * n - 0.5, 0, n - 1.001)
    src = np.asarray(rim).astype(np.float64)[..., 3]
    i, j = v.astype(int), u.astype(int)
    f, g = v - i, u - j
    al = (src[i, j] * (1 - g) + src[i, j + 1] * g) * (1 - f) + (src[i + 1, j] * (1 - g) + src[i + 1, j + 1] * g) * f
    return white(al / 255 * ((d < 0.004) & (d > -0.12))).convert("RGBA")


def glass_rim() -> Image.Image:
    """The rim of the glass tile alone: its light on black is its alpha. The veins and the reflection of its middle are
    dropped, the button draws its own at any width."""
    img = load("glass-tile").crop((146, 146, 879, 879))
    n = img.width
    lum = np.asarray(img.convert("L")) / 255
    m = 46
    inner = Image.new("L", (n, n), 0)
    ImageDraw.Draw(inner).rounded_rectangle((m, m, n - m, n - m), 130, fill=255)
    keep = 1 - np.asarray(inner.filter(ImageFilter.GaussianBlur(12))) / 255
    return white(np.clip((lum - 0.05) / 0.95, 0, 1) * 1.25 * keep).convert("RGBA")


def glass_veins() -> Image.Image:
    """The frost slab's veins as light: what stands out of its own surroundings, over a trace of its broad tones."""
    lum = stone(np.asarray(load("frost"))).convert("L")
    f = np.asarray(lum) / 255
    fine = f - np.asarray(lum.filter(ImageFilter.GaussianBlur(7))) / 255
    broad = (f - f.min()) / (f.max() - f.min())
    return white(np.clip(fine, 0, 1) * 3.2 + 0.10 * broad ** 2)


def main() -> None:
    os.makedirs(os.path.join(APP, "assets", "stones"), exist_ok=True)
    for t in THEMES:
        rgb = np.asarray(load(t))
        c = bar_colour(rgb)
        stone(rgb).save(os.path.join(APP, "assets", "stones", t + ".jpg"), quality=90, subsampling=0)
        capsule(c).save(os.path.join(APP, "assets", "capsules", t + "-capsule.png"), optimize=True)
        print(t, "#%02X%02X%02X" % tuple(int(round(v)) for v in c))
    glass_veins().save(os.path.join(APP, "assets", "stones", "liquid-glass.png"), optimize=True)
    rim = glass_rim()
    for i, r in enumerate(RIM_RADII):
        bent = rounded(rim, r).convert("RGBa").resize((128, 128), Image.LANCZOS).convert("RGBA")
        bent.save(os.path.join(APP, "assets", "capsules", f"glass-rim-{i}.png"), optimize=True)


if __name__ == "__main__":
    main()
