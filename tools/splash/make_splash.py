"""Builds crates/rf-app/assets/splash.gif (Velopack installer) and splash.webp (updater).

Simple dark Fluent splash using the new Peeka icon (no mascot, no character).
Usage: python tools/splash/make_splash.py
"""
import io
import math
import os

import resvg_py
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
ASSETS = os.path.join(ROOT, "crates", "rf-app", "assets")

W, H = 520, 300
WEBP_FPS = 30
GIF_FPS = 15
LOOP_SECS = 2.4
WEBP_FRAMES = round(WEBP_FPS * LOOP_SECS)  # 72 frames (> 60 required by update_splash test)
GIF_FRAMES = round(GIF_FPS * LOOP_SECS)    # 36 frames


def load_font(size):
    for path in (
        r"C:\Windows\Fonts\seguisb.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arialbd.ttf",
    ):
        if os.path.exists(path):
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


def make_glow(w, h, cx, cy, r_x, r_y):
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(glow)
    d.ellipse([cx - r_x, cy - r_y, cx + r_x, cy + r_y], fill=(0x28, 0x9E, 0xF2, 58))
    d.ellipse([cx - r_x * 0.55, cy - r_y * 0.55, cx + r_x * 0.55, cy + r_y * 0.55], fill=(0x60, 0xCD, 0xFF, 44))
    return glow.filter(ImageFilter.GaussianBlur(radius=round(w * 0.065)))


def render_frames(scale, n_frames):
    w, h = W * scale, H * scale
    icon_sz = 148 * scale
    icon_x = 108 * scale
    icon_y = (h - icon_sz) // 2

    with open(os.path.join(ASSETS, "peeka.svg"), encoding="utf-8") as f:
        svg = f.read()
    icon = Image.open(io.BytesIO(resvg_py.svg_to_bytes(svg_string=svg, width=icon_sz, height=icon_sz))).convert("RGBA")

    # Static dark base with wordmark
    base = Image.new("RGBA", (w, h), (0x0B, 0x0B, 0x0D, 255))
    glow_base = make_glow(w, h, icon_x + icon_sz // 2, h // 2 - 6 * scale, 128 * scale, 96 * scale)

    font = load_font(54 * scale)
    text_layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    td = ImageDraw.Draw(text_layer)
    text_x = icon_x + icon_sz + 32 * scale
    text_y = h // 2 - 33 * scale
    td.text((text_x, text_y), "Peeka", fill=(0xF5, 0xF5, 0xF7, 255), font=font)

    # Subtle soft highlight orb that drifts across the glow so every frame stays distinct
    orb = Image.new("RGBA", (80 * scale, 80 * scale), (0, 0, 0, 0))
    od = ImageDraw.Draw(orb)
    od.ellipse([0, 0, 79 * scale, 79 * scale], fill=(0x76, 0xDF, 0xFF, 48))
    orb = orb.filter(ImageFilter.GaussianBlur(radius=18 * scale))

    frames = []
    for i in range(n_frames):
        phase = 2.0 * math.pi * (i / n_frames)
        pulse = 0.65 + 0.35 * (0.5 - 0.5 * math.cos(phase))
        dy = round(math.sin(phase) * 3.0 * scale)
        gx = round(math.cos(phase) * 24.0 * scale)
        gy = round(math.sin(phase) * 18.0 * scale)

        frame = base.copy()
        r, g, b, a = glow_base.split()
        a = a.point(lambda v: int(v * pulse))
        shifted_glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        shifted_glow.paste(Image.merge("RGBA", (r, g, b, a)), (gx, gy))
        ox = icon_x + icon_sz // 2 - orb.width // 2 + round(math.sin(phase) * 42.0 * scale)
        oy = h // 2 - orb.height // 2 + round(math.cos(phase) * 28.0 * scale)
        shifted_glow.alpha_composite(orb, (ox, oy))
        frame = Image.alpha_composite(frame, shifted_glow)
        frame.paste(icon, (icon_x, icon_y + dy), icon)
        frame = Image.alpha_composite(frame, text_layer)
        frames.append(frame.convert("RGB"))
    return frames


def main():
    webp_out = os.path.join(ASSETS, "splash.webp")
    webp_frames = render_frames(scale=2, n_frames=WEBP_FRAMES)
    webp_frames[0].save(
        webp_out,
        save_all=True,
        append_images=webp_frames[1:],
        duration=round(1000 / WEBP_FPS),
        loop=0,
        quality=86,
        method=4,
        minimize_size=False,
    )
    print(f"wrote {webp_out} ({os.path.getsize(webp_out)} bytes, {len(webp_frames)} frames, {webp_frames[0].size})")

    gif_out = os.path.join(ASSETS, "splash.gif")
    gif_frames = render_frames(scale=1, n_frames=GIF_FRAMES)
    gif_frames[0].save(
        gif_out,
        save_all=True,
        append_images=gif_frames[1:],
        duration=round(1000 / GIF_FPS),
        loop=0,
        optimize=True,
    )
    print(f"wrote {gif_out} ({os.path.getsize(gif_out)} bytes, {len(gif_frames)} frames, {gif_frames[0].size})")


if __name__ == "__main__":
    main()
