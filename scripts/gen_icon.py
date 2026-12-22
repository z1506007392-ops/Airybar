"""The Airybar icon, everywhere it shows, from one picture: design/app-icon.png (a feather over a taskbar, on a tile of
see-through glass; transparent around it).

- crates/lucent-app/resources/airybar.ico: the exe, the tray, the shortcuts, the installer and the uninstaller.
- crates/lucent-app/assets/mark.png: the feather alone, for the Start button and the setup guide, which have tiles of
  their own.
- docs/icon.png: the README.

Run: python scripts/gen_icon.py [preview.png]   (the preview shows every size on a light and a dark background)
"""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APP = os.path.join(ROOT, "crates", "lucent-app")
SIZES = [256, 128, 64, 48, 40, 32, 24, 20, 16]


def resize(img: Image.Image, w: int, h: int) -> Image.Image:
    """Resampled premultiplied, so the edges do not darken."""
    return img.convert("RGBa").resize((w, h), Image.LANCZOS).convert("RGBA")


def tile(img: Image.Image, margin: float) -> Image.Image:
    """The square around the glass tile, `margin` of its side added all around. The shadow fades out before the edge."""
    a = np.asarray(img)[..., 3]
    n = img.width
    # The tile's outline: past half of the shadow's alpha, on the middle row and column.
    xs, ys = np.flatnonzero(a[n // 2] > 60), np.flatnonzero(a[:, n // 2] > 60)
    side = max(xs[-1] - xs[0], ys[-1] - ys[0]) + 1
    m = round(side * margin)
    x, y = (xs[0] + xs[-1] - side) // 2 - m, (ys[0] + ys[-1] - side) // 2 - m
    out = np.asarray(img.crop((x, y, x + side + 2 * m, y + side + 2 * m))).copy()
    if m:
        v, u = np.mgrid[0 : len(out), 0 : len(out)] + 0.5
        edge = np.minimum(np.minimum(u, v), len(out) - np.maximum(u, v))
        out[..., 3] = (out[..., 3] * np.clip(edge / m, 0, 1)).round()
    return Image.fromarray(out)


def small(img: Image.Image, size: int) -> Image.Image:
    """An .ico frame. Under 48 px the tile fills the square, and what the scaling blurs is sharpened back."""
    im = resize(tile(img, 0.03 if size >= 48 else 0.0), size, size)
    if size >= 48:
        return im
    alpha = im.getchannel("A")
    im = im.convert("RGBa")
    im = Image.merge("RGBa", [c.filter(ImageFilter.UnsharpMask(0.8, 70, 0)) for c in im.split()[:3]] + [alpha])
    # A premultiplied channel never exceeds its alpha.
    px = np.asarray(im).copy()
    px[..., :3] = np.minimum(px[..., :3], px[..., 3:])
    return Image.frombytes("RGBa", im.size, px.tobytes()).convert("RGBA")


def feather(img: Image.Image) -> Image.Image:
    """The feather alone: it is more opaque than the glass tile under it, and its quill more than the taskbar
    (whose rim is as opaque: hence the narrower strip there). The numbers are places in the picture, on a grid of 800."""
    a = np.asarray(img)[..., 3]
    k = img.width / 800
    y, x = np.mgrid[0 : img.height, 0 : img.width] / k
    quill = (a > 228) & (np.abs(x - (188 - 0.27 * (y - 540))) < np.where(y < 548, 11, 17)) & (y < 634)
    solid = Image.fromarray((np.where(y < 533, a > 150, quill) * 255).astype(np.uint8)).copy()
    ImageDraw.floodfill(solid, (round(400 * k), round(310 * k)), 128)
    out = np.asarray(img).copy()
    out[..., 3] = np.where(np.asarray(solid) == 128, a, 0)
    alone = Image.fromarray(out)
    return alone.crop(alone.getbbox())


def mark(img: Image.Image, size: int = 256) -> Image.Image:
    """The feather centred on a tile of `size`, over 78 % of it."""
    f = feather(img)
    z = 0.78 * size / max(f.size)
    f = resize(f, round(f.width * z), round(f.height * z))
    out = Image.new("RGBA", (size, size))
    out.paste(f, ((size - f.width) // 2, (size - f.height) // 2))
    return out


def preview(img: Image.Image, path: str) -> None:
    out = Image.new("RGB", (1320, 1000), "#F3F4F6")
    ImageDraw.Draw(out).rectangle((0, 500, 1320, 1000), fill="#1C1C1E")
    for top in (0, 500):
        big = resize(tile(img, 0.03), 384, 384)
        out.paste(big, (60, top + 58), big)
        left = 510
        for size in (128, 64, 48, 32, 24, 16):
            im = small(img, size)
            out.paste(im, (left, top + 90 + (128 - size) // 2), im)
            left += size + 40
        left = 510
        for size in (32, 24, 16):  # the small ones, magnified
            im = small(img, size).resize((192, 192), Image.NEAREST)
            out.paste(im, (left, top + 270), im)
            left += 232
    out.save(path)


def main() -> None:
    img = Image.open(os.path.join(ROOT, "design", "app-icon.png")).convert("RGBA")
    frames = [small(img, s) for s in SIZES]
    frames[0].save(os.path.join(APP, "resources", "airybar.ico"), sizes=[(s, s) for s in SIZES], append_images=frames[1:])
    mark(img).save(os.path.join(APP, "assets", "mark.png"), optimize=True)
    frames[0].save(os.path.join(ROOT, "docs", "icon.png"), optimize=True)
    if len(sys.argv) > 1:
        preview(img, sys.argv[1])


if __name__ == "__main__":
    main()
