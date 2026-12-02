# Commands and Settings

> Generated from the mod's data by `core-tests/examples/wiki.rs`. Don't edit by hand: change the code or the generator and re-run it.

## Commands

| Command | Who | Does |
|---|---|---|
| `/rpg` | anyone | help |
| `/rpg skills [player]` | anyone | skill levels |
| `/rpg popups <true|false>` | anyone | XP popups on the action bar |
| `/rpg bar <slot> <ability|spell:key|none>` | anyone | set an ability bar slot, 1-15 (6-10 are page II, 11-15 page III; or use the `O` screen) |
| `/rpg realm [place]` | anyone | kingdoms and nearby settlements, or the nearest places of a kind (shrine, delve, inn, ...) |
| `/rpg delve` | anyone | the nearest delve, its boss and where it waits |
| `/rpg npcs` | anyone | residents nearby and where they're heading |
| `/rpg artifacts` | anyone | the world's artifacts: who found them, who bears them |
| `/rpg reputation` | anyone | your standing with every kingdom, and their alliances and rivalries |
| `/rpg story` | anyone | where you are in the main story, your crown shards, and where the person you seek is just now |
| `/rpg story skip / goto <step> / reset / tp` | operators | move through the main story (for testing): skip the current step, jump to a step, start over, or go to the step's place |
| `/rpg stampdelve` | operator | build a Great Delve where you stand, to look at (no boss wakes in it) |
| `/rpg artifact <name>` | operator | grant an artifact that hasn't been found, or restore a lost one (thunderfall, dawnstring, verdant_lantern, hourglass, wyrmhook, midas_coin, wildheart_horn, veil) |
| `/rpg setlevel <player> <skill> <level>` | operator | set a skill's level |
| `/rpg addxp <player> <skill> <amount>` | operator | add skill XP |
| `/rpg resetcooldowns [player]` | operator | clear ability cooldowns |
| `/rpg tome <spell> [tier]` | operator | a spell tome |
| `/rpg mana [player]` | operator | refill mana |
| `/rpg gear [rarity] [level]` | operator | a random piece of gear |
| `/rpg lineup` | operator | still copies of the nearest settlement's kinds of people in a row before you, to see how they look (`/kill @e[tag=rpg_lineup]` clears them) |

Spell keys for `/rpg bar` and `/rpg tome`: `firebolt`, `fireball`, `flame_wave`, `ice_shard`, `frost_nova`, `gust`, `chain_lightning`, `heal`, `entangle`, `blink`, `mana_shield`, `life_drain`, `wither_bolt`, `smite`, `sanctuary`, `blizzard`, `tempest`, `rejuvenate`, `arcane_barrage`, `shadow_step`, `radiance`, `meteor`, `glacial_spike`, `ball_lightning`, `call_of_the_wild`, `gravity_well`, `soul_swap`, `consecrate`, `spectral_steed`. Ability keys: `leap`, `dash`, `super_breaker`, `tree_feller`, `giga_drill`, `bountiful_harvest`, `blade_flurry`, `skull_splitter`, `volley`, `berserk`, `shield_wall`, `lunge`, `hurl_axe`, `piercing_shot`, `shockwave`, `second_wind`, `blast_mining`, `green_thumb`, `anglers_fortune`, `whirlwind`, `execute`, `arrow_rain`, `ground_pound`, `rallying_cry`, `clear_cut`, `earthmover`, `updraft`, `harpoon`.

## Server settings

Each world has `serverconfig/rpg-server.toml` (in single player, the instance's `config/rpg-server.toml`), written on first start and reloaded within a second of saving. The defaults:

```
# Horizon RPG server settings (this world). Changes apply within a second of saving.

# Multiplies all skill XP.
xp_multiplier = 1.0
# Multiplies the coins quests pay.
quest_reward_multiplier = 1.0
# Chance (0 to 1) a monster killed by a player drops a piece of gear.
gear_drop_chance = 0.035
# Multiplies the chance monsters drop spell tomes.
tome_drop_multiplier = 1.0
# Days before a cleared delve's boss and guards return.
delve_reset_days = 3
# Travellers (merchants, wardens, pilgrims) walk the roads.
travellers = true
# At most this many travellers near one player.
travellers_near_player = 2
# Residents move into their homes when a player comes this close (blocks).
resident_reach = 80
```
