"""Draws assets/fixit.ico: a dark rounded key, as in Chord's icon, with a white check mark. Needs Pillow.

Run: python3 assets/make-icon.py
"""
from pathlib import Path

from PIL import Image, ImageDraw

SIZE = 1024  # drawn large, scaled down for smooth edges
MARGIN = 64
RADIUS = 200
TOP_SHADE = (0x48, 0x48, 0x4C)
BOTTOM_SHADE = (0x1C, 0x1C, 0x1E)
OUTLINE = (0x6E, 0x6E, 0x73, 255)
OUTLINE_WIDTH = 10
MARK = (0xF5, 0xF5, 0xF7, 255)
MARK_POINTS = [(290, 530), (450, 690), (740, 360)]
MARK_WIDTH = 110
ICON_SIZES = (16, 24, 32, 48, 64, 128, 256)
OUTPUT = Path(__file__).with_name("fixit.ico")


def draw_key() -> Image.Image:
    """The rounded square with a top-to-bottom gradient and a thin outline."""
    gradient = Image.new("RGBA", (SIZE, SIZE))
    draw = ImageDraw.Draw(gradient)
    for y in range(SIZE):
        t = y / (SIZE - 1)
        shade = tuple(round(top + (bottom - top) * t) for top, bottom in zip(TOP_SHADE, BOTTOM_SHADE))
        draw.line([(0, y), (SIZE, y)], fill=shade + (255,))

    box = [MARGIN, MARGIN, SIZE - MARGIN, SIZE - MARGIN]
    mask = Image.new("L", (SIZE, SIZE))
    ImageDraw.Draw(mask).rounded_rectangle(box, RADIUS, fill=255)
    key = Image.new("RGBA", (SIZE, SIZE))
    key.paste(gradient, mask=mask)
    ImageDraw.Draw(key).rounded_rectangle(box, RADIUS, outline=OUTLINE, width=OUTLINE_WIDTH)
    return key


def draw_check_mark(key: Image.Image) -> None:
    """A line rather than a font glyph, so the script needs no font file."""
    ImageDraw.Draw(key).line(MARK_POINTS, fill=MARK, width=MARK_WIDTH, joint="curve")


def save_icon(key: Image.Image) -> None:
    key.resize((256, 256), Image.LANCZOS).save(OUTPUT, sizes=[(s, s) for s in ICON_SIZES])


if __name__ == "__main__":
    icon = draw_key()
    draw_check_mark(icon)
    save_icon(icon)
