# Progress

The living checklist. Read this first when resuming. The plan is `docs/DESIGN.md`; how to
build and test is `docs/DEVELOPMENT.md`.

## Where we are

**Phase 4: Abilities** done and verified. Next: Phase 5 (magic).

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

### Next up
- [ ] Break-speed passive (`player_break_speed`, both sides; client uses `client::state`).
- [ ] Phase 5: magic (mana, spells, tomes, gear attributes, spellbook page).

## Phases (from DESIGN §11)
1. Foundation ✅
2. Skills ✅ (break speed pending)
3. UI framework + keybinds ✅
4. Abilities ✅
5. Magic
6. World plan
7. Placement (realm structure type, roads, buildings)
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
