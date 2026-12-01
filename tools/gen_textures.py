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


def main():
    out = ASSETS / "textures" / "item"
    out.mkdir(parents=True, exist_ok=True)
    for school, (cover, emblem, glyph) in SCHOOLS.items():
        name = f"tome_{school}"
        tome(cover, emblem, glyph).save(out / f"{name}.png")
        item_files(name)
    print(f"wrote {len(SCHOOLS)} tomes to {out}")


if __name__ == "__main__":
    main()
