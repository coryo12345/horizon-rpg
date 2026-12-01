# Progress

The living checklist. Read this first when resuming. The plan is `docs/DESIGN.md`; how to
build and test is `docs/DEVELOPMENT.md`.

## Where we are

**Phase 7: Placement** v1 works in game (roads, plazas, roadside places). Next: settlement
layouts and the building composer.

### Done
- [x] Researched the mod API (pinned build f1bb66f, Nightly 2026-11-22). `tools/api.py`
      queries the exact API surface (hooks, types, methods, docs).
- [x] Design document (`docs/DESIGN.md`).
- [x] Build pipeline: `tools/build.sh` (native-build into the `rpg-dev` instance) and
      `tools/test.sh` (core unit tests).
- [x] Core util: stable hashing, splittable RNG, forward-compatible codec, block-state parser.
- [x] Core skills (`mod/src/rpg/skills`): 15 skills, XP curve, ranks, XP source tables,
      passive perk formulas, placed-block tracker. `PlayerProfile` record (`rpg/profile.rs`).
- [x] Adapter (`mod/src/game`):
  - `PROFILE` player attachment (synced, copied on death) and `PLACED` chunk attachment.
  - Session cache of online players (restricted-host hooks read it; flushed each tick).
  - XP from block breaks (`break_block`), combat dealt and taken (`living_damage_post`,
    resolved at tick end), falls. Double drops in `block_drops`. Placed blocks give no XP.
  - Action-bar XP popups, level-up chat line + sound, rank announcements.
  - `/rpg`, `/rpg skills [player]`, `/rpg popups <bool>`, `/rpg setlevel|addxp` (op).
- [x] **Verified in game** (single player): mining XP + level-up, double drops at Mining 100,
      sword XP, defense XP, `/rpg skills`, persistence across restart, survives death,
      placed ore gives no XP.

- [x] Combat passives (`rpg/skills/combat.rs`, `living_incoming_damage`): weapon damage
      bonus, sword crits, axe pierce, unarmed bonus, defense reduction, dodge; Acrobatics
      roll in `living_fall`. Weapon items resolved to `ItemKey`s at `register`.
      **Verified:** Swords 100 iron sword dealt 7.5 (6 × 1.25); "Rolled!" on a fall.
- [x] XP for fishing (`item_fished`), smelting (`furnace_extract`), brewing
      (`player_brewed_potion`), taming (`entity_tame`). Compile-verified only, not yet
      play-tested.

- [x] Client (`mod/src/game/client`): reads its own synced `PROFILE` each client tick into
      `client::state`; `K` keybind (Options > Controls > Horizon RPG); the mod's one screen
      routes pages; **character sheet** (skill list with icons, levels, progress bars; selected
      skill's rank, XP, description, passives; click to select). Layout and text wrapping in
      core `rpg/ui`. **Verified in game** (screenshots: opens on K, click selects, Esc closes).

- [x] Networking (`game/net.rs`): one serverbound channel `rpg:request` carrying core
      `rpg::net::Request` bytes (protocol `"1"`), handled on the main thread. Client input
      hooks queue requests in `client::state.outbox`, sent at the client tick.
- [x] **Phase 4 abilities (first cut).** Core `rpg/abilities`: 11 abilities (Leap, Dash, Super
      Breaker, Tree Feller, Giga Drill, Bountiful Harvest, Blade Flurry, Skull Splitter,
      Volley, Berserk, Shield Wall) with unlock levels, scaling, cooldowns; 5-slot ability bar
      saved in the profile; activation validated server-side. New abilities auto-assign to
      the bar on unlock with a chat announcement. Adapter `game/abilities.rs` applies effects
      (velocity, status effects, AoE strikes, arrow fan, area harvest + replant, Tree Feller BFS).
      Keys `Z X C V B`; HUD ability bar with cooldown sweep; character sheet lists a skill's
      abilities and equips/unequips on click.
      **Verified in game:** Leap, Dash, Super Breaker (haste + triple drops), Tree Feller
      (whole trunk from one chop), Bountiful Harvest (harvest + replant at age 0), Blade
      Flurry (hits only targets in front), Volley (arrow fan), equip from the sheet,
      `/rpg bar`, cooldown sweep on the HUD. Giga Drill, Skull Splitter, Berserk and Shield
      Wall share those code paths but weren't individually played.
- [x] `/rpg bar <1-5> <ability|none>`, `/rpg resetcooldowns [player]` (op).
- [x] Entity spawning is queued in the session and done in `level_tick_post` (a level must be
      in place for `host.summon`).

- [x] **Phase 5 magic (first cut).** Core `rpg/magic`: 7 schools, 15 spells (Firebolt,
      Fireball, Flame Wave, Ice Shard, Frost Nova, Gust, Chain Lightning, Heal, Entangle,
      Blink, Mana Shield, Life Drain, Wither Bolt, Smite, Sanctuary) with tiers I–V, mana
      costs, cooldowns, power scaling with tier and Magic level; `Spellbook` in the profile;
      `Mana` pool (own synced attachment `MANA`, regenerates every 10 ticks). `rpg/actions.rs`
      unifies abilities and spells on the bar (`spell:<key>`). Starter kit: Leap + Firebolt I.
      Adapter `game/spells.rs` (hitscan rays with particle trails, area effects, chain
      lightning, blink teleport); `game/magic.rs` (tome items: one per school, generated
      textures, custom data names spell + tier; reading learns/upgrades; mobs drop tomes,
      witches/evokers most). Client: mana bar above hunger, spellbook page (`P`), spells on the
      HUD bar. Commands: `/rpg tome <spell> [tier]`, `/rpg mana`; `/rpg bar` takes spells.
      **Verified in game:** tome texture, name and lore; reading teaches Fireball II and is
      consumed; spellbook page; mana bar; Firebolt sets a pig alight (+Magic XP); Fireball
      blast without block damage.
      Not yet play-tested individually: the other 13 spells, tome drops from mobs.

### Next up
- [ ] Break-speed passive (`player_break_speed`, both sides; client uses `client::state`).
- [ ] Gear: wands/staves/robes with mana and spell power (custom attributes).
- [x] **Phase 6: world plan core** (`rpg/world`). Terrain grid sampled through a
      `TerrainSampler` trait; procedural languages (5 families, narrowed per kingdom);
      kingdoms (3–5, Poisson-spaced on land, culture, heraldry, temperament); settlements
      (capital, 2–4 towns, 3–6 villages, 2–4 hamlets per kingdom on flat land, plus a starter
      village near spawn); roads (MST + loop edges, A* over slope/water with road reuse,
      Chaikin-smoothed: highways between capitals, roads, trails); roadside POIs (inn,
      waystone, signpost, watchtower at borders, bandit/merchant camps, shrine, ruin, well,
      farmstead; weighted by tier and temperament). Plan has a save codec (~tens of KB).
      Map preview: `cargo run --release --manifest-path core-tests/Cargo.toml --example
      worldmap -- <seed> <out.ppm>` (renders over fake noise terrain). Planning takes ~5 ms
      after sampling.

- [x] **Phase 7 placement v1.** Structure type `rpg:realm` (`data/rpg/worldgen/structure/
      realm.json`, structure set with spacing 1) asks every overworld chunk. First ask plans
      the world through `GenerationContext::base_height` (water = surface above ocean floor)
      and caches it per seed (`game/worldgen.rs`). Core `rpg/world/index.rs` (chunk → road
      columns and anchors), `rpg/world/build/` (voxel builder + generators for plazas and all
      10 roadside places, with signs, loot chests and mobs), `rpg/world/placement.rs`
      (feature per anchor, inn names, signpost destinations, road paving per tier with
      bridges and highway lamps). Road pieces pave at the surface heightmap; feature pieces
      rebuild from saved params and flatten the ground with a beardifier; features on water
      shift to the nearest dry ground. `/rpg realm` lists kingdoms, nearest settlements and
      places. **Verified in game** (new world): highways with lamp posts, roads, town and
      capital plazas with fountains, the starter village's plaza and well, a merchant camp
      with tents, chest and trader llama.

### Next up (Phase 7b: settlements)
- [ ] Settlement layout: streets from the plaza to the roads that arrive, plots along them
      (rpg/world/settlement).
- [ ] Building composer: footprints × floors × wall style × roof × function, palettes by
      culture and local ground (rpg/world/building).
- [ ] Persist the plan to a level attachment (server systems need it after restarts).
- Known: trees can grow beside/onto roadside places after placement (vegetation runs after
  structures); camps now use path/gravel floors. Roads stop at 80% of a settlement's radius
  until streets join them.

## Phases (from DESIGN §11)
1. Foundation ✅
2. Skills ✅ (break speed pending)
3. UI framework + keybinds ✅
4. Abilities ✅
5. Magic ✅ (gear pending)
6. World plan ✅ (core)
7. Placement (v1 ✅; settlements and buildings next)
8. NPCs
9. Quests
10. Economy
11. Adventure content
12. Polish

## Known issues / notes
- `cargo horizon-mod` can't fetch the SDK (upstream release host down). Use `tools/build.sh`.
- No local crates under `mod/src` and no crates.io dependencies (see DEVELOPMENT.md).
- Combat XP classifies targets by id (core table); mod mobs default to the non-enemy rate
  until they're added to `sources::target_multiplier`.
