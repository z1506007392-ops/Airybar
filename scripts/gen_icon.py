"""The app icon, every size from one picture: design/app-icon.png (square, transparent around the tile).

- crates/lucent-app/resources/airybar.ico: the exe, the tray, the shortcuts, the installer and the uninstaller.
- The README shows the picture itself.

A new icon: replace the picture and run this again.

Run: python scripts/gen_icon.py
"""

import os

from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SIZES = [256, 128, 64, 48, 40, 32, 24, 20, 16]


def main() -> None:
    # Resampled premultiplied, so the edges do not darken.
    icon = Image.open(os.path.join(ROOT, "design", "app-icon.png")).convert("RGBA").convert("RGBa")
    if icon.width != icon.height or icon.width < SIZES[0]:
        raise SystemExit(f"design/app-icon.png must be square and at least {SIZES[0]} px, not {icon.width} x {icon.height}")
    frames = [icon.resize((s, s), Image.LANCZOS).convert("RGBA") for s in SIZES]
    frames[0].save(os.path.join(ROOT, "crates", "lucent-app", "resources", "airybar.ico"), sizes=[(s, s) for s in SIZES], append_images=frames[1:])


if __name__ == "__main__":
    main()
