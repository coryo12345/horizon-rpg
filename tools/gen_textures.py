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
    rod(9, (0xA8, 0x6A, 0xE8), (0xF0, 0xD8, 0xFF), False).save(out / "wand.png")
    item_files("wand")
    rod(11, (0x4A, 0xA8, 0xF0), (0xE0, 0xF8, 0xFF), True).save(out / "staff.png")
    item_files("staff")
    print(f"wrote {len(SCHOOLS)} tomes, {len(COINS)} coins, a wand and a staff to {out}")


if __name__ == "__main__":
    main()
