#!/usr/bin/env python3
"""Draws the artifacts' item textures (16x16 pixel art) and writes their models.

Run from anywhere: python tools/gen_artifacts.py. Everything here is drawn by this script for
the project (see ASSETS.md).
"""
from pathlib import Path
import json

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "mod" / "assets" / "rpg"
TEX = ASSETS / "textures" / "item"

OUTLINE = (0x1E, 0x16, 0x10)


def canvas():
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    return img, img.load()


def putter(px):
    def put(x, y, c):
        if 0 <= x < 16 and 0 <= y < 16:
            px[x, y] = (*c, 255)
    return put


def outline(img, color=OUTLINE):
    px = img.load()
    filled = {(x, y) for y in range(16) for x in range(16) if px[x, y][3]}
    for (x, y) in list(filled):
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nx, ny = x + dx, y + dy
            if 0 <= nx < 16 and 0 <= ny < 16 and (nx, ny) not in filled:
                px[nx, ny] = (*color, 255)


def thunderfall():
    """A storm hammer, upright: a broad grey-blue head banded in silver with a glowing rune,
    on a leather-wrapped haft with a silver pommel."""
    img, px = canvas()
    put = putter(px)
    wood, wrap, wrap_dark = (0x6A, 0x46, 0x2A), (0x8A, 0x5A, 0x34), (0x5A, 0x38, 0x20)
    for y in range(7, 14):
        put(7, y, wrap if y % 2 else wrap_dark)
        put(8, y, wood if y % 2 else wrap)
    put(7, 14, (0xC8, 0xC8, 0xD0))
    put(8, 14, (0xA0, 0xA0, 0xA8))
    stone = [(0x6A, 0x78, 0x90), (0x7E, 0x8C, 0xA4), (0x92, 0xA0, 0xB8), (0x5A, 0x66, 0x7E)]
    for y in range(1, 7):
        for x in range(2, 14):
            put(x, y, stone[(x * 3 + y * 5) % 4])
    # Lighter top edge, darker bottom, silver bands at the striking faces.
    for x in range(2, 14):
        put(x, 1, (0xA8, 0xB4, 0xC8))
        put(x, 6, (0x4A, 0x54, 0x6A))
    for y in range(1, 7):
        for x in (2, 3, 12, 13):
            put(x, y, (0xD8, 0xDC, 0xE8) if x in (3, 12) else (0xB0, 0xB4, 0xC0))
    # A rune of storm-light.
    for x, y in ((7, 2), (8, 3), (7, 4), (8, 5), (6, 3), (9, 4)):
        put(x, y, (0x8A, 0xD8, 0xFF))
    put(7, 3, (0xE8, 0xF8, 0xFF))
    put(8, 4, (0xE8, 0xF8, 0xFF))
    outline(img)
    return img


def dawnstring():
    """A golden bow: a limb arcing from the top-right round to the bottom-left, bulging toward
    the top-left, a bright string straight between the tips, a sun boss at the grip."""
    import math
    img, px = canvas()
    put = putter(px)
    gold, gold_dark, gold_light = (0xE8, 0xB8, 0x38), (0xA8, 0x78, 0x18), (0xFF, 0xE8, 0x80)
    # The limb bows away from the string by up to 5 pixels toward the top-left.
    limb = []
    for i in range(0, 41):
        t = i / 40
        bulge = 5.0 * math.sin(math.pi * t)
        x = 3 + 11 * t - bulge * 0.7071
        y = 14 - 11 * t - bulge * 0.7071
        limb.append((round(x), round(y)))
    for i, (x, y) in enumerate(limb):
        put(x, y, gold if i % 6 else gold_dark)
    for (x, y) in limb[8:33]:
        put(x + 1, y, gold_dark)
    # String: the straight chord between the tips.
    for i in range(0, 12):
        put(3 + i, 14 - i, (0xFF, 0xF6, 0xD0))
    # Sun boss at the grip, the middle of the limb.
    gx, gy = limb[20]
    for dx, dy in ((0, 0), (1, 0), (0, 1), (1, 1)):
        put(gx + dx, gy + dy, (0xFF, 0xD0, 0x40))
    for dx, dy in ((-1, -1), (2, -1), (-1, 2), (2, 2)):
        put(gx + dx, gy + dy, gold_light)
    outline(img, (0x40, 0x28, 0x08))
    return img


def verdant_lantern():
    """A lantern of dark iron with a green flame, hanging from a ring."""
    img, px = canvas()
    put = putter(px)
    iron, iron_dark = (0x4A, 0x52, 0x58), (0x2E, 0x34, 0x3A)
    # Ring and cap.
    for x, y in ((7, 0), (8, 0), (6, 1), (9, 1), (7, 2), (8, 2)):
        put(x, y, iron)
    for x in range(5, 11):
        put(x, 3, iron_dark)
    for x in range(4, 12):
        put(x, 4, iron)
    # Glass body with green light, iron frame posts.
    for y in range(5, 12):
        for x in range(5, 11):
            g = 0xF0 if 6 <= x <= 9 and 6 <= y <= 10 else 0xB0
            put(x, y, (0x40, g, 0x60))
        put(4, y, iron_dark)
        put(11, y, iron_dark)
    # The flame.
    for x, y in ((7, 9), (8, 9), (7, 8), (8, 8), (8, 7), (7, 6)):
        put(x, y, (0xC8, 0xFF, 0xA0))
    put(7, 8, (0xFF, 0xFF, 0xE0))
    for x in range(4, 12):
        put(x, 12, iron)
    for x in range(5, 11):
        put(x, 13, iron_dark)
    outline(img)
    return img


def hourglass():
    """An hourglass in a gold frame, violet sand falling (upward, if you believe it)."""
    img, px = canvas()
    put = putter(px)
    gold, gold_dark = (0xD8, 0xA8, 0x40), (0x90, 0x68, 0x20)
    glass = (0xD8, 0xE8, 0xF0)
    sand, sand_dark = (0xC8, 0x90, 0xFF), (0x90, 0x58, 0xD0)
    for x in range(3, 13):
        put(x, 1, gold)
        put(x, 14, gold)
        put(x, 2, gold_dark)
        put(x, 13, gold_dark)
    for y in range(2, 14):
        put(3, y, gold_dark)
        put(12, y, gold_dark)
    # Two bulbs pinched at the middle.
    for y in range(3, 13):
        half = abs(y - 7.5)
        w = int(half * 0.8) + 1
        for x in range(8 - w, 8 + w):
            put(x, y, glass)
    # Sand: a heap at the top (it falls upward) and a thread through the waist.
    for y in range(3, 6):
        w = int(abs(y - 7.5) * 0.8)
        for x in range(8 - w, 8 + w):
            put(x, y, sand if (x + y) % 3 else sand_dark)
    for y in range(6, 10):
        put(7, y, sand)
    for x in (6, 7, 8):
        put(x, 12, sand_dark)
    outline(img, (0x30, 0x20, 0x10))
    return img


def wyrmhook():
    """A pale bone hook, barbed, on a loop of dark chain running up to the top-right."""
    img, px = canvas()
    put = putter(px)
    bone, bone_dark, barb = (0xE8, 0xE0, 0xC8), (0xB0, 0xA4, 0x88), (0x5A, 0xC8, 0xB8)
    # The hook: a J from (4,3) down and round to (9,12), curling up to a barb at (11,8).
    hook = [(4, 3), (4, 4), (4, 5), (4, 6), (4, 7), (4, 8), (4, 9), (5, 10), (5, 11), (6, 12), (7, 12), (8, 12), (9, 11), (10, 10), (10, 9), (11, 8)]
    for i, (x, y) in enumerate(hook):
        put(x, y, bone if i % 4 else bone_dark)
        put(x + 1, y, bone_dark if i < 6 else bone)
    put(12, 7, barb)
    put(11, 7, barb)
    put(10, 8, barb)
    # The chain: links alternating dark and light from the shank up to the corner.
    for i, (x, y) in enumerate([(5, 2), (6, 1), (7, 1), (8, 2), (9, 2), (10, 1), (11, 1), (12, 2), (13, 2), (14, 1)]):
        put(x, y, (0x5A, 0x64, 0x6E) if i % 2 else (0x8A, 0x96, 0xA0))
    outline(img)
    return img


def midas_coin():
    """A large gold coin, a crowned king's head in relief, catching the light."""
    img, px = canvas()
    put = putter(px)
    rim, face, shine, dark = (0xC8, 0x90, 0x20), (0xFF, 0xCC, 0x40), (0xFF, 0xF0, 0xA0), (0xA0, 0x70, 0x10)
    for y in range(16):
        for x in range(16):
            d = ((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5
            if d <= 6.6:
                put(x, y, rim if d > 5.6 else face)
    # The king: a profile and a crown.
    for x, y in ((6, 5), (7, 5), (8, 5), (6, 4), (8, 4), (7, 3)):
        put(x, y, dark)
    for x, y in ((6, 6), (7, 6), (8, 6), (6, 7), (7, 7), (8, 7), (9, 7), (6, 8), (7, 8), (8, 8), (7, 9), (8, 9), (6, 10), (7, 10)):
        put(x, y, dark)
    for x, y in ((4, 4), (4, 5), (5, 3), (10, 10), (11, 9)):
        put(x, y, shine)
    outline(img, (0x50, 0x34, 0x08))
    return img


def wildheart_horn():
    """A great curved horn: thin at the mouthpiece on the left, sweeping up and over to a wide
    bell on the right, banded with green-dyed leather."""
    import math
    img, px = canvas()
    put = putter(px)
    horn = [(0x8A, 0x6E, 0x48), (0xB8, 0x9C, 0x70), (0xD8, 0xC4, 0x98), (0xF0, 0xE4, 0xC4)]
    steps = 40
    for i in range(steps + 1):
        t = i / steps
        a = math.radians(200 + 140 * t)
        cx, cy = 8 + 6.5 * math.cos(a), 13 + 9 * math.sin(a)
        r = 0.6 + 2.4 * t * t
        for y in range(16):
            for x in range(16):
                if (x - cx) ** 2 + (y - cy) ** 2 <= r * r:
                    put(x, y, horn[min(3, int(t * 4))])
        if i in (14, 15, 26, 27):
            for dy in (-1, 0, 1):
                put(round(cx), round(cy) + dy, (0x4A, 0x9A, 0x3A))
    # The bell's dark mouth.
    for x, y in ((13, 9), (14, 10), (13, 10), (14, 11)):
        put(x, y, (0x3A, 0x28, 0x18))
    outline(img)
    return img


def veil():
    """A hooded veil of deep violet-grey, its face only darkness and two faint eyes."""
    img, px = canvas()
    put = putter(px)
    cloth, cloth_light, cloth_dark = (0x4A, 0x40, 0x5E), (0x6A, 0x5E, 0x82), (0x2E, 0x28, 0x3C)
    for y in range(1, 15):
        half = min(y + 1, 6) if y < 9 else 6 + (y - 8) // 2
        for x in range(8 - half, 8 + half):
            put(x, y, cloth_light if x < 8 - half + 2 else cloth)
    # The hood's opening: darkness and two eyes.
    for y in range(4, 10):
        w = 3 if 5 <= y <= 8 else 2
        for x in range(8 - w, 8 + w):
            put(x, y, (0x0C, 0x0A, 0x12))
    put(6, 6, (0xB8, 0xA8, 0xFF))
    put(9, 6, (0xB8, 0xA8, 0xFF))
    for x in range(2, 14, 2):
        put(x, 14, cloth_dark)
    outline(img, (0x14, 0x10, 0x1C))
    return img


def write_json(path: Path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def main():
    TEX.mkdir(parents=True, exist_ok=True)
    for name, draw, parent in (
        ("thunderfall", thunderfall, "minecraft:item/handheld"),
        ("dawnstring", dawnstring, "minecraft:item/generated"),
        ("verdant_lantern", verdant_lantern, "minecraft:item/generated"),
        ("hourglass", hourglass, "minecraft:item/generated"),
        ("wyrmhook", wyrmhook, "minecraft:item/handheld"),
        ("midas_coin", midas_coin, "minecraft:item/generated"),
        ("wildheart_horn", wildheart_horn, "minecraft:item/generated"),
        ("veil", veil, "minecraft:item/generated"),
    ):
        draw().save(TEX / f"{name}.png")
        # The flat icon: shown in inventories. Artifacts with a 3D model (tools/gen_models.py,
        # which runs this first) show it everywhere else.
        write_json(ASSETS / "models" / "item" / f"{name}_icon.json", {"parent": parent, "textures": {"layer0": f"rpg:item/{name}"}})
        write_json(ASSETS / "items" / f"{name}.json", {"model": {"type": "minecraft:model", "model": f"rpg:item/{name}_icon"}})
    # A preview sheet, eight times size, for checking by eye (not shipped).
    names = ("thunderfall", "dawnstring", "verdant_lantern", "hourglass", "wyrmhook", "midas_coin", "wildheart_horn", "veil")
    sheet = Image.new("RGBA", (128 * 4, 128 * 2), (40, 40, 48, 255))
    for i, name in enumerate(names):
        tile = Image.open(TEX / f"{name}.png").resize((128, 128), Image.NEAREST)
        sheet.alpha_composite(tile, ((i % 4) * 128, (i // 4) * 128))
    out = Path(__file__).resolve().parent.parent / "target-preview"
    out.mkdir(exist_ok=True)
    sheet.save(out / "artifacts.png")
    print("wrote 8 artifact textures; preview in target-preview/artifacts.png")


if __name__ == "__main__":
    main()
