import io
from functools import lru_cache
from PIL import Image, ImageDraw

SKIN = (182, 137, 108, 255)
SKIN_DARK = (159, 114, 86, 255)
SKIN_NOSE = (138, 92, 68, 255)
HAIR = (62, 42, 24, 255)
HAIR_DARK = (46, 30, 16, 255)
EYE_WHITE = (242, 242, 242, 255)
EYE_BLUE = (72, 65, 165, 255)
MOUTH = (110, 62, 48, 255)
SHIRT = (0, 168, 174, 255)
SHIRT_DARK = (0, 140, 148, 255)
SHIRT_LIGHT = (24, 188, 192, 255)
PANTS = (60, 62, 148, 255)
PANTS_DARK = (46, 48, 120, 255)
SHOES = (104, 104, 104, 255)


def _fill(d: ImageDraw.ImageDraw, x: int, y: int, w: int, h: int, color: tuple[int, int, int, int]) -> None:
    d.rectangle([x, y, x + w - 1, y + h - 1], fill=color)


@lru_cache(maxsize=1)
def build_steve_png() -> bytes:
    img = Image.new("RGBA", (64, 64), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    # Head base
    _fill(d, 8, 0, 8, 8, HAIR)
    _fill(d, 16, 0, 8, 8, SKIN)
    _fill(d, 0, 8, 8, 8, SKIN)
    _fill(d, 0, 8, 8, 3, HAIR)
    _fill(d, 16, 8, 8, 8, SKIN)
    _fill(d, 16, 8, 8, 3, HAIR)
    _fill(d, 24, 8, 8, 8, HAIR)
    _fill(d, 24, 14, 8, 2, HAIR_DARK)

    # Head front (face)
    _fill(d, 8, 8, 8, 8, SKIN)
    _fill(d, 8, 8, 8, 2, HAIR)
    d.point((8, 10), fill=HAIR)
    d.point((15, 10), fill=HAIR)
    d.point((9, 12), fill=EYE_WHITE)
    d.point((10, 12), fill=EYE_BLUE)
    d.point((13, 12), fill=EYE_BLUE)
    d.point((14, 12), fill=EYE_WHITE)
    _fill(d, 11, 13, 2, 1, SKIN_NOSE)
    _fill(d, 10, 14, 4, 1, MOUTH)
    d.point((10, 15), fill=HAIR_DARK)
    d.point((13, 15), fill=HAIR_DARK)

    # Torso
    _fill(d, 20, 16, 8, 4, SHIRT_DARK)
    _fill(d, 28, 16, 8, 4, PANTS_DARK)
    _fill(d, 16, 20, 24, 12, SHIRT)
    _fill(d, 22, 20, 4, 2, SKIN_DARK)
    _fill(d, 23, 20, 2, 3, SKIN)
    _fill(d, 20, 29, 8, 3, SHIRT_DARK)
    _fill(d, 20, 31, 8, 1, PANTS)
    _fill(d, 28, 20, 12, 12, SHIRT_DARK)
    _fill(d, 32, 20, 8, 12, SHIRT_LIGHT)

    # Right leg (4..16, 16..32)
    _fill(d, 4, 16, 4, 4, PANTS)
    _fill(d, 8, 16, 4, 4, SHOES)
    _fill(d, 0, 20, 16, 12, PANTS)
    _fill(d, 8, 20, 8, 12, PANTS_DARK)
    _fill(d, 0, 30, 16, 2, SHOES)

    # Left leg (16..32, 48..64)
    _fill(d, 20, 48, 4, 4, PANTS)
    _fill(d, 24, 48, 4, 4, SHOES)
    _fill(d, 16, 52, 16, 12, PANTS)
    _fill(d, 24, 52, 8, 12, PANTS_DARK)
    _fill(d, 16, 62, 16, 2, SHOES)

    # Right arm (40..56, 16..32)
    _fill(d, 44, 16, 4, 4, SHIRT)
    _fill(d, 48, 16, 4, 4, SKIN_DARK)
    _fill(d, 40, 20, 16, 4, SHIRT)
    _fill(d, 40, 24, 16, 8, SKIN)
    _fill(d, 48, 24, 8, 8, SKIN_DARK)

    # Left arm (32..48, 48..64)
    _fill(d, 36, 48, 4, 4, SHIRT)
    _fill(d, 40, 48, 4, 4, SKIN_DARK)
    _fill(d, 32, 52, 16, 4, SHIRT)
    _fill(d, 32, 56, 16, 8, SKIN)
    _fill(d, 40, 56, 8, 8, SKIN_DARK)

    buf = io.BytesIO()
    img.save(buf, format="PNG", optimize=True)
    return buf.getvalue()
