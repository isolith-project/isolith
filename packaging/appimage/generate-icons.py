#!/usr/bin/env python3
"""UI-H6a hicolor icon generator.

Regenerates the committed hicolor icon set for the Isolith AppImage from the
brand mark. Run from the repo root:

    python3 packaging/appimage/generate-icons.py

The output is deterministic (LANCZOS resize of the same committed source), so
re-running produces byte-identical PNGs; the set is committed under
packaging/appimage/icons/hicolor so a build never needs to regenerate it.
"""

from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "assets" / "brand" / "logo" / "png" / "isolith-mark-1024.png"
ICON_DIR = ROOT / "packaging" / "appimage" / "icons" / "hicolor"
SIZES = (64, 128, 256, 512)


def main() -> None:
    src = Image.open(SOURCE).convert("RGBA")
    for size in SIZES:
        out = ICON_DIR / f"{size}x{size}" / "apps" / "isolith.png"
        out.parent.mkdir(parents=True, exist_ok=True)
        src.resize((size, size), Image.LANCZOS).save(out)
        print(f"wrote {out.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
