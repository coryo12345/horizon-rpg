#!/usr/bin/env python3
"""Builds the mod's own weapons and armour: 3D weapon models (with the same cuboid framework as
the artifacts, `gen_models.py`), their inventory icons rendered from the models, and the four
armour sets' inventory icons. (Worn, the sets are their base armour dyed and trimmed; see
`mod/src/rpg/loot/sets.rs`. Horizon's client doesn't yet draw a stack's own equipment asset.)

    python tools/gen_gear.py
"""
from pathlib import Path
import json
import math
import random
import zlib

from PIL import Image

import gen_models as gm
from gen_models import Atlas, Model, noise, solid, stripes, TOOL

ASSETS = gm.ASSETS
TEX = gm.TEX
MODELS = gm.MODELS
ITEMS = gm.ITEMS


# ---------------------------------------------------------------------------------------------
# Icons rendered from a model: the model's front (south) face, laid diagonally the way vanilla
# draws a sword, at 32 x 32.

def render_icon(model, name, size=32, angle=45.0, fill=0.9):
    atlas = model.atlas
    src = atlas.img.load()
    els = model.elements

    def footprint(e):
        (x0, y0, _), (x1, y1, _) = e["from"], e["to"]
        r = e.get("rotation")
        pts = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)]
        if r and r["axis"] == "z":
            a = math.radians(r["angle"])
            ox, oy = r["origin"][0], r["origin"][1]
            pts = [(ox + (x - ox) * math.cos(a) - (y - oy) * math.sin(a), oy + (x - ox) * math.sin(a) + (y - oy) * math.cos(a)) for x, y in pts]
        return pts

    pts = [p for e in els for p in footprint(e)]
    minx, maxx = min(p[0] for p in pts), max(p[0] for p in pts)
    miny, maxy = min(p[1] for p in pts), max(p[1] for p in pts)
    cx, cy = (minx + maxx) / 2, (miny + maxy) / 2
    th = math.radians(angle)
    # The span along the icon's diagonal (model up) and across it.
    along = maxy - miny
    across = maxx - minx
    s = max(along / (size * math.sqrt(2) * fill), across / (size * 0.55), 0.05)
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    out = img.load()
    order = sorted(els, key=lambda e: e["to"][2])
    for j in range(size):
        for i in range(size):
            sx, sy = i + 0.5 - size / 2, size / 2 - (j + 0.5)
            mx = cx + s * (sx * math.cos(th) - sy * math.sin(th))
            my = cy + s * (sx * math.sin(th) + sy * math.cos(th))
            for e in reversed(order):
                px, py = mx, my
                r = e.get("rotation")
                if r and r["axis"] == "z":
                    a = -math.radians(r["angle"])
                    ox, oy = r["origin"][0], r["origin"][1]
                    px, py = ox + (mx - ox) * math.cos(a) - (my - oy) * math.sin(a), oy + (mx - ox) * math.sin(a) + (my - oy) * math.cos(a)
                (x0, y0, _), (x1, y1, _) = e["from"], e["to"]
                if not (x0 <= px < x1 and y0 <= py < y1):
                    continue
                face = e["faces"].get("south") or next(iter(e["faces"].values()))
                u0, v0, u1, v1 = face["uv"]
                k = atlas.size / 16
                u = (u0 + (px - x0) / max(x1 - x0, 1e-6) * (u1 - u0)) * k
                v = (v0 + (y1 - py) / max(y1 - y0, 1e-6) * (v1 - v0)) * k
                c = src[min(int(u), atlas.size - 1), min(int(v), atlas.size - 1)]
                if c[3] < 40:
                    continue
                out[i, j] = (c[0], c[1], c[2], 255)
                break
    # Darken the rim, so the icon reads against any slot.
    rim = []
    for j in range(size):
        for i in range(size):
            if out[i, j][3] == 0:
                continue
            if any(not (0 <= i + di < size and 0 <= j + dj < size) or out[i + di, j + dj][3] == 0 for di, dj in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                rim.append((i, j))
    for i, j in rim:
        r, g, b, a = out[i, j]
        out[i, j] = (int(r * 0.55), int(g * 0.55), int(b * 0.55), a)
    img.save(TEX / f"{name}_icon.png")
    (MODELS / f"{name}_icon.json").write_text(json.dumps({"parent": "minecraft:item/handheld", "textures": {"layer0": f"rpg:item/{name}_icon"}}, indent=2) + "\n")


def weapon(model, name, display=TOOL):
    model.save(name, display)
    render_icon(model, name)
    gm.save_item(name)


def blade_paint(base, edge, fuller=None, glow=None, frames=1):
    """Steel with a bright edge on both sides and an optional darker (or glowing) fuller."""
    tex = noise(base, 6, hash(base) & 0xFFFF)

    def paint(x, y, f, w):
        if x == 0 or x == w - 1:
            return (*edge, 255)
        mid = (w - 1) / 2
        if fuller and abs(x - mid) < 0.6 and y > 1:
            if glow:
                pulse = 0.5 + 0.5 * math.sin((f / frames) * 2 * math.pi - y * 0.5)
                return (int(fuller[0] + (glow[0] - fuller[0]) * pulse), int(fuller[1] + (glow[1] - fuller[1]) * pulse), int(fuller[2] + (glow[2] - fuller[2]) * pulse), 255)
            return (*fuller, 255)
        return tex(x, y, f)
    return paint


def wrap(c1, c2):
    return lambda x, y, f: (*(c1 if (y + x // 2) % 3 else c2), 255)


STEEL = (0xC8, 0xCE, 0xD8)
EDGE = (0xF4, 0xF8, 0xFF)
DARK_STEEL = (0x5A, 0x62, 0x6E)
GOLD = (0xE8, 0xB8, 0x40)
LEATHER = ((0x5A, 0x38, 0x20), (0x3E, 0x26, 0x14))
WOOD = (0x7A, 0x56, 0x34)


def tip(m, x, y, w, mat, z=(7.6, 8.4)):
    """A diamond point (a square turned 45 degrees) centred on (x, y), w across."""
    h = w / math.sqrt(2)
    m.cube([x - h / 2, y - h / 2, z[0]], [x + h / 2, y + h / 2, z[1]], mat, rotation=("z", 45, [x, y, 8]))


# The dagger: a short leaf blade, a gold pommel, a dark wrapped grip.
def dagger():
    a = Atlas("dagger_3d", size=32)
    a.material("blade", 2, 7, lambda x, y, f: blade_paint(STEEL, EDGE)(x, y, f, 2))
    a.material("leaf", 3, 6, lambda x, y, f: blade_paint(STEEL, EDGE, fuller=(0x90, 0x98, 0xA4))(x, y, f, 3))
    a.material("guard", 6, 2, noise(DARK_STEEL, 8, 21))
    a.material("grip", 2, 4, wrap(*LEATHER))
    a.material("gold", 2, 2, noise(GOLD, 10, 22))
    m = Model(a)
    m.cube([7.25, 0, 7.25], [8.75, 1.5, 8.75], "gold")
    m.cube([7.5, 1.5, 7.5], [8.5, 5, 8.5], "grip")
    m.cube([5.5, 5, 7.2], [10.5, 6, 8.8], "guard")
    m.cube([6.75, 6, 7.6], [9.25, 11.5, 8.4], "leaf")
    tip(m, 8, 11.5, 2.5, "blade")
    weapon(m, "dagger", SHORT)


# The scimitar: a blade that widens and sweeps back toward its point; a gold guard.
def scimitar():
    a = Atlas("scimitar_3d", size=32)
    a.material("blade", 3, 6, lambda x, y, f: blade_paint(STEEL, EDGE)(x, y, f, 3))
    a.material("wide", 4, 6, lambda x, y, f: blade_paint(STEEL, EDGE)(x, y, f, 4))
    a.material("guard", 6, 2, noise(GOLD, 10, 23))
    a.material("grip", 2, 5, wrap((0x2E, 0x4A, 0x7A), (0x1E, 0x30, 0x50)))
    a.material("gold", 2, 2, noise(GOLD, 10, 24))
    m = Model(a)
    m.cube([7.25, -1, 7.25], [8.75, 0.5, 8.75], "gold")
    m.cube([7.5, 0.5, 7.5], [8.5, 4.5, 8.5], "grip")
    m.cube([5.5, 4.5, 7.2], [10.5, 5.5, 8.8], "guard")
    m.cube([7, 5.5, 7.6], [9.5, 10.5, 8.4], "blade")
    m.cube([7.4, 10, 7.6], [10.4, 14.5, 8.4], "wide", rotation=("z", -22.5, [8.5, 10.2, 8]))
    m.cube([9.2, 13.2, 7.6], [12.4, 17.2, 8.4], "wide", rotation=("z", -45, [10.2, 13.6, 8]))
    tip(m, 13.4, 16.6, 1.8, "blade")
    weapon(m, "scimitar")


# The battleaxe: two crescent bits on an ash haft, a spike on top.
def battleaxe():
    a = Atlas("battleaxe_3d", size=64)
    a.material("haft", 2, 18, noise(WOOD, 8, 25))
    a.material("grip", 2, 6, wrap(*LEATHER))
    a.material("core", 3, 4, noise(DARK_STEEL, 8, 26))
    a.material("bit", 4, 8, noise((0xA8, 0xB0, 0xBC), 8, 27))
    a.material("edge", 1, 9, solid(EDGE))
    a.material("spike", 1, 3, noise(STEEL, 8, 28))
    m = Model(a)
    m.cube([7.25, 0, 7.25], [8.75, 18, 8.75], "haft")
    m.cube([7.1, 1, 7.1], [8.9, 6.5, 8.9], "grip")
    m.cube([6.5, 13, 6.6], [9.5, 17, 9.4], "core")
    for side in (1, -1):
        x0, x1 = (9.5, 12.5) if side > 0 else (3.5, 6.5)
        m.cube([x0, 12, 7.5], [x1, 18, 8.5], "bit")
        ex = 12.5 if side > 0 else 2.5
        m.cube([ex, 11, 7.6], [ex + 1, 19, 8.4], "edge")
        # The crescent's horns, flaring past the edge.
        hx = 12.6 if side > 0 else 3.4
        m.cube([hx - 0.6, 18.2, 7.6], [hx + 0.6, 19.8, 8.4], "edge", rotation=("z", -22.5 * side, [hx, 18.5, 8]))
        m.cube([hx - 0.6, 9.2, 7.6], [hx + 0.6, 10.8, 8.4], "edge", rotation=("z", 22.5 * side, [hx, 10.5, 8]))
    m.cube([7.5, 17, 7.5], [8.5, 20, 8.5], "spike")
    tip(m, 8, 20, 1.2, "spike", z=(7.5, 8.5))
    weapon(m, "battleaxe")


# The glaive: a long blackwood pole, gold-collared, a single curved blade and a back spike.
def glaive():
    a = Atlas("glaive_3d", size=64)
    a.material("pole", 2, 26, noise((0x3A, 0x2A, 0x22), 6, 29))
    a.material("band", 2, 1, noise(GOLD, 10, 30))
    a.material("collar", 2, 2, noise(GOLD, 10, 31))
    a.material("blade", 3, 6, lambda x, y, f: blade_paint(STEEL, EDGE, fuller=(0x9A, 0xA0, 0xAC))(x, y, f, 3))
    a.material("cap", 2, 1, noise(DARK_STEEL, 8, 32))
    m = Model(a)
    m.cube([7.4, -5, 7.4], [8.6, 22, 8.6], "pole")
    m.cube([7.1, -6, 7.1], [8.9, -5, 8.9], "cap")
    for y in (3, 9, 15):
        m.cube([7.2, y, 7.2], [8.8, y + 1, 8.8], "band")
    m.cube([7, 21, 7], [9, 23, 9], "collar")
    m.cube([7, 23, 7.6], [10, 28, 8.4], "blade")
    m.cube([7.6, 27.5, 7.6], [10.6, 31.5, 8.4], "blade", rotation=("z", 22.5, [8.6, 27.8, 8]))
    tip(m, 7.4, 31.5, 1.6, "blade")
    m.cube([5.2, 23.5, 7.7], [7, 24.7, 8.3], "cap", rotation=("z", -22.5, [7, 24, 8]))
    weapon(m, "glaive", LONG)


# The greatsword: a runeblade, its fuller's runes breathing pale blue (animated).
def greatsword():
    frames = 8
    a = Atlas("greatsword_3d", size=64, frames=frames, frametime=3)
    a.material("blade", 3, 18, lambda x, y, f: blade_paint(STEEL, EDGE, fuller=(0x5A, 0x6A, 0x8A), glow=(0x9A, 0xE0, 0xFF), frames=frames)(x, y, f, 3))
    a.material("point", 2, 2, noise(STEEL, 6, 33))
    a.material("guard", 9, 2, noise(DARK_STEEL, 8, 34))
    a.material("ricasso", 2, 2, noise((0x8A, 0x92, 0x9E), 6, 35))
    a.material("grip", 2, 6, wrap(*LEATHER))
    a.material("gold", 2, 2, noise(GOLD, 10, 36))
    m = Model(a)
    m.cube([7, -3, 7], [9, -1, 9], "gold")
    m.cube([7.4, -1, 7.4], [8.6, 5, 8.6], "grip")
    m.cube([3.5, 5, 7], [12.5, 6.5, 9], "guard")
    m.cube([2.8, 4.4, 7.1], [4, 7.1, 8.9], "gold")
    m.cube([12, 4.4, 7.1], [13.2, 7.1, 8.9], "gold")
    m.cube([7, 6.5, 7.5], [9, 8, 8.5], "ricasso")
    m.cube([6.5, 8, 7.6], [9.5, 26, 8.4], "blade")
    tip(m, 8, 26, 3, "point")
    weapon(m, "greatsword", LONG)


# The warhammer: a great iron head cracked with embers that smoulder (animated).
def warhammer():
    frames = 8
    a = Atlas("warhammer_3d", size=64, frames=frames, frametime=3)
    a.material("haft", 2, 17, noise((0x4A, 0x34, 0x24), 8, 37))
    a.material("grip", 2, 6, wrap((0x6A, 0x24, 0x1C), (0x44, 0x16, 0x10)))
    iron = noise((0x4E, 0x52, 0x58), 10, 38)
    a.material("iron", 10, 6, iron)
    crack = {(1, 1), (2, 2), (2, 3), (3, 3), (4, 2), (5, 2), (6, 3), (7, 3), (7, 4), (8, 4), (4, 4), (3, 5)}

    def ember(x, y, f):
        if (x, y) in crack:
            glow = 0.55 + 0.45 * math.sin(f / frames * 2 * math.pi + x * 0.6)
            return (0xFF, int(0x50 + 0x90 * glow), int(0x10 + 0x30 * glow), 255)
        return iron(x, y, f)
    a.material("ember", 10, 6, ember)
    a.material("plate", 1, 7, noise((0x2A, 0x2E, 0x34), 6, 39))
    a.material("spike", 2, 2, noise((0x8A, 0x90, 0x9A), 8, 40))
    m = Model(a)
    m.cube([7.25, 0, 7.25], [8.75, 17, 8.75], "haft")
    m.cube([7.1, 1, 7.1], [8.9, 6.5, 8.9], "grip")
    m.cube([7, -1, 7], [9, 0, 9], "spike")
    m.cube([3, 15, 5], [13, 21, 11], "iron", faces={"north": "ember", "south": "ember"})
    m.cube([2, 14.5, 4.5], [3, 21.5, 11.5], "plate")
    m.cube([13, 14.5, 4.5], [14, 21.5, 11.5], "plate")
    m.cube([7, 21, 7], [9, 23, 9], "spike")
    tip(m, 8, 23, 1.6, "spike", z=(7.2, 8.8))
    m.cube([7.1, 12.5, 7.1], [8.9, 15, 8.9], "plate")
    weapon(m, "warhammer")


# Long weapons are held lower on the haft so they don't float above the hand.
LONG = json.loads(json.dumps(TOOL))
LONG["thirdperson_righthand"]["translation"] = [0, 6, 1]
LONG["thirdperson_lefthand"]["translation"] = [0, 6, 1]
LONG["firstperson_righthand"]["translation"] = [1.13, 5.2, 1.13]
LONG["firstperson_lefthand"]["translation"] = [1.13, 5.2, 1.13]
LONG["ground"]["scale"] = [0.4] * 3
LONG["fixed"]["scale"] = [0.6] * 3
# Short blades sit higher and a little larger in first person, so they show above the hotbar.
SHORT = json.loads(json.dumps(TOOL))
SHORT["firstperson_righthand"].update({"translation": [1.13, 4.6, 1.13], "scale": [0.6] * 3})
SHORT["firstperson_lefthand"].update({"translation": [1.13, 4.6, 1.13], "scale": [0.6] * 3})


# ---------------------------------------------------------------------------------------------
# Armour. Each set has a palette and its own details; the icons are drawn from half-masks
# (mirrored), the worn textures box by box in the humanoid layout.

SETS = {
    "warden": {"base": (0x4A, 0x52, 0x5C), "dark": (0x26, 0x2C, 0x34), "trim": (0x9A, 0xA4, 0xB0), "glow": (0x40, 0xE8, 0xD0), "light": (0x74, 0x7E, 0x8A)},
    "arcanist": {"base": (0x4E, 0x2C, 0x80), "dark": (0x2A, 0x16, 0x4C), "trim": (0xE8, 0xB8, 0x44), "glow": (0xC0, 0xA0, 0xFF), "light": (0x6E, 0x48, 0xA8)},
    "nightstalker": {"base": (0x30, 0x30, 0x38), "dark": (0x16, 0x16, 0x1C), "trim": (0x6A, 0x50, 0x38), "glow": (0x46, 0xB0, 0x6A), "light": (0x48, 0x48, 0x52)},
    "dragonscale": {"base": (0x46, 0x3C, 0x40), "dark": (0x1C, 0x16, 0x18), "trim": (0xC8, 0x2A, 0x22), "glow": (0xFF, 0x50, 0x30), "light": (0x66, 0x5A, 0x5E)},
}

HALVES = {
    "helmet": ["........", "....####", "..##hhoo", ".#hhoooo", ".#hoooot", ".#hooooo", ".#ho####", ".#ho#...", ".#ho#...",
               ".###....", "........", "........", "........", "........", "........", "........"],
    "chestplate": ["........", "..###...", ".#ht#...", ".#hot###", ".#hoootg", ".##hoooo", "..#hoooo", "..#hootg", "..#hoooo",
                   "..#hoooo", "..#hoooo", "..#ttttt", "..#hoooo", "..######", "........", "........"],
    "leggings": ["........", "........", "..######", "..#ttttt", "..#hoooo", "..#hoo#.", "..#hoo#.", "..#hog#.", "..#hoo#.",
                 "..#hoo#.", "..#hoo#.", "..#ttt#.", "..####..", "........", "........", "........"],
    "boots": ["........", "........", "........", "........", "........", "........", "........", "..####..", "..#ho#..",
              "..#ho#..", "..#tt#..", ".#hoo#..", "#hooo#..", "######..", "........", "........"],
}


def shade(c, k):
    return tuple(max(0, min(255, int(v * k))) for v in c)


def set_pixel(set_key, kind, x, y, rnd):
    """The colour a set gives a pixel of kind o (main), h (highlight), t (trim), g (accent)."""
    p = SETS[set_key]
    jitter = rnd.uniform(0.92, 1.08)
    if kind == "#":
        return p["dark"]
    if kind == "t":
        return shade(p["trim"], jitter)
    if kind == "g":
        return p["glow"]
    if kind == "h":
        return shade(p["light"], jitter)
    if set_key == "dragonscale":
        # Rows of scales, each row offset: a dark lower rim and a bright crown.
        off = 2 if (y // 2) % 2 else 0
        if y % 2 == 1 and (x + off) % 4 == 0:
            return p["dark"]
        if y % 2 == 0 and (x + off) % 4 == 2:
            return p["light"]
    if set_key == "arcanist" and (x * 7 + y * 3) % 23 == 0:
        return p["trim"]  # a stitched gold star
    if set_key == "nightstalker" and (x + y) % 5 == 0:
        return shade(p["base"], 0.8)  # the grain of the leather
    return shade(p["base"], jitter)


def armour_icon(set_key, piece):
    rnd = random.Random(zlib.crc32(f'{set_key}/{piece}'.encode()))
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    px = img.load()
    for y, half in enumerate(HALVES[piece]):
        row = half + half[::-1]
        for x, ch in enumerate(row):
            if ch == ".":
                continue
            kind = ch
            # Each set's mark on the icon.
            if set_key == "warden" and piece == "helmet" and y == 6 and 4 <= x <= 11:
                kind = "g"  # the visor's sea-green glow
            if set_key == "nightstalker" and piece == "helmet" and y == 6 and 4 <= x <= 11:
                kind = "g"  # the half-mask
            if set_key == "arcanist" and piece == "helmet" and y == 2 and x in (7, 8):
                kind = "t"
            if kind == "g" and set_key in ("arcanist", "nightstalker", "dragonscale") and piece != "helmet":
                kind = "t"
            px[x, y] = (*set_pixel(set_key, kind, x, y, rnd), 255)
    img.save(TEX / f"{set_key}_{piece}.png")
    (MODELS / f"{set_key}_{piece}.json").write_text(json.dumps({"parent": "minecraft:item/generated", "textures": {"layer0": f"rpg:item/{set_key}_{piece}"}}, indent=2) + "\n")
    (ITEMS / f"{set_key}_{piece}.json").write_text(json.dumps({"model": {"type": "minecraft:model", "model": f"rpg:item/{set_key}_{piece}"}}, indent=2) + "\n")


def armour_set(set_key):
    for piece in HALVES:
        armour_icon(set_key, piece)


if __name__ == "__main__":
    for build in (dagger, scimitar, battleaxe, glaive, greatsword, warhammer):
        build()
    for s in SETS:
        armour_set(s)
    print("wrote 6 weapons and 4 armour sets")
