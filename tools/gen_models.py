#!/usr/bin/env python3
"""Builds the mod's 3D item models (Blockbench-style JSON: cubes, rotations, display
transforms) and their textures, drawn here pixel by pixel. Animated textures get a .mcmeta.

    python tools/gen_models.py

Each model has its own texture atlas: rectangular "materials" (stone, leather, gold...) are
painted into it, and every cube face samples the material it's made of. Model coordinates are
in pixels (0-16 is one block); UVs are in the 0-16 space the game expects.
"""
from pathlib import Path
import json
import math
import random

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "mod" / "assets" / "rpg"
TEX = ASSETS / "textures" / "item"
MODELS = ASSETS / "models" / "item"
ITEMS = ASSETS / "items"


def clamp(v):
    return max(0, min(255, int(v)))


class Atlas:
    """A square texture (`size` px) of named materials, with `frames` animation frames stacked
    vertically."""

    def __init__(self, name, size=32, frames=1, frametime=2):
        self.name, self.size, self.frames, self.frametime = name, size, frames, frametime
        self.img = Image.new("RGBA", (size, size * frames), (0, 0, 0, 0))
        self.px = self.img.load()
        self.materials = {}
        self.cursor = [0, 0, 0]  # x, y, row height

    def material(self, name, w, h, paint):
        """Reserves a w x h patch and paints it with `paint(x, y, frame) -> (r, g, b, a)`."""
        x0, y0, row = self.cursor
        if x0 + w > self.size:
            x0, y0, row = 0, y0 + row, 0
        assert y0 + h <= self.size, f"{self.name}: atlas full at {name}"
        for f in range(self.frames):
            for y in range(h):
                for x in range(w):
                    c = paint(x, y, f)
                    self.px[x0 + x, y0 + y + f * self.size] = tuple(clamp(v) for v in c)
        self.materials[name] = (x0, y0, w, h)
        self.cursor = [x0 + w, y0, max(row, h)]

    def uv(self, name, fw, fh):
        """UVs (0-16 space) for a face fw x fh pixels made of material `name`."""
        x0, y0, w, h = self.materials[name]
        s = 16 / self.size
        fw, fh = max(1, min(w, round(fw))), max(1, min(h, round(fh)))
        return [x0 * s, y0 * s, (x0 + fw) * s, (y0 + fh) * s]

    def save(self):
        self.img.save(TEX / f"{self.name}.png")
        meta = TEX / f"{self.name}.png.mcmeta"
        if self.frames > 1:
            meta.write_text(json.dumps({"animation": {"frametime": self.frametime, "interpolate": True}}, indent=2) + "\n")
        elif meta.exists():
            meta.unlink()


def noise(base, spread, seed):
    rnd = random.Random(seed)
    table = {}

    def paint(x, y, f):
        key = (x, y)
        if key not in table:
            table[key] = rnd.randint(-spread, spread)
        v = table[key]
        return (base[0] + v, base[1] + v, base[2] + v, base[3] if len(base) > 3 else 255)
    return paint


class Model:
    def __init__(self, atlas):
        self.atlas = atlas
        self.elements = []

    def cube(self, frm, to, mat, rotation=None, faces=None, shade=True):
        """A cube from `frm` to `to` (pixels), every face of material `mat` (or per-face
        materials in `faces`: {"north": "gold", ...})."""
        (x0, y0, z0), (x1, y1, z1) = frm, to
        dims = {"north": (x1 - x0, y1 - y0), "south": (x1 - x0, y1 - y0), "east": (z1 - z0, y1 - y0),
                "west": (z1 - z0, y1 - y0), "up": (x1 - x0, z1 - z0), "down": (x1 - x0, z1 - z0)}
        fs = {}
        for face, (w, h) in dims.items():
            m = (faces or {}).get(face, mat)
            if m is None:
                continue
            fs[face] = {"uv": self.atlas.uv(m, w, h), "texture": "#t"}
        e = {"from": list(frm), "to": list(to), "faces": fs}
        if not shade:
            e["shade"] = False
        if rotation:
            axis, angle, origin = rotation
            e["rotation"] = {"angle": angle, "axis": axis, "origin": list(origin)}
        self.elements.append(e)

    def save(self, name, display, gui_light="front"):
        self.atlas.save()
        data = {
            "credit": "Made for Horizon RPG by tools/gen_models.py",
            "textures": {"t": f"rpg:item/{self.atlas.name}", "particle": f"rpg:item/{self.atlas.name}"},
            "gui_light": gui_light,
            "elements": self.elements,
            "display": display,
        }
        (MODELS / f"{name}.json").write_text(json.dumps(data, indent=1) + "\n")
        ITEMS.mkdir(parents=True, exist_ok=True)
        (ITEMS / f"{name}.json").write_text(json.dumps({"model": {"type": "minecraft:model", "model": f"rpg:item/{name}"}}, indent=2) + "\n")


def held_display(gui_rot=(25, -45, 0), gui_scale=0.6, hand_scale=0.85, hand_rot=(0, -90, 35), hand_tr=(0, 5, 1), fp_tr=(1.13, 4.2, 1.13)):
    """Display transforms for a held 3D item: upright in the hand, turned to show its face."""
    return {
        "thirdperson_righthand": {"rotation": list(hand_rot), "translation": list(hand_tr), "scale": [hand_scale] * 3},
        "thirdperson_lefthand": {"rotation": [hand_rot[0], -hand_rot[1], -hand_rot[2]], "translation": list(hand_tr), "scale": [hand_scale] * 3},
        "firstperson_righthand": {"rotation": [0, -90, 25], "translation": list(fp_tr), "scale": [0.68] * 3},
        "firstperson_lefthand": {"rotation": [0, 90, -25], "translation": list(fp_tr), "scale": [0.68] * 3},
        "ground": {"translation": [0, 2, 0], "scale": [0.5] * 3},
        "gui": {"rotation": list(gui_rot), "translation": [0, 0, 0], "scale": [gui_scale] * 3},
        "head": {"rotation": [0, 180, 0], "translation": [0, 13, 7], "scale": [1, 1, 1]},
        "fixed": {"rotation": [0, 180, 0], "scale": [0.75] * 3},
    }




# Display presets. Models are built upright in the X-Y plane (their face toward north/south).
TOOL = {
    "thirdperson_righthand": {"rotation": [0, -90, 0], "translation": [0, 3, 1], "scale": [0.8] * 3},
    "thirdperson_lefthand": {"rotation": [0, 90, 0], "translation": [0, 3, 1], "scale": [0.8] * 3},
    "firstperson_righthand": {"rotation": [0, -90, 25], "translation": [1.13, 2.4, 1.13], "scale": [0.45] * 3},
    "firstperson_lefthand": {"rotation": [0, 90, -25], "translation": [1.13, 2.4, 1.13], "scale": [0.45] * 3},
    "ground": {"translation": [0, 2, 0], "scale": [0.5] * 3},
    "gui": {"rotation": [20, -35, 0], "scale": [0.7] * 3},
    "head": {"rotation": [0, 180, 0], "translation": [0, 13, 7], "scale": [1] * 3},
    "fixed": {"rotation": [0, 180, 0], "scale": [0.8] * 3},
}
# Small things carried in the hand (a lantern by its ring, an hourglass, a coin).
CARRIED = {
    "thirdperson_righthand": {"rotation": [75, 45, 0], "translation": [0, 2.5, 0], "scale": [0.45] * 3},
    "thirdperson_lefthand": {"rotation": [75, 45, 0], "translation": [0, 2.5, 0], "scale": [0.45] * 3},
    "firstperson_righthand": {"rotation": [0, 45, 0], "translation": [1.5, 4.5, -1], "scale": [0.3] * 3},
    "firstperson_lefthand": {"rotation": [0, 225, 0], "translation": [1.5, 4.5, -1], "scale": [0.3] * 3},
    "ground": {"translation": [0, 3, 0], "scale": [0.45] * 3},
    "gui": {"rotation": [25, -40, 0], "scale": [0.65] * 3},
    "head": {"rotation": [0, 180, 0], "translation": [0, 13, 7], "scale": [1] * 3},
    "fixed": {"rotation": [0, 180, 0], "scale": [0.7] * 3},
}
# A bow, as vanilla holds one.
BOW = {
    "thirdperson_righthand": {"rotation": [-80, 260, -40], "translation": [-1, -2, 2.5], "scale": [0.9] * 3},
    "thirdperson_lefthand": {"rotation": [-80, -280, 40], "translation": [-1, -2, 2.5], "scale": [0.9] * 3},
    "firstperson_righthand": {"rotation": [0, -90, 25], "translation": [1.13, 3.2, 1.13], "scale": [0.68] * 3},
    "firstperson_lefthand": {"rotation": [0, 90, -25], "translation": [1.13, 3.2, 1.13], "scale": [0.68] * 3},
    "ground": {"translation": [0, 2, 0], "scale": [0.5] * 3},
    "gui": {"rotation": [0, -25, 0], "scale": [0.8] * 3},
    "fixed": {"rotation": [0, 180, 0], "scale": [0.8] * 3},
}


def solid(c, a=255):
    return lambda x, y, f: (c[0], c[1], c[2], a)


def stripes(c1, c2, period=2):
    return lambda x, y, f: (*(c1 if (x + y) % period == 0 else c2), 255)


def save_item(name):
    """The item definition: the flat icon in inventories, the 3D model everywhere else."""
    data = {
        "model": {
            "type": "minecraft:select",
            "property": "minecraft:display_context",
            "cases": [{"when": "gui", "model": {"type": "minecraft:model", "model": f"rpg:item/{name}_icon"}}],
            "fallback": {"type": "minecraft:model", "model": f"rpg:item/{name}"},
        }
    }
    (ITEMS / f"{name}.json").write_text(json.dumps(data, indent=2) + "\n")


# ---------------------------------------------------------------------------------------------
# Thunderfall: a storm hammer. Leather-wrapped haft, iron-shod, a squat stone head banded in
# silver, its runes pulsing with storm-light (animated).

def thunderfall():
    a = Atlas("thunderfall_3d", size=32, frames=8, frametime=3)
    a.material("leather", 4, 12, lambda x, y, f: (0x6A, 0x42, 0x24, 255) if (x + y) % 4 < 2 else (0x8A, 0x5A, 0x34, 255))
    a.material("steel", 6, 6, noise((0xB8, 0xBC, 0xC8), 12, 2))
    stone = noise((0x6E, 0x7A, 0x90), 14, 3)
    a.material("stone", 12, 7, stone)

    def rune_face(x, y, f):
        pulse = 0.5 + 0.5 * math.sin(f / 8 * 2 * math.pi)
        rune = {(5, 1), (6, 2), (5, 3), (6, 4), (5, 5), (4, 2), (7, 4)}
        if (x, y) in rune:
            return (int(0x60 + 0x9F * pulse), int(0xA0 + 0x5F * pulse), 0xFF, 255)
        return stone(x, y, f)
    a.material("rune", 12, 7, rune_face)
    a.material("silver", 3, 7, lambda x, y, f: (0xE8, 0xEA, 0xF2, 255) if y % 3 else (0xC0, 0xC4, 0xD0, 255))
    m = Model(a)
    m.cube([7, 0, 7], [9, 11, 9], "leather")
    m.cube([6.5, -0.5, 6.5], [9.5, 1, 9.5], "steel")
    m.cube([6.5, 10, 6.5], [9.5, 11, 9.5], "steel")
    m.cube([2, 11, 5], [14, 17, 11], "stone", faces={"north": "rune", "south": "rune"})
    m.cube([1.5, 10.5, 4.5], [3.5, 17.5, 11.5], "silver")
    m.cube([12.5, 10.5, 4.5], [14.5, 17.5, 11.5], "silver")
    m.cube([7, 17, 7], [9, 17.5, 9], "steel")
    m.save("thunderfall", TOOL)
    save_item("thunderfall")


# The Verdant Lantern: dark iron, green glass, and a flame that flickers (animated).

def verdant_lantern():
    a = Atlas("verdant_lantern_3d", size=32, frames=8, frametime=2)
    a.material("iron", 10, 4, noise((0x4A, 0x52, 0x58), 10, 4))
    a.material("iron_dark", 4, 10, noise((0x2E, 0x34, 0x3A), 8, 5))
    a.material("glass", 8, 9, lambda x, y, f: (0x60, 0xE0, 0x80, 110) if 0 < x < 7 and 0 < y < 8 else (0x3A, 0x8A, 0x4A, 200))

    def flame(x, y, f):
        # A tongue of green fire that sways and flickers.
        sway = math.sin((f / 8) * 2 * math.pi + y * 0.7) * 0.9
        cx = 1.5 + sway * (6 - y) / 6
        d = abs(x - cx)
        width = 1.6 * (6 - y) / 6 + 0.3
        if d > width:
            return (0x30, 0xC0, 0x50, 0)
        hot = 1 - d / (width + 0.01)
        bright = 0.75 + 0.25 * math.sin(f * 1.7 + x)
        return (int((0x80 + 0x7F * hot) * bright), int(0xFF * bright), int((0x60 + 0x9F * hot * hot) * bright), 255)
    a.material("flame", 4, 6, flame)
    m = Model(a)
    m.cube([3.5, 0, 3.5], [12.5, 1, 12.5], "iron")
    m.cube([3.5, 10, 3.5], [12.5, 11, 12.5], "iron")
    m.cube([5, 11, 5], [11, 12, 11], "iron")
    for x, z in ((3.5, 3.5), (11.5, 3.5), (3.5, 11.5), (11.5, 11.5)):
        m.cube([x, 1, z], [x + 1, 10, z + 1], "iron_dark")
    # Glass walls (seen through), and the flame within.
    m.cube([4.5, 1, 4.5], [11.5, 10, 11.5], "glass", faces={"up": None, "down": None})
    m.cube([6.5, 1.5, 8], [9.5, 8.5, 8], "flame", shade=False, faces={"east": None, "west": None, "up": None, "down": None})
    m.cube([8, 1.5, 6.5], [8, 8.5, 9.5], "flame", shade=False, faces={"north": None, "south": None, "up": None, "down": None})
    # The ring it hangs by.
    m.cube([7.5, 12, 7.5], [8.5, 15, 8.5], "iron_dark")
    m.cube([6, 14, 7.5], [10, 15, 8.5], "iron_dark")
    m.save("verdant_lantern", CARRIED)
    save_item("verdant_lantern")


# The Hourglass of Echoes: a gold frame, glass bulbs, and violet sand streaming upward.

def hourglass():
    a = Atlas("hourglass_3d", size=32, frames=8, frametime=2)
    a.material("gold", 10, 3, noise((0xD8, 0xA8, 0x40), 14, 6))
    a.material("gold_dark", 2, 12, noise((0x9A, 0x70, 0x22), 10, 7))
    a.material("glass", 6, 6, lambda x, y, f: (0xD8, 0xE8, 0xF4, 90) if 0 < x < 5 and 0 < y < 5 else (0xB0, 0xC8, 0xD8, 170))
    a.material("sand", 6, 4, noise((0xB0, 0x78, 0xF0), 18, 8))

    def stream(x, y, f):
        # Grains rising: dashes moving up the thread, frame by frame.
        on = (y + f) % 3 != 0
        return (0xD8, 0xA8, 0xFF, 255) if on else (0x90, 0x58, 0xD0, 255)
    a.material("stream", 1, 8, stream)
    m = Model(a)
    m.cube([3, 0, 3], [13, 1.5, 13], "gold")
    m.cube([3, 14.5, 3], [13, 16, 13], "gold")
    for x, z in ((3.5, 3.5), (11.5, 3.5), (3.5, 11.5), (11.5, 11.5)):
        m.cube([x, 1.5, z], [x + 1, 14.5, z + 1], "gold_dark")
    # The sand has gathered at the top (it falls upward), a little left below.
    m.cube([5.5, 10, 5.5], [10.5, 13.5, 10.5], "sand")
    m.cube([6.5, 1.5, 6.5], [9.5, 2.5, 9.5], "sand")
    m.cube([7.6, 2.5, 7.6], [8.4, 10, 8.4], "stream", shade=False)
    m.cube([5, 1.5, 5], [11, 7, 11], "glass")
    m.cube([7, 7, 7], [9, 9, 9], "glass")
    m.cube([5, 9, 5], [11, 14.5, 11], "glass")
    m.save("hourglass", CARRIED)
    save_item("hourglass")


# Wyrmhook: a barbed bone hook on a dark chain.

def wyrmhook():
    a = Atlas("wyrmhook_3d", size=32, frames=1)
    a.material("bone", 4, 10, noise((0xE8, 0xE0, 0xC8), 10, 9))
    a.material("bone_dark", 4, 6, noise((0xB8, 0xAC, 0x90), 10, 10))
    a.material("barb", 3, 3, noise((0x4A, 0xC8, 0xB8), 16, 11))
    a.material("chain", 2, 4, lambda x, y, f: (0x8A, 0x96, 0xA0, 255) if y % 2 else (0x5A, 0x64, 0x6E, 255))
    m = Model(a)
    # Shank, the bend, the sweep up to the point, and the barb.
    m.cube([7, 7, 7.25], [8.5, 15, 8.75], "bone")
    m.cube([7.2, 3.5, 7.25], [8.7, 7.5, 8.75], "bone_dark", rotation=("z", 22.5, [8, 7, 8]))
    m.cube([8.5, 2, 7.25], [11.5, 3.5, 8.75], "bone")
    m.cube([10.8, 2.5, 7.25], [12.3, 7, 8.75], "bone_dark", rotation=("z", -22.5, [11.5, 3, 8]))
    m.cube([11.6, 6.5, 7.5], [13.6, 8, 8.5], "barb", rotation=("z", 45, [12.5, 7, 8]))
    m.cube([13, 4.5, 7.5], [14, 6.5, 8.5], "barb")
    # A loop at the top of the shank, then links of chain.
    m.cube([7, 15, 7.5], [8.5, 16, 8.5], "chain")
    for i in range(4):
        y = 16 + i * 2
        if i % 2 == 0:
            m.cube([7.25, y, 7.75], [8.25, y + 2.2, 8.25], "chain")
        else:
            m.cube([7.5, y, 7.5], [8, y + 2.2, 8.5], "chain")
    m.save("wyrmhook", TOOL)
    save_item("wyrmhook")


# The Midas Coin: a thick gold coin, a king's head on its face, a gleam that sweeps across it.

def midas_coin():
    a = Atlas("midas_coin_3d", size=32, frames=10, frametime=2)
    rim = noise((0xC8, 0x90, 0x20), 10, 12)
    a.material("rim", 10, 2, rim)
    king = {(4, 2), (5, 2), (6, 2), (3, 3), (4, 3), (5, 3), (6, 3), (3, 4), (4, 4), (5, 4), (6, 4), (7, 4), (4, 5), (5, 5), (6, 5), (5, 6), (4, 6), (4, 7), (5, 7), (6, 7)}
    crown = {(3, 1), (5, 1), (7, 1), (4, 1), (6, 1)}

    def face(x, y, f):
        gleam = abs((x + y) - (f * 2.4 - 2)) < 1.5
        if (x, y) in crown:
            c = (0xFF, 0xE8, 0x60)
        elif (x, y) in king:
            c = (0xB8, 0x80, 0x18)
        else:
            c = (0xFF, 0xC8, 0x40)
        if gleam:
            c = tuple(min(255, v + 70) for v in c)
        return (*c, 255)
    a.material("face", 10, 10, face)
    m = Model(a)
    m.cube([3, 3, 7.25], [13, 13, 8.75], "rim", faces={"north": "face", "south": "face"})
    # Turned 45 degrees and set just behind the face: the coin's corners round off.
    m.cube([3.6, 3.6, 7.35], [12.4, 12.4, 8.65], "rim", rotation=("z", 45, [8, 8, 8]), faces={"north": "rim", "south": "rim"})
    m.save("midas_coin", CARRIED)
    save_item("midas_coin")


# The Wildheart Horn: a great horn curling up from the mouthpiece to a flared bell, banded with
# green leather.

def wildheart_horn():
    a = Atlas("wildheart_horn_3d", size=32, frames=1)
    a.material("horn_dark", 6, 6, noise((0x8A, 0x6E, 0x48), 10, 13))
    a.material("horn", 6, 6, noise((0xC8, 0xAC, 0x80), 10, 14))
    a.material("horn_light", 8, 8, noise((0xEC, 0xDC, 0xBC), 8, 15))
    a.material("band", 4, 4, stripes((0x4A, 0x9A, 0x3A), (0x3A, 0x7A, 0x2E)))
    a.material("mouth", 6, 6, solid((0x3A, 0x28, 0x18)))
    m = Model(a)
    # An arch: the mouthpiece low at the left, over the top, and down to a wide bell at the
    # right. Each segment sits on the arc, turned along it, a little thicker than the last.
    segs = [(160, 45, 1.6, "horn_dark"), (127, 22.5, 2.2, "horn_dark"), (106, 22.5, 2.2, "band"), (90, 0, 2.8, "horn"),
            (70, -22.5, 3.2, "horn"), (52, -22.5, 3.4, "band"), (34, -45, 3.8, "horn_light")]
    cx, cy, r = 8, 3, 7
    for ang, rot, t, mat in segs:
        x = cx + r * math.cos(math.radians(ang))
        y = cy + r * math.sin(math.radians(ang))
        half_len = 1.6
        m.cube([x - half_len, y - t / 2, 8 - t / 2], [x + half_len, y + t / 2, 8 + t / 2], mat, rotation=("z", rot, [x, y, 8]))
    # The bell: wide and open, facing down and out.
    bx, by = cx + r * math.cos(math.radians(18)), cy + r * math.sin(math.radians(18))
    m.cube([bx - 2.5, by - 2.5, 5.5], [bx + 2.5, by + 1, 10.5], "horn_light", rotation=("z", -45, [bx, by, 8]), faces={"down": "mouth"})
    m.save("wildheart_horn", CARRIED)
    save_item("wildheart_horn")


# Dawnstring: a golden bow, its sun boss glowing at the grip (animated), a bright string.

def dawnstring():
    a = Atlas("dawnstring_3d", size=32, frames=8, frametime=3)
    a.material("gold", 4, 8, noise((0xE8, 0xB8, 0x38), 14, 16))
    a.material("gold_dark", 4, 6, noise((0xA8, 0x78, 0x18), 10, 17))
    a.material("grip", 3, 5, stripes((0x7A, 0x4A, 0x24), (0x5A, 0x34, 0x18)))
    a.material("string", 1, 16, solid((0xFF, 0xF6, 0xD0)))

    def sun(x, y, f):
        glow = 0.6 + 0.4 * math.sin(f / 8 * 2 * math.pi)
        d = math.hypot(x - 1.5, y - 1.5)
        v = max(0.0, 1 - d / 2.4) * glow
        return (0xFF, int(0xB0 + 0x4F * v), int(0x30 + 0x90 * v), 255)
    a.material("sun", 4, 4, sun)
    m = Model(a)
    m.cube([7, 6, 7.5], [9, 10, 8.5], "grip")
    m.cube([6.6, 7, 6.9], [9.4, 9, 9.1], "gold", faces={"north": "sun", "south": "sun"})
    # Upper limb: up from the grip, then back toward the string.
    m.cube([7.5, 9.5, 7.5], [8.5, 13, 8.5], "gold", rotation=("z", 22.5, [8, 10, 8]))
    m.cube([5.8, 12, 7.5], [6.8, 15.5, 8.5], "gold_dark", rotation=("z", 45, [6.3, 12.5, 8]))
    # Lower limb, mirrored.
    m.cube([7.5, 3, 7.5], [8.5, 6.5, 8.5], "gold", rotation=("z", -22.5, [8, 6, 8]))
    m.cube([5.8, 0.5, 7.5], [6.8, 4, 8.5], "gold_dark", rotation=("z", -45, [6.3, 3.5, 8]))
    # The string, from tip to tip behind the grip.
    m.cube([4.4, 1.5, 7.9], [4.6, 14.5, 8.1], "string", shade=False)
    m.save("dawnstring", BOW)
    save_item("dawnstring")


if __name__ == "__main__":
    import importlib.util
    spec = importlib.util.spec_from_file_location("gen_artifacts", Path(__file__).with_name("gen_artifacts.py"))
    flat = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(flat)
    flat.main()  # the flat icons first; the 3D items then point at them for the inventory
    TEX.mkdir(parents=True, exist_ok=True)
    MODELS.mkdir(parents=True, exist_ok=True)
    for build in (thunderfall, verdant_lantern, hourglass, wyrmhook, midas_coin, wildheart_horn, dawnstring):
        build()
    print("wrote 7 3D artifact models")
