# Development

## Layout

- `mod/`: the mod package the launcher builds. Only `horizon-mod.toml`, `Cargo.toml`, `src/`,
  `assets/` and `data/` may live here (the launcher refuses other Cargo manifests).
- `mod/src/rpg/`: the engine-free core. **Never import `mod_api` here.**
- `mod/src/game/`: the Horizon adapter.
- `core-tests/`: mounts `mod/src/rpg` for `cargo test`.
- `tools/`: scripts.

## Pinned Horizon build

`mod/horizon-mod.toml` pins `[native] horizon = "f1bb66f353cf67f2aa4665293fc75c8d91186fc7"`
(Nightly 2026-11-22, game 26.3, Rust 1.99.1 via the launcher).

## Build and test

```sh
tools/test.sh     # core unit tests: cargo test --manifest-path core-tests/Cargo.toml
tools/build.sh    # native-build mod/ into the "RPG Dev" instance (id rpg-dev): the real compile check
```

`tools/build.sh` runs `horizon-launcher native-build mod --instance rpg-dev`. It compiles the
mod crate against the launcher's prebuilt SDK cache in
`%APPDATA%/horizon-launcher/native/prebuilt/<sha>-x86_64-pc-windows-gnu/`. It takes seconds.
The first time on a machine, add `--trust-native-code`.

Then play: launcher MCP `play` with `instance: rpg-dev` (keep the player's own "Horizon"
instance untouched), or start "RPG Dev" from the launcher.

### Why not `cargo horizon-mod`?

The upstream release host (`github.com/horizon-rust/horizon` releases) is unavailable, so
`cargo horizon-mod new/check` can't fetch the signed SDK into `mod/.horizon/sdk/`. We don't need
it: `native-build` uses the launcher's cached prebuilt SDK. Consequences:

- No local `cargo check` of the adapter: use `tools/build.sh` (it prints compiler errors).
- **No local crates** under `mod/src/` (they need the missing `engine` SDK slice). The core is a
  module tree instead.
- No registry (crates.io) dependencies unless we can pin them with `horizon-launcher native-lock`.
  The core is dependency-free on purpose.

## Looking up the mod API

**First stop: `tools/api.py`.** It queries `surface.json`, the launcher's exact API surface
for our pinned build (every hook with its arguments, every type, handle method and host trait
method, with docs):

```sh
python tools/api.py -k hooks block_drops          # a hook's arguments and docs
python tools/api.py -k methods -x method:Hooks::block_drops   # the hook method's host type
python tools/api.py -x type:ItemDrop              # a type's fields / variants
python tools/api.py -k handles PlayerRef::        # a handle's methods
python tools/api.py -k methods state_string       # host trait methods
python tools/api.py -d "action bar"               # search docs too; -f for full docs
```

Watch the host type each hook receives: many get a restricted host (`LevelHost`,
`LevelRandomHost`, `LoopContext`) that can't read attachments. That's why the adapter keeps a
session cache (`game/session.rs`).

The prose guides and full source matching our pin are on the GitHub mirror `rdbtCVS/horizon`:

```sh
git clone --depth 1 https://github.com/rdbtCVS/horizon.git horizon-src
cd horizon-src
git fetch --depth 1 origin f1bb66f353cf67f2aa4665293fc75c8d91186fc7
git checkout f1bb66f353cf67f2aa4665293fc75c8d91186fc7
```

- `docs/modding/src/`: the modding book (concepts, how-tos).
- `docs/modding/examples/src/`: compiled examples (widget screen, worldgen, structures).
- `crates/horizon-mod-vocab/src/`: the API types `mod_api` re-exports (hosts, handles, events,
  worldgen traits). `grep` here for exact signatures.
- `crates/horizon-mod-vocab/src/hooks/`: one file per hook (795 hooks).

## Testing in game

The launcher's MCP server drives the game: `play` (instance `rpg-dev`, world `devworld`),
`game_wait_ready`, `game_command`, `game_messages`, `game_screenshot`, `game_quit`.
Check the log after a run: the dev instance's log is
`%APPDATA%/horizon/instances/rpg-dev/logs/latest.log` (the MCP `logs` tool reads the default
instance's). Mod warnings are tagged `[rpg]`.

MCP quirks seen so far:
- Right after `play`, `game_wait_ready` can say "not under agent control" while the world
  generates. Wait for `first frame after` in the log, then use `game_command` (it works even
  when `game_wait_ready` doesn't).
- `game_tp` may not move the player; `game_command` with `tp @s X Y Z` does.
- A new world spawns hostile mobs: run `difficulty peaceful` for non-combat tests.
- The first `game_key` tap after a `game_command` is often swallowed (chat closing). Wait a
  few ticks (`game_wait`) and tap twice when testing keybinds.
- `game_messages` can lag behind the screen; `game_screenshot` is the ground truth.
- After `native-build`, quit the game and wait for `horizon-client` to exit before `play`,
  or the old build keeps running.
- Play with `offscreen: true` so the window doesn't take over the desktop; screenshots work.
- Test worlds in `rpg-dev`: `npc1` (starter village with residents), `delve1` (a delve at
  -424, 32 and a shrine at -680, 232). `/rpg realm <place>` and `/rpg delve` find things.
- Screenshots are 1280×720 at GUI scale 3: `game_click_at` takes screenshot pixels ÷ 3.

API gotchas found so far:
- `EntitiesServerHost::summon(dimension, kind, pos, nbt)`: two `&str`s, dimension first.
- Spawning needs a level in place: do it from `level_tick_post`, not a payload handler.
- `PlayerRef::is_spectator` can return `None`; use `game_mode()`.
- `DrawContext::item(key, pos, size)`: `size` is GUI pixels (16 = a slot), not a scale.
- `PlayerRef::name` is server-only.
- No `log` crate: `eprintln!` output doesn't reach `latest.log`. Debug through chat
  (`player.tell`) or the HUD (`/rpg npcs` shows NPC targets).
- Python edits on Windows: write files as UTF-8 (`PYTHONUTF8=1` or `encoding="utf-8"`), or
  non-ASCII text (em dashes) is written as cp1252 and the build fails.
- `ItemStack::shrink` consumes the stack and returns what's left; `PlayerBreakSpeedEvent.state` is
  a raw id (read the block at `pos` instead); `GoalFlags` combine with `union`, not `|`;
  `minecraft:chain` doesn't exist in 26.3 (an unknown id in `Registrar::item_key` crashes at start).

## Multiplayer and dedicated servers

Single player already runs the mod as a separate server and client: every screen (dialogue,
shop, journal) works through the mod's payloads (`rpg:request`, `rpg:dialogue`, `rpg:shop`,
protocol version in `rpg::net::PROTOCOL`), and all state the client draws comes from synced
attachments (profile, mana, NPC looks). The server validates every request (distance to the
NPC, coins, quest state), so a modified client can't cheat trades or quests.

For a dedicated server:

1. Export the server engine with the mod: `horizon-launcher native-build mod --server-output DIR
   --version <tag>` (see the modding book's standalone server export page).
2. Start it on a **new world** so the realm is planned (`level-seed` in `server.properties` picks
   the realm).
3. Every player installs the same build of the mod (`native-build mod --instance ...`); a client
   with a different protocol version is refused at join with a reason.
4. Balance settings live in the world's `serverconfig/rpg-server.toml`.

Not yet run on a dedicated server here (starting one requires accepting the Minecraft EULA).

## The wiki

`docs/wiki/` is generated from the core's data by `core-tests/examples/wiki.rs` (Markdown, and
HTML in `docs/wiki/html/`). After changing skills, abilities, spells, items, prices, quests,
places or commands, regenerate it and commit the result:

    cargo run --release --manifest-path core-tests/Cargo.toml --example wiki

Commands and prose are written in the generator; numbers and lists come from the core.

To read a world's whole main story (every step, speech page, foe and reward) for a test seed:

    cargo run --release --manifest-path core-tests/Cargo.toml --example saga 11

## Conventions

- Logic goes in the core with unit tests. The adapter converts engine data to core types, calls
  the core, and applies the result.
- Generation must be deterministic for a seed: use `rpg::util::rng::Rng` and fork a stream per
  purpose. Never use `std` hashers or global randomness in generation.
- Saved data uses `rpg::util::codec` records with permanent field tags.
- Native mod panics crash the game: no `unwrap()` on engine results in the adapter.
- Commit after each verified step; update `docs/PROGRESS.md` before committing.
