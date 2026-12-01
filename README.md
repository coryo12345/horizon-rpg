# Horizon RPG Mod

A mod for [Horizon](https://playhorizon.dev/) (Minecraft: Java Edition 26.3 rewritten in Rust)
that turns the game into a multiplayer RPG. Manual install only; not published on the Horizon
registry.

## Features (planned; see [docs/DESIGN.md](docs/DESIGN.md))

* mcMMO-style skills that level up as you play, with passives and active abilities
* Abilities: leaps, dashes, sword flurries, tree fellers and more, on an ability bar
* Magic: seven schools of spells, mana, spell tomes, wands, staves and robes
* Quests: procedurally generated from NPC tags, repeatable, tracked in a journal
* Towns, cities and economies: procedural kingdoms with capitals, towns and villages joined by
  roads, with inns, waystones and camps along the way, all generated when the world is created
* NPCs with names, professions, schedules and dialogue; travellers on the roads
* New content: dungeons, bosses, trials, affixed loot, new gear

Progress: [docs/PROGRESS.md](docs/PROGRESS.md). Building and testing:
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Install

Requires the Horizon launcher. Native mods are compiled on your machine against your Horizon
build:

```sh
horizon-launcher native-build mod --instance "<your instance>" --trust-native-code
```

Everyone joining a server needs the same mod version. For a dedicated server, export an engine
with `--server-output` (see DEVELOPMENT.md).
