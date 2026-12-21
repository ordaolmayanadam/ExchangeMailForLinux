#!/usr/bin/env python3
"""The colored tray icons, from the Windows version's app icons (Postaci.ico, Postaci-unread.ico).

The tray (StatusNotifierItem) takes pixmaps as ARGB32 in network byte order, so they are stored that way and the app
embeds them without decoding anything:

    python3 tools/tray-icons.py --source-git <C# repository> --commit 96d1e71

writes crates/postaci-app/assets/tray/{postaci,postaci-unread}-<size>.argb (square, <size> px a side). Needs Pillow.
"""

import argparse
import io
import pathlib
import subprocess

from PIL import Image

SIZES = (16, 24, 32, 48, 64)
ICONS = {"postaci": "Postaci.ico", "postaci-unread": "Postaci-unread.ico"}
ASSETS = "src/ExchangeMail.App/Assets/"


def argb(image: Image.Image) -> bytes:
    rgba = image.convert("RGBA").tobytes()
    out = bytearray(len(rgba))
    out[0::4], out[1::4], out[2::4], out[3::4] = rgba[3::4], rgba[0::4], rgba[1::4], rgba[2::4]
    return bytes(out)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--source-git", required=True, help="the Windows version's repository")
    parser.add_argument("--commit", required=True)
    args = parser.parse_args()
    out = pathlib.Path(__file__).resolve().parent.parent / "crates/postaci-app/assets/tray"
    out.mkdir(parents=True, exist_ok=True)
    for name, file in ICONS.items():
        data = subprocess.run(["git", "-C", args.source_git, "show", f"{args.commit}:{ASSETS}{file}"], check=True, capture_output=True).stdout
        icon = Image.open(io.BytesIO(data))
        layers = icon.info["sizes"]
        for size in SIZES:
            # The layer of that size if the icon has one, else the next larger one, scaled down.
            best = min((s for s in layers if s[0] >= size), key=lambda s: s[0])
            icon.size = best
            image = icon.copy().convert("RGBA")
            if best[0] != size:
                image = image.resize((size, size), Image.LANCZOS)
            (out / f"{name}-{size}.argb").write_bytes(argb(image))
            print(f"{name}-{size}.argb from {best[0]} px")


if __name__ == "__main__":
    main()
