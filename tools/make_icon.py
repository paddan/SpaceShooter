"""Draws the SpaceShooter app icon and writes every format the builds need.

    python3 tools/make_icon.py

Writes assets/icon/icon.png (the window icon, 256 px), packaging/icon.png
(1024 px master), packaging/icon.ico (Windows) and, on macOS,
packaging/AppIcon.icns. Needs Pillow.
"""

import math
import random
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
SIZE = 1024
SS = 4  # supersampling
S = SIZE * SS

SAND = (232, 180, 106)
TEXT = (244, 238, 226)
CYAN = (120, 225, 255)


def px(v):
    return int(v * SS)


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(len(a)))


def vertical_gradient(top, bottom):
    column = Image.new("RGBA", (1, S))
    for y in range(S):
        column.putpixel((0, y), lerp(top, bottom, y / (S - 1)))
    return column.resize((S, S))


def glow(shape_mask, color, radius, strength=1.0):
    blurred = shape_mask.filter(ImageFilter.GaussianBlur(px(radius)))
    if strength != 1.0:
        blurred = blurred.point(lambda v: min(255, int(v * strength)))
    layer = Image.new("RGBA", (S, S), color + (0,))
    layer.putalpha(blurred)
    return layer


def mask_from(draw_fn):
    mask = Image.new("L", (S, S), 0)
    draw_fn(ImageDraw.Draw(mask))
    return mask


def draw_icon():
    # macOS grid: an 824 px body with ~185 px corners, centred.
    inset, corner = 100, 185
    body = mask_from(
        lambda d: d.rounded_rectangle(
            (px(inset), px(inset), px(SIZE - inset), px(SIZE - inset)),
            radius=px(corner),
            fill=255,
        )
    )

    art = vertical_gradient((8, 12, 30, 255), (34, 20, 52, 255))

    # Stars.
    rng = random.Random(7)
    stars = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    sd = ImageDraw.Draw(stars)
    for _ in range(90):
        x, y = rng.uniform(110, 914), rng.uniform(110, 640)
        r = rng.choice([1.6, 2.2, 2.8, 3.6])
        a = rng.randint(120, 255)
        sd.ellipse((px(x - r), px(y - r), px(x + r), px(y + r)), fill=TEXT + (a,))
    art.alpha_composite(stars)

    # A desert planet rising from the bottom left, with a warm rim.
    cx, cy, r = 300, 1190, 600
    planet = mask_from(lambda d: d.ellipse((px(cx - r), px(cy - r), px(cx + r), px(cy + r)), fill=255))
    art.alpha_composite(glow(planet, SAND, 38, 1.4))
    surface = vertical_gradient((246, 196, 128, 255), (150, 82, 52, 255))
    # Bands across the dunes.
    bands = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    bd = ImageDraw.Draw(bands)
    for i, (off, width, alpha) in enumerate([(-70, 22, 110), (-10, 14, 90), (70, 30, 100), (160, 18, 80)]):
        rr = r + off
        bd.arc(
            (px(cx - rr - 160), px(cy - rr + 40), px(cx + rr + 160), px(cy + rr + 40)),
            start=200,
            end=340,
            fill=(170, 98, 56, alpha),
            width=px(width),
        )
    surface.alpha_composite(bands)
    shade = mask_from(
        lambda d: d.ellipse((px(cx - r + 260), px(cy - r + 90), px(cx + r + 300), px(cy + r + 200)), fill=255)
    ).filter(ImageFilter.GaussianBlur(px(70)))
    dark = Image.new("RGBA", (S, S), (20, 10, 24, 0))
    dark.putalpha(shade.point(lambda v: int(v * 0.45)))
    surface.alpha_composite(dark)
    surface.putalpha(planet)
    art.alpha_composite(surface)
    rim = ImageChops.subtract(
        planet,
        mask_from(lambda d: d.ellipse((px(cx - r + 10), px(cy - r + 14), px(cx + r - 10), px(cy + r)), fill=255)),
    )
    art.alpha_composite(glow(rim, (255, 226, 170), 3, 1.6))

    # The ship, flying up and to the right.
    angle = math.radians(-24)
    ca, sa = math.cos(angle), math.sin(angle)
    ox, oy = 520, 470

    def place(points):
        return [(px(ox + x * ca - y * sa), px(oy + x * sa + y * ca)) for x, y in points]

    hull = [(250, 0), (60, -52), (-150, -64), (-120, 0), (-150, 64), (60, 52)]
    wings = [(40, -40), (-90, -210), (-160, -200), (-110, -50), (-110, 50), (-160, 200), (-90, 210), (40, 40)]
    cockpit = [(170, 0), (70, -26), (20, -22), (20, 22), (70, 26)]

    # Engine trail.
    trail = mask_from(lambda d: d.polygon(place([(-130, -34), (-470, -8), (-470, 8), (-130, 34)]), fill=255))
    trail_core = mask_from(lambda d: d.polygon(place([(-130, -14), (-360, -3), (-360, 3), (-130, 14)]), fill=255))
    art.alpha_composite(glow(trail, (255, 140, 60), 26, 1.3))
    art.alpha_composite(glow(trail_core, (255, 236, 190), 6, 2.0))

    # Laser bolts ahead of the nose.
    for dy in (-34, 34):
        bolt = mask_from(lambda d, dy=dy: d.line(place([(285, dy), (375, dy)]), fill=255, width=px(14)))
        art.alpha_composite(glow(bolt, CYAN, 14, 1.6))
        core = Image.new("RGBA", (S, S), (235, 252, 255, 0))
        core.putalpha(bolt)
        art.alpha_composite(core)

    ship = mask_from(lambda d: (d.polygon(place(wings), fill=255), d.polygon(place(hull), fill=255)))
    art.alpha_composite(glow(ship, CYAN, 30, 0.9))
    wing_layer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(wing_layer).polygon(place(wings), fill=(150, 162, 184, 255))
    art.alpha_composite(wing_layer)
    hull_layer = vertical_gradient((250, 250, 252, 255), (176, 190, 210, 255))
    hull_layer.putalpha(mask_from(lambda d: d.polygon(place(hull), fill=255)))
    art.alpha_composite(hull_layer)
    # The lower half of the hull in shadow, for depth.
    belly = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(belly).polygon(place([(250, 0), (60, 52), (-150, 64), (-120, 0)]), fill=(120, 136, 164, 150))
    art.alpha_composite(belly)
    lower_wing = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(lower_wing).polygon(place(wings[4:]), fill=(70, 82, 108, 120))
    art.alpha_composite(lower_wing)
    stripe = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(stripe).polygon(place([(-150, -10), (40, -8), (40, 8), (-150, 10)]), fill=SAND + (255,))
    art.alpha_composite(stripe)
    canopy = mask_from(lambda d: d.polygon(place(cockpit), fill=255))
    art.alpha_composite(glow(canopy, CYAN, 10, 1.5))
    glass = Image.new("RGBA", (S, S), (40, 150, 210, 0))
    glass.putalpha(canopy)
    art.alpha_composite(glass)

    # Soft vignette and a thin highlight along the edge of the body.
    edge = ImageChops.subtract(body, body.filter(ImageFilter.MinFilter(px(6) // 2 * 2 + 1)))
    highlight = Image.new("RGBA", (S, S), (255, 255, 255, 0))
    highlight.putalpha(edge.point(lambda v: int(v * 0.18)))
    art.alpha_composite(highlight)

    icon = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    icon.paste(art, (0, 0), body)
    # Drop shadow under the body, as macOS icons have.
    shadow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    shadow.putalpha(body.filter(ImageFilter.GaussianBlur(px(14))).point(lambda v: int(v * 0.45)))
    shadow = shadow.transform((S, S), Image.AFFINE, (1, 0, 0, 0, 1, -px(10)))
    out = Image.alpha_composite(shadow, icon)
    return out.resize((SIZE, SIZE), Image.LANCZOS)


def main():
    icon = draw_icon()
    packaging = ROOT / "packaging"
    window = ROOT / "assets" / "icon"
    packaging.mkdir(exist_ok=True)
    window.mkdir(parents=True, exist_ok=True)
    icon.save(packaging / "icon.png")
    icon.resize((256, 256), Image.LANCZOS).save(window / "icon.png")
    icon.save(packaging / "icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    if sys.platform == "darwin" and shutil.which("iconutil"):
        with tempfile.TemporaryDirectory() as tmp:
            iconset = Path(tmp) / "AppIcon.iconset"
            iconset.mkdir()
            for size in (16, 32, 128, 256, 512):
                icon.resize((size, size), Image.LANCZOS).save(iconset / f"icon_{size}x{size}.png")
                icon.resize((size * 2, size * 2), Image.LANCZOS).save(iconset / f"icon_{size}x{size}@2x.png")
            subprocess.run(
                ["iconutil", "-c", "icns", str(iconset), "-o", str(packaging / "AppIcon.icns")], check=True
            )
    print("wrote", ", ".join(str(p.relative_to(ROOT)) for p in sorted(packaging.glob("*")) + [window / "icon.png"]))


if __name__ == "__main__":
    main()
