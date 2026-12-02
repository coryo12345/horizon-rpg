#!/usr/bin/env python3
"""Generates the mod's item textures procedurally (pixel art, 16x16), and the item model and
definition JSON that go with them. Everything this writes is original to this project.

    python tools/gen_textures.py

Re-run after changing a palette or a glyph; the output is committed.
"""
from pathlib import Path
import json

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "mod" / "assets" / "rpg"

# School: (cover colour, emblem colour, 5x5 emblem glyph)
SCHOOLS = {
    "pyromancy": ((0xB8, 0x3A, 0x1E), (0xFF, 0xC8, 0x4A), [
        "..#..",
        ".##..",
        ".###.",
        "#####",
        ".###.",
    ]),
    "cryomancy": ((0x2E, 0x6E, 0xA8), (0xD8, 0xF4, 0xFF), [
        "#.#.#",
        ".###.",
        "##.##",
        ".###.",
        "#.#.#",
    ]),
    "storm": ((0x4A, 0x4E, 0x6E), (0xFF, 0xF0, 0x6A), [
        "...##",
        "..##.",
        ".####",
        "..##.",
        ".##..",
    ]),
    "nature": ((0x2E, 0x7A, 0x34), (0xB8, 0xF0, 0x7A), [
        "..##.",
        ".####",
        "#####",
        ".##..",
        "#....",
    ]),
    "arcane": ((0x5A, 0x2E, 0x8A), (0xE8, 0xB8, 0xFF), [
        "..#..",
        ".#.#.",
        "#.#.#",
        ".#.#.",
        "..#..",
    ]),
    "shadow": ((0x2A, 0x20, 0x32), (0xA8, 0x6A, 0xD8), [
        ".###.",
        "#.#.#",
        "#####",
        ".#.#.",
        ".#.#.",
    ]),
    "holy": ((0xE8, 0xD8, 0xA8), (0xFF, 0xD8, 0x3A), [
        "..#..",
        "..#..",
        "#####",
        "..#..",
        "..#..",
    ]),
}

PAGE = (0xF0, 0xE6, 0xC8)
PAGE_LINE = (0xC8, 0xB8, 0x90)
GOLD = (0xE8, 0xC0, 0x40)
OUTLINE = (0x1A, 0x12, 0x0E)


def shade(c, f):
    return tuple(max(0, min(255, int(v * f))) for v in c)


def tome(cover, emblem, glyph):
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    px = img.load()

    def put(x, y, c):
        if 0 <= x < 16 and 0 <= y < 16:
            px[x, y] = (*c, 255)

    # Pages: right edge and bottom edge, with ruled lines.
    for y in range(2, 15):
        put(13, y, PAGE if y % 2 else PAGE_LINE)
    for x in range(3, 14):
        put(x, 14, PAGE if x % 2 else PAGE_LINE)
    # Cover with a light-to-dark vertical gradient.
    for y in range(1, 14):
        for x in range(3, 13):
            put(x, y, shade(cover, 1.15 - (y - 1) * 0.03))
    # Spine.
    for y in range(1, 15):
        put(2, y, shade(cover, 0.6))
        put(3, y, shade(cover, 0.8))
    # Outline.
    for x in range(2, 14):
        put(x, 0, OUTLINE)
        put(x, 15, OUTLINE)
    for y in range(0, 16):
        put(1, y, OUTLINE)
        put(14, y, OUTLINE)
    # Gold corner fittings.
    for (x, y) in [(4, 2), (11, 2), (4, 12), (11, 12)]:
        put(x, y, GOLD)
    # Emblem, centred on the cover, with a darker drop shadow.
    ox, oy = 6, 5
    for gy, row in enumerate(glyph):
        for gx, ch in enumerate(row):
            if ch == "#":
                put(ox + gx + 1, oy + gy + 1, shade(cover, 0.5))
    for gy, row in enumerate(glyph):
        for gx, ch in enumerate(row):
            if ch == "#":
                put(ox + gx, oy + gy, emblem)
    return img


def write_json(path: Path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def item_files(name: str):
    """The model and item definition for a flat generated item texture."""
    write_json(ASSETS / "models" / "item" / f"{name}.json", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": f"rpg:item/{name}"},
    })
    write_json(ASSETS / "items" / f"{name}.json", {
        "model": {"type": "minecraft:model", "model": f"rpg:item/{name}"},
    })


# Coin: (face, rim, shine, dark) colours.
COINS = {
    "copper_coin": ((0xC8, 0x74, 0x3C), (0x8A, 0x46, 0x22), (0xF0, 0xB0, 0x80), (0x5A, 0x2C, 0x14)),
    "silver_coin": ((0xC8, 0xCC, 0xD4), (0x84, 0x8A, 0x96), (0xF4, 0xF8, 0xFF), (0x4A, 0x4E, 0x58)),
    "gold_coin": ((0xF0, 0xC8, 0x3C), (0xB0, 0x84, 0x1C), (0xFF, 0xF0, 0xA0), (0x6A, 0x4A, 0x0C)),
}


def coin(face, rim, shine, dark):
    """A small stack of three coins, the top one face-up with a crown stamp."""
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    px = img.load()

    def put(x, y, c):
        if 0 <= x < 16 and 0 <= y < 16:
            px[x, y] = (*c, 255)

    def disc(cx, cy, rx, ry, top):
        for y in range(cy - ry - 1, cy + ry + 2):
            for x in range(cx - rx - 1, cx + rx + 2):
                d = ((x - cx) / (rx + 0.5)) ** 2 + ((y - cy) / (ry + 0.5)) ** 2
                if d <= 1.0:
                    edge = d > 0.6
                    put(x, y, rim if edge else (face if top else shade(face, 0.85)))
        # Thickness below the disc.
        for x in range(cx - rx, cx + rx + 1):
            put(x, cy + ry + 1, dark)

    # Bottom coins first, offset.
    disc(9, 11, 5, 2, False)
    disc(7, 9, 5, 2, False)
    disc(8, 6, 5, 3, True)
    # Crown stamp on the top coin.
    for (x, y) in [(6, 5), (8, 4), (10, 5), (6, 6), (7, 6), (8, 6), (9, 6), (10, 6)]:
        put(x, y, rim)
    # Shine.
    put(5, 5, shine)
    put(6, 4, shine)
    # Outline pixels on the far left/right of the stack.
    return img


def rod(length, tip, tip_glow, orb):
    """A diagonal wooden rod from bottom-left, `length` pixels, with a gem tip (an orb for staves)."""
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    px = img.load()

    def put(x, y, c):
        if 0 <= x < 16 and 0 <= y < 16:
            px[x, y] = (*c, 255)

    wood, wood_dark, outline = (0x8A, 0x5A, 0x30), (0x5A, 0x3A, 0x1E), (0x2A, 0x1A, 0x0E)
    for i in range(length):
        x, y = 1 + i, 14 - i
        put(x, y, wood if i % 3 else wood_dark)
        put(x + 1, y, outline)
        put(x, y + 1, outline)
    hx, hy = 1 + length, 14 - length
    # Gold band below the head.
    put(hx - 1, hy + 1, GOLD)
    if orb:
        for dx, dy in [(0, -1), (1, -1), (-1, 0), (0, 0), (1, 0), (2, 0), (0, 1), (1, 1)]:
            put(hx + dx, hy + dy, tip)
        put(hx, hy - 1, tip_glow)
        put(hx + 1, hy, tip_glow)
    else:
        put(hx, hy, tip)
        put(hx + 1, hy - 1, tip_glow)
        put(hx, hy - 1, tip)
        put(hx + 1, hy, tip)
    return img


def noise_tex(base, spread, seed, pattern=None):
    """A 16x16 grey texture with per-pixel noise (tinted in game)."""
    import random
    r = random.Random(seed)
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 255))
    px = img.load()
    for y in range(16):
        for x in range(16):
            v = base + r.randint(-spread, spread)
            if pattern:
                v += pattern(x, y)
            v = max(0, min(255, v))
            px[x, y] = (v, v, v, 255)
    return img


def face(variant):
    """An 8x8 face in the top-left of a 16x16 near-white texture (tinted by skin tone).

    0-3: plain faces; 4-5: lashes and rosy lips; 6: freckles; 7: lined with age."""
    img = noise_tex(236, 6, 100 + variant)
    px = img.load()
    pupils = [(40, 30, 24), (30, 50, 90), (40, 70, 40), (20, 20, 20), (60, 40, 30), (30, 60, 80), (50, 35, 25), (45, 45, 50)][variant]
    brow = (90, 80, 70)
    # Eyes on row 4 (of 8), mouth on row 6.
    for x in (1, 2, 5, 6):
        px[x, 4] = (250, 250, 250, 255)
    for x in ((2, 5), (1, 6), (2, 5), (2, 5), (2, 5), (1, 6), (2, 5), (2, 5))[variant]:
        px[x, 4] = (*pupils, 255)
    if variant in (1, 3, 6, 7):
        for x in (1, 2, 5, 6):
            px[x, 3] = (*brow, 255)
    if variant in (4, 5):
        # Lashes at the outer corners.
        for x in (0, 7):
            px[x, 4] = (40, 30, 30, 255)
        for x in (1, 6):
            px[x, 3] = (40, 30, 30, 255)
    if variant == 6:
        for x, y in ((1, 5), (2, 6), (5, 5), (6, 6), (6, 5)):
            px[x, y] = (200, 150, 120, 255)
    if variant == 7:
        for x in (0, 7):
            px[x, 5] = (200, 185, 175, 255)
        for x in (2, 3, 4, 5):
            px[x, 2] = (210, 195, 185, 255)
    mouth = (190, 90, 95) if variant in (4, 5) else (170, 110, 100)
    for x in ((3, 4), (3, 4), (2, 3, 4, 5), (3, 4), (3, 4), (2, 3, 4, 5), (3, 4), (3, 4))[variant]:
        px[x, 6] = (*mouth, 255)
    px[3, 5] = (215, 200, 190, 255)
    px[4, 5] = (215, 200, 190, 255)
    return img


def whistle():
    """A carved horn whistle on a leather cord: a curved horn from bottom-left to top-right,
    pale at the mouthpiece, with a brass band and a cord loop."""
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    px = img.load()

    def put(x, y, c):
        if 0 <= x < 16 and 0 <= y < 16:
            px[x, y] = (*c, 255)

    outline = (0x3A, 0x26, 0x14)
    horn = [(0xE8, 0xD8, 0xB0), (0xD8, 0xC0, 0x90), (0xC0, 0xA0, 0x70), (0xA0, 0x78, 0x48), (0x80, 0x58, 0x30)]
    # The horn: a fat curve, widening toward the bell at the top right.
    pts = [(3, 12), (4, 11), (5, 10), (6, 10), (7, 9), (8, 8), (9, 7), (10, 6), (11, 5), (12, 4)]
    for i, (x, y) in enumerate(pts):
        r = 1 if i < 5 else 2
        for dy in range(-r, r + 1):
            for dx in range(-r, r + 1):
                if abs(dx) + abs(dy) <= r:
                    put(x + dx, y + dy, horn[min(4, (i * 5) // len(pts))])
    # Outline: dark pixels around the filled shape.
    filled = {(x, y) for y in range(16) for x in range(16) if px[x, y][3]}
    for (x, y) in list(filled):
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            if (x + dx, y + dy) not in filled:
                put(x + dx, y + dy, outline)
    # The bell's dark mouth, a brass band and a highlight.
    for x, y in ((13, 3), (12, 3), (13, 4)):
        put(x, y, (0x40, 0x28, 0x14))
    for x, y in ((7, 8), (8, 9), (6, 9)):
        put(x, y, (0xE8, 0xB8, 0x40))
    put(4, 10, (0xFF, 0xF4, 0xD8))
    # A leather cord looping down from the band.
    for x, y in ((6, 11), (6, 12), (7, 13), (8, 13), (9, 12), (9, 11)):
        put(x, y, (0x7A, 0x4A, 0x24))
    return img


def crown_shard():
    """A curved sliver of black iron from a broken crown: one jagged tine, a pale violet glow
    along its inner edge."""
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    px = img.load()
    iron, iron_hi, iron_dark = (0x2E, 0x2A, 0x34), (0x5E, 0x58, 0x6A), (0x14, 0x12, 0x18)
    glow, glow_hi = (0x9A, 0x6A, 0xD8), (0xE0, 0xD0, 0xFF)

    def put(x, y, c):
        if 0 <= x < 16 and 0 <= y < 16:
            px[x, y] = (*c, 255)

    # The band: an arc from lower left to the right, two pixels thick.
    band = [(2, 12), (3, 12), (4, 11), (5, 11), (6, 11), (7, 10), (8, 10), (9, 10), (10, 9), (11, 9), (12, 8), (13, 7)]
    for x, y in band:
        put(x, y, iron)
        put(x, y + 1, iron_dark)
        put(x, y - 1, iron_hi if x % 3 else iron)
    # A tine rising from the band, jagged where it broke.
    for i, (x, y) in enumerate([(8, 8), (8, 7), (9, 6), (9, 5), (10, 4), (10, 3)]):
        put(x, y, iron_hi if i % 2 else iron)
        put(x - 1, y, iron_dark)
    put(11, 2, iron_hi)
    # The broken ends.
    for x, y in [(1, 13), (14, 6), (14, 7), (13, 6)]:
        put(x, y, iron_dark)
    # The glow along the inside of the curve.
    for x, y in [(4, 10), (6, 10), (9, 9), (11, 8)]:
        put(x, y, glow)
    for x, y in [(5, 10), (10, 8)]:
        put(x, y, glow_hi)
    put(10, 5, glow)
    return img


def main():
    out = ASSETS / "textures" / "item"
    out.mkdir(parents=True, exist_ok=True)
    for school, (cover, emblem, glyph) in SCHOOLS.items():
        name = f"tome_{school}"
        tome(cover, emblem, glyph).save(out / f"{name}.png")
        item_files(name)
    for name, colours in COINS.items():
        coin(*colours).save(out / f"{name}.png")
        item_files(name)
    whistle().save(out / "whistle.png")
    item_files("whistle")
    rod(9, (0xA8, 0x6A, 0xE8), (0xF0, 0xD8, 0xFF), False).save(out / "wand.png")
    item_files("wand")
    rod(11, (0x4A, 0xA8, 0xF0), (0xE0, 0xF8, 0xFF), True).save(out / "staff.png")
    item_files("staff")
    crown_shard().save(out / "crown_shard.png")
    item_files("crown_shard")
    ent = ASSETS / "textures" / "entity"
    ent.mkdir(parents=True, exist_ok=True)
    noise_tex(238, 5, 1).save(ent / "npc_skin.png")
    noise_tex(200, 18, 2, lambda x, y: 12 if (x + y * 3) % 7 == 0 else 0).save(ent / "npc_cloth.png")
    noise_tex(190, 30, 3, lambda x, y: -25 if x % 3 == 0 else 10).save(ent / "npc_hair.png")
    noise_tex(205, 10, 4, lambda x, y: (-60 if y % 6 == 5 else 0) + (35 if (x % 5 == 1 and y % 6 == 1) else 0)).save(ent / "npc_metal.png")
    leather = noise_tex(0, 0, 5)
    lp = leather.load()
    import random
    rr = random.Random(5)
    for y in range(16):
        for x in range(16):
            v = rr.randint(-8, 8)
            lp[x, y] = (88 + v, 58 + v, 36 + v, 255)
    leather.save(ent / "npc_leather.png")
    for v in range(8):
        face(v).save(ent / f"npc_face_{v}.png")
    print(f"wrote {len(SCHOOLS)} tomes, {len(COINS)} coins, a wand, a staff and NPC skin parts to {out.parent}")


if __name__ == "__main__":
    main()
