"""Builds crates/rf-app/assets/peeka.ico (and peeka.png) from the SVG logo.

Every icon size is rendered from vector (no downscaling): peeka.svg for 64 px and up,
peeka-small.svg (thin light outer rim for dark taskbars) for 16-48 px. Rendering uses
resvg_py (or headless Chrome/Edge as fallback); packing uses Pillow.
Usage: python tools/make_icon.py
"""
import io
import os
import shutil
import subprocess
import tempfile

from PIL import Image

ASSETS = os.path.join(os.path.dirname(__file__), "..", "crates", "rf-app", "assets")
BIG = os.path.join(ASSETS, "peeka.svg")
SMALL = os.path.join(ASSETS, "peeka-small.svg")
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
SMALL_MAX = 48


def svg_for_size(size):
    path = SMALL if size <= SMALL_MAX else BIG
    with open(path, encoding="utf-8") as f:
        svg = f.read()
    if size <= SMALL_MAX:
        # Tune the light perimeter rim to ~1.1 px at each small size so dark taskbars keep crisp edges.
        rim_w = max(20, round(1.10 * 1024 / size))
        front_w = max(14, round(0.75 * 1024 / size))
        svg = svg.replace('stroke-width="34" data-small-rim="1"', f'stroke-width="{rim_w}"')
        svg = svg.replace('stroke="url(#frontRim)" stroke-width="20"', f'stroke="url(#frontRim)" stroke-width="{front_w}"')
    return svg


def browser():
    for p in (
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ):
        if os.path.exists(p):
            return p
    raise SystemExit("resvg_py or Chrome/Edge is needed to render the SVG")


def render_browser(svg, size, work, exe):
    page = os.path.join(work, f"icon-{size}.html")
    svg = svg.replace("<svg ", f'<svg width="{size}" height="{size}" ', 1)
    with open(page, "w", encoding="utf-8") as f:
        f.write(f"<!doctype html><html><body style='margin:0;background:transparent'>{svg}</body></html>")
    out = os.path.join(work, f"icon-{size}.png")
    subprocess.run(
        [
            exe,
            "--headless=new",
            "--disable-gpu",
            "--hide-scrollbars",
            "--force-device-scale-factor=1",
            f"--user-data-dir={os.path.join(work, 'profile')}",
            "--default-background-color=00000000",
            f"--window-size={size},{size}",
            f"--screenshot={out}",
            "file:///" + page.replace("\\", "/"),
        ],
        check=True,
        capture_output=True,
    )
    return Image.open(out).convert("RGBA").crop((0, 0, size, size))


def main():
    try:
        import resvg_py
    except ImportError:
        resvg_py = None

    if resvg_py is not None:
        images = [
            Image.open(io.BytesIO(resvg_py.svg_to_bytes(svg_string=svg_for_size(s), width=s, height=s))).convert("RGBA")
            for s in SIZES
        ]
    else:
        exe = browser()
        work = tempfile.mkdtemp(prefix="rf-icon-")
        try:
            images = [render_browser(svg_for_size(s), s, work, exe) for s in SIZES]
        finally:
            shutil.rmtree(work, ignore_errors=True)

    biggest = images[-1]
    out = os.path.join(ASSETS, "peeka.ico")
    # each size is its own rendering (Pillow keeps appended images whose size matches)
    # plain BMP frames: every Windows API and tool reads them (some choke on PNG frames)
    biggest.save(out, sizes=[(s, s) for s in SIZES], append_images=images[:-1], bitmap_format="bmp")
    biggest.save(os.path.join(ASSETS, "peeka.png"))
    print("wrote", os.path.abspath(out))


if __name__ == "__main__":
    main()
