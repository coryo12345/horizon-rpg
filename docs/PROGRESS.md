# Progress

The living checklist. Read this first when resuming. The plan is `docs/DESIGN.md`; how to
build and test is `docs/DEVELOPMENT.md`.

## Where we are

**Phase 2: Skills.** Core skill system and server-side XP are done and verified in game.
Next: client-side passives (break speed), combat passives, then the UI phase.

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

### Next up
- [ ] Break-speed passive (`player_break_speed`, both sides: client reads the synced profile).
- [ ] Combat passives in `living_incoming_damage` (sword crit, axe pierce, unarmed bonus,
      defense reduction, dodge) and Acrobatics roll in `living_fall`.
- [ ] XP for fishing, smelting, brewing, taming (hooks: `item_fished`, `item_smelted`,
      `player_brewed_potion`, `animal_tame`).
- [ ] Then Phase 3: client UI (character screen, keybinds, payloads).

## Phases (from DESIGN §11)
1. Foundation ✅
2. Skills (in progress)
3. UI framework + keybinds
4. Abilities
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
