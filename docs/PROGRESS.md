# Progress

The living checklist. Read this first when resuming. The plan is `docs/DESIGN.md`; how to
build and test is `docs/DEVELOPMENT.md`.

## Where we are

**Phase 1: Foundation**, in progress.

### Done
- [x] Researched the mod API (pinned build f1bb66f, Nightly 2026-11-22): hooks, Parts,
      attachments (synced), typed payloads, mod screens/widgets, key mappings, structure types
      with procedural pieces, mod entity types (wandering_trader template), entity Part goals.
- [x] Design document (`docs/DESIGN.md`).
- [x] Build pipeline verified: `native-build` into the `rpg-dev` instance; a test mod greeted
      the player in game.
- [x] Repo layout: `mod/` package, `mod/src/rpg` engine-free core, `core-tests` harness.
- [x] Core util: stable hashing, splittable RNG (xoshiro256**), forward-compatible codec.
      14 tests.

### Next up
- [ ] Profile attachment (PlayerProfile in core + codec, `sync: true`, `copy_on_death`).
- [ ] Skills core: skill table, XP curve, ranks, XP-source table, level-up events (tests).
- [ ] Adapter: XP from block breaks / kills, level-up messages, `/rpg skills` command.

## Phases (from DESIGN §11)
1. Foundation (in progress)
2. Skills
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
