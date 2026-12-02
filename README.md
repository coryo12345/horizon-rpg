# Horizon RPG Mod

A mod for [Horizon](https://playhorizon.dev/) (Minecraft: Java Edition 26.3 rewritten in Rust)
that turns the game into a multiplayer RPG. Manual install only; not published on the Horizon
registry.

## Cory's TODO list
* A generated "main story"?

### TODO items that need more thought
* Building/housing update for variety/quality - TBD on more info
* Nether/end content


## Features

* **Skills** (mcMMO-style): 15 skills level up as you play (mining, woodcutting, swords,
  archery, magic, ...), with passives such as double drops, faster breaking, crits, dodging and
  rolls.
* **Abilities** on a five-slot bar: 28 in all (Leap, Dash, Super Breaker, Tree Feller, Blade
  Flurry, Volley, Lunge, Piercing Shot, Blast Mining, Whirlwind, Execute, Arrow Rain, Ground
  Pound, Rallying Cry, Harpoon and more). Every skill has a path: one ability at level 5, a
  second around 25, and the combat skills a third at 50.
* **Magic**: 29 spells in 7 schools (Meteor, Glacial Spike, Ball Lightning, Call of the Wild,
  Gravity Well, Soul Swap, Consecrate, Spectral Steed and the rest) with tiers I–V, mana, spell
  tomes dropped by monsters, wands and staves that channel spell power.
* **Mounts**: buy a donkey, horse or camel from an innkeeper or stablemaster and call it with its
  riding whistle wherever you are; train it through five tiers (Pony to Legendary Steed). Crypt
  bosses drop nightmares; the Spectral Steed spell raises a ghostly one.
* **A generated realm**: every new world gets 3–5 kingdoms with their own languages, capitals,
  towns, villages and hamlets built from composed buildings, joined by roads with inns,
  waystones, watchtowers, shrines, ruins and bandit camps along the way.
* **NPCs**: every building has residents (families with children, bards who play the tavern of
  an evening) with English names, professions and trades, traits, daily routines and their
  own look (height, hair, beards, hats, dresses, what they carry); they talk (rumours about
  real places, directions), stop and face you while you talk, and merchants, wardens and
  pilgrims travel the roads.
* **Quests**: generated daily by each resident from their profession: gather, hunt, clear a
  bandit camp, deliver a letter to another town, explore, slay a delve's boss, practise a
  skill. Journal (`J`) and an on-screen tracker.
* **Economy**: copper, silver and gold coins; shops with daily stock and regional prices.
* **Adventure**: delves (dungeons under small gatehouses, three themes) with named bosses,
  boss bars and moves; affixed gear from Common to Legendary; shrine trials with daily
  blessings.
* **The forge**: blacksmiths hone gear to +5, reforge its affixes, and imbue weapons with an
  element (Flame, Frost, Venom, Storm, Radiant, Vampiric) that acts on every hit.
* **Weapons and armour sets**: six weapon types with their own 3D models and combat arts:
  the dagger (backstab), scimitar (flurry), battleaxe (cleave), glaive (reach, hamstring),
  greatsword (executioner, its runes glowing) and warhammer (quake, its embers smouldering).
  Four armour sets (Wardenplate, Arcanist's Regalia, Nightstalker's Garb, Dragonscale), each
  dyed and trimmed to its own look, with a bonus for wearing all four pieces.
* **The main story, "The Hollow Crown"**: a long quest chain told across the whole realm, with
  each world's own kingdoms, places and people. Win the trust of every kingdom, take its shard
  of the Hollow Crown from the delve where its founder hid it, hunt the Herald, and storm the
  Hollow Citadel (a fortress built for it in the wilds) to face the Hollow King. `/rpg story`.
* **Factions**: every kingdom remembers how you've treated it, from Hated to Exalted. Quests,
  slain bosses and won trials raise your standing (and its allies'; its rivals' fall); killing
  its people sinks it. Standing sets prices and quest rewards, how people greet you, and
  whether they'll deal with you at all. `/rpg reputation`.
* **Artifacts**: eight one-of-a-kind items, each found once per world and passed hand to hand:
  Thunderfall (a hammer you hurl and call back), Dawnstring (a sun bow that brings down
  Sunfall), the Verdant Lantern (bridges, walls, cages, and a great fist of light that slams down), the Hourglass of Echoes
  (step back three seconds), Wyrmhook (a grappling hook), the Midas Coin (fortune, or a foe
  turned to gold), the Wildheart Horn (a spirit stampede, or a monster charmed to your side)
  and the Veil of the Unseen (vanish, or dance through three foes' shadows). Each has its
  own 3D model in hand, several of them animated (pulsing runes, a flickering flame, rising
  sand, a glinting coin).

**Wiki:** [docs/wiki/index.md](docs/wiki/index.md) (or open `docs/wiki/html/index.html` in a
browser): skills, abilities, spells, gear, items and recipes, prices, quests, the realm, delves,
commands and settings, generated from the mod's data.

Progress and details: [docs/PROGRESS.md](docs/PROGRESS.md). Design:
[docs/DESIGN.md](docs/DESIGN.md). Building and testing: [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Controls

| Key | Action |
|---|---|
| `Z X C V R` | Ability bar slots 1–5 |
| `K` | Character sheet (skills and passives) |
| `O` | Ability bar: put abilities and spells in slots |
| `G` | Next ability bar page (three pages of five slots) |
| `U` | Spellbook |
| `J` / `M` | Map & Journal |
| `H` | Call the artifacts you bear back to you |
| Right-click an NPC | Talk (quests, trade, rumours, directions) |
| Right-click a shrine's altar | Start its trial |

Keys can be changed in Options > Controls > Horizon RPG.

## Commands

`/rpg` (help), `/rpg skills [player]`, `/rpg popups <on>`, `/rpg bar <slot> <ability>`,
`/rpg realm [place]` (kingdoms, nearest settlements, or the nearest places of a kind such as
`shrine` or `delve`), `/rpg delve`, `/rpg npcs`, `/rpg story`. Operators: `/rpg setlevel`, `/rpg addxp`,
`/rpg resetcooldowns`, `/rpg tome <spell> [tier]`, `/rpg mana`, `/rpg gear [rarity] [level]`.

## Install

Requires the Horizon launcher. Native mods are compiled on your machine against your Horizon
build:

```sh
horizon-launcher native-build mod --instance "<your instance>" --trust-native-code
```

The realm is planned when a world is created: use a **new world**. Everyone joining a server
needs the same mod version (clients with another version are refused at join). For a dedicated
server, export an engine with `--server-output` (see [DEVELOPMENT.md](docs/DEVELOPMENT.md)).

## Server settings

Each world has `serverconfig/rpg-server.toml` (in single player, the instance's
`config/rpg-server.toml`), written with comments on first start and reloaded when saved: skill
XP and quest reward multipliers, gear and tome drop rates, delve reset days, travellers on or
off and how many, and how close players must come for residents to move in.

## Assets

Every texture is generated by `tools/gen_textures.py` for this project; see [ASSETS.md](ASSETS.md).
