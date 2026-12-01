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

The API source matching our pin is on the GitHub mirror `rdbtCVS/horizon`:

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
Check `logs` for errors after a run. Test single player, then LAN or dedicated server for
multiplayer behaviour. Dedicated server: `horizon-launcher native-build mod --server-output DIR
--version <tag>` (see the modding book's standalone server export page).

## Conventions

- Logic goes in the core with unit tests. The adapter converts engine data to core types, calls
  the core, and applies the result.
- Generation must be deterministic for a seed: use `rpg::util::rng::Rng` and fork a stream per
  purpose. Never use `std` hashers or global randomness in generation.
- Saved data uses `rpg::util::codec` records with permanent field tags.
- Native mod panics crash the game: no `unwrap()` on engine results in the adapter.
- Commit after each verified step; update `docs/PROGRESS.md` before committing.
