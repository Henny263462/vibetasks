from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
ORANGE = "#d9501c"
SHAPE = [(8, 33), (28, 39), (56, 10), (30, 55)]
WIDTH = 7
PATH = "M" + "L".join(f"{x:g} {y:g}" for x, y in SHAPE) + "z"
SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">'
    f'<path d="{PATH}" fill="{{0}}" stroke="{{0}}" stroke-width="{WIDTH}" stroke-linejoin="round"/></svg>\n'
)


def picture(size):
    big = max(size * 8, 512)
    scale = big / 64
    mask = Image.new("L", (big, big), 0)
    pen = ImageDraw.Draw(mask)
    half = WIDTH / 2
    pen.polygon([(x * scale, y * scale) for x, y in SHAPE], fill=255)
    for (ax, ay), (bx, by) in zip(SHAPE, SHAPE[1:] + SHAPE[:1]):
        pen.line((ax * scale, ay * scale, bx * scale, by * scale), fill=255, width=round(WIDTH * scale))
        pen.ellipse([(ax - half) * scale, (ay - half) * scale, (ax + half) * scale, (ay + half) * scale], fill=255)
    image = Image.new("RGBA", (big, big), ORANGE)
    image.putalpha(mask)
    return image.resize((size, size), Image.LANCZOS)


sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
pictures = [picture(size) for size in sizes]
pictures[-1].save(ROOT / "crates/app/assets/vibetasks.ico", append_images=pictures[:-1], sizes=[(size, size) for size in sizes])
picture(512).save(ROOT / "docs/logo.png")
picture(128).save(ROOT / "crates/win/assets/icon.png")
(ROOT / "docs/logo.svg").write_text(SVG.format(ORANGE), newline="\n")
(ROOT / "crates/app/assets/icons/logo.svg").write_text(SVG.format("#000"), newline="\n")
