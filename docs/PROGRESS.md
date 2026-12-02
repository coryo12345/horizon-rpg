# Progress

The living checklist. Read this first when resuming. The plan is `docs/DESIGN.md`; how to
build and test is `docs/DEVELOPMENT.md`.

## Where we are

Phases 1–11 work in game: skills, abilities, magic, the generated realm, NPCs, quests,
trading, delves with bosses, and affixed gear. Next: Phase 12 polish (config,
balance, server guide), settlement walls and gates.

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

- [x] **Phase 7b settlements.** Core `rpg/world/settlement.rs`: per-settlement layout (pure
      function of the plan): radial streets from the plaza to each arriving road plus more
      into the widest gaps, ring streets in towns (1) and capitals (2), plots on both sides of
      every street and around the plaza rim, footpaths from doors to streets. Required
      buildings by kind and temperament placed nearest the centre first (capital: keep,
      temple, taverns, smithies, shops, barracks...; town: temple, tavern, smithy, shop;
      village: tavern (always in the starter village), smithy, farms), then houses, outskirt
      farms, the odd shop/storehouse. Core `rpg/world/build/buildings.rs`: the composer
      (11 functions × 5 culture palettes × wall styles plain/timbered/stone-base/stone × gable
      or flat roofs × 1–3 storeys, ladders between floors, furnished interiors, tavern/shop
      signs, loot chests), composed facing south and turned with `Build::rotate` (rotates
      facings, sign rotation, axes and side connections; strings interned by
      `util/intern.rs`). `PlanIndex` adds street columns, footpaths and `Anchor::Building`;
      worldgen skips plots in water; building pieces save their spec (`b` int array).
      `/rpg realm` shows building counts and the notable buildings of the settlement you're in.
      Layout preview: `worldmap -- <seed> <out.ppm> <settlement ids...>`.
      **Verified in game** (new world, then reloaded): starter village (2-storey houses, tavern
      with bar/ladder/beds, farms, smithy, well), a 61-building capital with ring streets and a
      crenellated keep, a 19-building town generated after a restart.

### Next up
- [x] Plan persisted: `REALM` level attachment on the overworld (`game/attachments.rs`),
      synced by `worldgen::sync_saved_plan` from `level_tick_post`: saves a fresh plan once,
      or loads the saved one after a restart (worldgen only plans when new terrain generates).
      **Verified:** the plan is written to `dimensions/minecraft/overworld/data/horizon/
      attachments.dat` (~22 KB); the load path relies on the plan codec's round-trip test.
- [x] **Phase 8 NPCs (first cut).** Core `rpg/npc`: residents per building (`NpcId` =
      settlement, plot, slot; house 1–3, tavern innkeeper + 1, smithy, temple, shop, stall,
      barracks 2 guards, library, keep lord + guard), names from the kingdom's language with a
      shared household family name, 2 traits, profession, home/work plots, tags; daily
      routine (`schedule.rs`: home at night, work/plaza/patrol by day, tavern or plaza in the
      evening); dialogue (`dialogue.rs`: greeting from trait × profession × time of day,
      "Any news?" rumours pointing at real bandit camps, ruins, inns, shrines... with
      distance, compass direction and road, "Which way to...?" directions, Work/Trade stubs,
      Farewell). Layout `rpg/ui/dialogue.rs`. Preview: core-tests example `npcs`.
      Adapter `game/npc.rs`: entity type `rpg:npc` (`data/rpg/horizon/entity_type/npc.json`,
      template `minecraft:wandering_trader`, no invisibility potions via
      `mob_effect_applicable`); a population director (overworld `level_tick_post`) moves
      residents in when a player comes within 80 blocks of their home (4 per pass), names
      them, tags them with the `NPC` entity attachment, records them in the `POPULATION`
      level attachment (dead ones are replaced after 2 days); a routine goal walks them to
      their schedule's target in 16-block steps; the director opens doors NPCs stand at and
      closes them after. Right-click (`entity_interact_specific`, `acting_player`) opens the
      dialogue page (clientbound `rpg:dialogue`, answers via `Request::Dialogue`).
      `/rpg npcs`. **Verified in game:** residents spawn at ground level in front of their
      homes, walk their routines, the innkeeper opened the tavern door, went behind the bar
      and the door closed; conversation opens on right-click, "Any news?" gave a rumour about
      a real merchant camp (right distance and direction), Farewell closes the screen.
- [x] NPCs stop and face you while you talk (a `Listen` goal holds them while the
      conversation lasts; it lapses after 30 s of silence or 8 blocks of distance; closing the
      screen says farewell). **Verified in game.**
- [x] NPC looks: core `rpg/npc/look.rs` (skin tone shared by a household, face, hair style and
      colour, outfit by profession: tunic, apron, robe, armour, with colours). The look rides in
      the synced `NPC` entity attachment (old saves get one when identified). Client
      `game/client/npc_render.rs` registers an entity renderer for `rpg:npc`: a humanoid of boxes
      (legs and arms swing with the walk cycle, head turns and tips, topples on death) textured
      with generated grey 16×16 sprites (`textures/entity/npc_*`) tinted per resident.
      **Verified in game:** distinct residents (blacksmith in apron, farmers in tunics).
- [x] Travellers on roads: core `rpg/npc/travel.rs` (appear 40–90 blocks from a player on a road
      outside towns; walk 14-block steps along the road) and `npc::traveller` (merchants who
      trade, road wardens, pilgrims; named in the road's kingdom's language; id with
      `settlement = TRAVELLER`). The director sends one every ~25 s while fewer than two are
      near a player, on standable ground; they leave at the road's end or when nobody is within
      160 blocks; one stuck in rough terrain hops ahead while unseen (or leaves after ~40 s).
      Not saved: ones left from a previous session are discarded. `/rpg npcs` shows where each
      NPC is heading. **Verified in game:** merchants, wardens and pilgrims appear and talk
      ("Travelling Merchant" with Trade), a merchant walked 33 blocks along its road in 15 s.
- [x] **Walls, gates and gate guards.** Towns and capitals (core `Layout::walls`): a ring wall
      4 blocks outside the buildings, a gate wherever a radial street or an arriving road
      crosses it, towers beside each gate and every ~30 blocks. Built per chunk on the terrain by
      `WallPiece` (stone bricks with moss and cracks, battlements, chiseled lintels over gates).
      Gate guards are residents (`NpcId.plot >= GATE_PLOT`: two per capital gate, one per town
      gate) who keep their post day and night. **Verified in game:** a capital's wall, towers and
      a gate; guards walking to their posts.
- [x] **Phase 9 quests.** Core `rpg/quest`: `Quest` = giver + `Objective` (Gather, Hunt — optionally
      near a place, Clear a bandit camp, Deliver a letter to a resident of another settlement,
      Explore a POI, Practice a skill) + `Reward` (coins priced from the objective's worth ×
      settlement wealth × giver traits, skill XP, vanilla XP, sometimes an item or a spell tome)
      + text from trait openers × profession bodies (`quest/pools.rs`, all data tables). Each
      NPC's offers are seeded by (npc, day), so they refresh daily and every player sees the
      same ones. `QuestLog` in the profile (max 6 active, recently finished remembered, pinned
      quest) advances from kills (`living_death` source), skill XP (`grant_xp`) and positions
      (once a second). Dialogue: "Need a hand?" lists offers, an offer shows its reward, accept,
      and turn-in choices appear at the giver (or the letter's recipient); gathered items are
      taken on turn-in. Journal page (`J`) with Track/Abandon, HUD tracker (title, next step,
      distance and direction). Preview: core-tests example `quests`. **Verified in game:**
      accept a gather quest, hand in (items taken, coins paid), journal, tracker with live
      gather count. Kill/explore/deliver progress is unit-tested, not yet played.
- [x] **Phase 10 economy.** Coins `rpg:copper_coin`/`silver_coin`/`gold_coin` (10:1, generated
      textures); core `rpg/economy`: item value table (~100 vanilla items, goods kinds),
      regional price factors by kingdom temperament, change-making (`pay`), shops
      (`economy/shop.rs`: stock by profession, refreshed daily, buy-back at 40%). Traders
      (blacksmith, innkeeper, merchant, stallkeeper) open a shop screen from "Let's trade":
      click to buy, click to sell one, right-click to sell all; the server validates and moves
      items and coins. **Verified in game:** sold 10 iron ingots, bought a bucket with change.
      `/rpg npcs` lists nearby residents with entity ids and professions.
- [x] Trees off roads: newly generated overworld chunks (`chunk_load`, `new`) are queued and a
      few per tick have logs, leaves and vines cleared from their road and street columns
      (vegetation generates after structures). **Verified:** a new world's village streets and
      road are clear.
- [x] Tree clearing covers the whole inside of settlements (to the wall), not only streets,
      sparing building footprints; about a chunk's worth of columns per tick. **Verified:** a
      capital in a forest comes out clear inside its wall.
- [x] All three palettes seen in game so far look right (Southern terracotta, Northern slate and
      timber, spruce); walls show on the map as rings once seen.
  Buildings sit at their centre's height (beardifier smooths the rest); doors can be a
  block or two off the street on slopes. Mod `eprintln!` (unknown block-state warnings)
  doesn't reach `latest.log`, so block strings are only checked visually. Two of the five
  palettes haven't been seen in game yet.

- [x] **Phase 11a: gear.** Core `rpg/loot`: rarities (Common → Legendary, 0–4 affixes), 24 bases
      (vanilla swords, axes, bows, armour sets; the mod's `rpg:wand` and `rpg:staff`), 11
      affixes (vanilla attributes: damage, attack speed, armour, health, speed, knockback
      resistance, luck; the mod's: spell power, max mana, mana regen, skill XP), item level from
      distance to the world's centre, names from affix words ("Attuned Iron Helmet", "Keen
      Diamond Sword of the Bear", legendaries get a title). Adapter `game/gear.rs` writes name,
      lore, attribute modifiers (with the base item's own stats) and the gear in custom data;
      reads worn/held gear once a second into the session (`GearStats` feed mana, regen, spell
      power and skill XP). Monsters drop gear (3.5%). Wand and staff: generated textures,
      crafting recipes (amethyst + sticks, + gold for the staff); a plain one still channels
      spells. `/rpg gear [rarity] [level]` (op). **Verified:** boss drops with name, lore and
      modifiers; wearing a +18 mana helmet raised max mana to 118.
- [x] **Phase 11b: delves and bosses.** New POI kind `Dungeon` (planner weights by road tier).
      Core `rpg/world/build/dungeon.rs`: 7–10 rooms on a 5×5 grid (16-block cells) at y=12, a
      spanning tree of 3-wide corridors, the boss room farthest from the entrance; three themes
      (crypt, mine, bandit hideout) choose blocks, light, decorations, guards and loot tables; a
      stone gatehouse with a sign over a ladder shaft. Worldgen builds it knowing the surface
      height; only the gatehouse settles the ground. Core `rpg/boss.rs`: boss name (kingdom
      language + theme title), level and stats, moves (summon, shockwave, curse, pounce,
      enrage under half health). Adapter `game/delves.rs`: the boss wakes when a player nears its
      lair (tagged with the `BOSS` attachment so it's found again), a purple boss bar for
      everyone in the arena, moves on a cooldown with action-bar callouts; on death the delve
      is cleared (`DELVES` level attachment), everyone hears of it, the boss drops two rare+
      pieces, maybe a tome, and the killer gets coins; after 3 days the guards return and the
      boss waits again. `/rpg delve` names the nearest delve, its boss and lair.
      **Verified in game:** gatehouse shaft, rooms and corridors (hideout theme), boss spawn
      with bar, shockwave callout, death announcement, gear + tome drops.

- [x] **Shrine trials** (core `rpg/trial.rs`, adapter `game/trials.rs`): right-click a wayside
      shrine's altar (difficulty above peaceful) to summon 3–4 escalating waves around it, with
      a yellow boss bar counting the wave; leave (24 blocks) or die and it's lost. Winning grants
      a 10-minute blessing (Vigor, Fortune, Might or Swiftness), coins and sometimes gear; each
      shrine once a day per player (`trials` in the profile). **Verified in game:** 3 waves,
      "Trial won!", blessing and coins, refused again the same day.
- [x] Delve quests: guards, priests and lords ask you to slay a named delve boss (a Hunt near
      its lair); scholars send you to look at delves; rumours mention delves and their bosses.
- [x] Break-speed passive (`player_break_speed`, both sides with the same synced profile):
      Mining/Woodcutting/Excavation blocks break up to +40% faster. Compile-verified.
- [x] `/rpg realm <place>` lists the nearest places of a kind (shrine, delve, inn, ...).

- [x] **Phase 12 (part): server settings** (`rpg/config.rs`, `game/config.rs`): a per-world
      `rpg-server.toml` (written with comments, reloaded on save, bad lines reported and
      ignored) for XP and quest-reward multipliers, gear and tome drop rates, delve reset days,
      travellers, and resident reach. README lists features, controls and commands;
      DEVELOPMENT.md has a multiplayer/dedicated-server section.

- [x] HUD fixes: the mana bar, ability bar and tracker hide whenever a screen is open (pause
      menu, inventory, chat); bar slots show their bound key (Z X C V B, or whatever is set in
      Controls, with S-/C-/A- for modifiers). **Verified in game.**
- [x] **Ability bar page** (`L`, core `rpg/ui/loadout.rs`, client `loadout.rs`): every ability and
      spell as tiles (locked ones dimmed with how to unlock them), the five slots with their
      keys; pick a tile then a slot, pick up a filled slot to move it (swaps), right-click a slot
      to empty it; details and cooldown/mana of the hovered one. Side tabs on every page
      (Character, Ability Bar, Spellbook, Map & Journal). **Verified:** moved Leap from Z to V.
- [x] **Map & Journal** (`J` or `M`; core `rpg/world/atlas.rs`, `rpg/ui/atlas.rs`; client
      `atlas.rs`). The plan now keeps a coarse land grid (heights, water, kingdom borders; older
      saves load without it). The server sends each player an `Atlas` (kingdoms, settlements,
      decimated roads, named places, land; ~30 KB) on the `rpg:atlas` channel. The client
      records explored 32-block cells (saved per realm in `horizon-mod-data/rpg/explored/`),
      draws explored land tinted by kingdom, water, roads, settlements (capitals always),
      places, quest markers (clamped to the edge when off the map) and you; scroll or +/- to
      zoom (1–32 blocks per pixel), drag to pan, tooltips name what's under the cursor. Quests
      on the left; selecting one centres the map on it. A banner names the settlement or
      kingdom you enter ("Orialla, capital of the Principality of Oraena"). **Verified in game.**

- [x] **Wiki** (`docs/wiki/*.md`, `docs/wiki/html/*.html`): 13 pages (getting started, skills
      with XP tables and passives, abilities, magic, gear and affixes, items and recipes, coins
      and prices, quests by profession, the realm, delves/bosses/trials, people, commands and
      settings), generated from the core's data by `core-tests/examples/wiki.rs`.

- [x] Verified in game: kill credit (`living_death` source → the player's session) pays a boss's
      coins to its killer (the same path counts hunt-quest kills), and a cleared delve refills
      after its reset days (guards repopulated, boss waiting again).

- [x] Delve chests restock on reset (`dungeon::chests` lists them; `delves::restock` gives each a
      fresh loot table and seed, and puts back any chest that was broken). **Verified in game:**
      an emptied boss chest and a broken one both came back with loot after the reset.

- [x] **More abilities and spells; XP rebalance.** Eight abilities give most skills a second
      step at level 25 (Lunge, Hurl Axe, Piercing Shot, Shockwave, Second Wind, Blast Mining,
      Green Thumb) and Fishing its first (Angler's Fortune: Luck and double fishing XP). Six
      spells bring every school to three (Blizzard, Tempest, Rejuvenate, Arcane Barrage, Shadow
      Step, Radiance). Combat XP was 4x damage x target worth: one delve took Swords to ~12. Now
      1x (a zombie is ~40 XP, ten stone), bosses count 1.5x per point rather than as the mob
      they're built on, and the curve is `150 + 24·L^1.5` (~4k XP to 10, ~173k to 50, ~963k to
      100), so a first delve is a few levels. The character sheet shows the key an ability is
      bound to. **Verified in game:** Piercing Shot through three zombies, Shockwave, Blast
      Mining (no self-damage), Tempest on three husks, Radiance double on undead, Arcane Barrage
      only in front, Shadow Step behind and facing the target, invisible; Blizzard; Green Thumb
      wheat 0 → 2.

- [x] **Review fixes; a third wave of abilities and spells.** Review of the last batch found
      area abilities and spells hurting the mod's NPCs, villagers, golems and pets (now only
      foes: `rpg/targeting.rs`); Fireball's and Blast Mining's real explosions hurting
      bystanders and breaking builds (Fireball's blast is now only a show; Blast Mining breaks
      Mining blocks only, as the player, never the ground under them). Effects that play out
      over seconds run on a tested `Timeline` (`rpg/timeline.rs`, `game/pulses.rs`). New:
      Whirlwind, Execute, Arrow Rain, Ground Pound, Rallying Cry (level 50 for the combat
      skills), Clear Cut, Earthmover, Updraft, Harpoon; spells Meteor, Glacial Spike, Ball
      Lightning, Call of the Wild (summoned wolves leave after their time, and any left by a
      restart are sent away on load), Gravity Well, Soul Swap, Consecrate. Slot 5's default
      key moved from B (Horizon's emote wheel) to R. **Verified in game:** every one of them;
      villagers untouched by Whirlwind and Arrow Rain; Ground Pound without fall damage; the
      chest beside a Blast Mining blast intact; placed leaves kept by Clear Cut; wolves at 40
      health and gone after a restart.

- [x] **NPC overhaul.** Residents have English names (core `rpg/npc/names.rs`: given names
      by sex, family names from the household's trade, a place or a forebear; lords keep their
      kingdom's tongue, places too) and townsfolk a trade ("Weaver of Togdal"). New residents:
      children (families of two often have one; they play in the plaza, home before dark,
      chatter instead of news, no errands) and bards (taverns; they sing a verse about a real
      place when asked for news, and play generated songs in the evening: core
      `rpg/npc/music.rs`, pentatonic AABA phrases over a bass on note-block sounds, with note
      particles). Looks gained sex, height (children drawn small, big heads), 8 faces, 8 hair
      styles, beards, hats (straw, cap, feathered, circlet, kerchief, mortarboard), dresses and
      doublets, trouser colours, and things carried (pack, lute, sword, book, hammer); old saved
      looks still load. The trader body loses its potion and trading goals (no more going
      invisible at night) and its mumbling is cut to a soft one-in-six; potion and vanishing
      sounds are silenced. Taverns take about eight of an evening (the nearest to home); a
      capital's 15-strong jam at one tavern door is gone. Saved NPCs are refreshed to their
      current name and look when they load. `/rpg lineup` (op). **Verified in game:** English
      names, lineup of every kind of person (child visibly small), bard music heard with note
      particles, bard's ballad, no invisibility at night, tavern crowd down to ~9.

- [x] **Ability bar pages.** Three pages of five slots (`TOTAL_SLOTS` 15, slots numbered across
      pages; old five-slot saves load onto page I). `G` flips pages (`Request::BarPage`, protocol
      3; the page is saved in the profile, and the client shows the asked-for page at once);
      the HUD shows a pip per page; the Ability Bar screen has I/II/III tabs; the character
      sheet and spellbook say which page a slot is on; `/rpg bar` takes 1-15. Default keys moved
      off vanilla's: Ability Bar `O` (was `L`, which opened Advancements) and Spellbook `U`
      (was `P`, social interactions). **Verified in game:** Meteor on page II cast with `Z`
      after `G`; the page survives a restart; tabs switch pages; `O` opens the screen.

- [x] **Mounts.** Core `rpg/mounts.rs`: breeds (donkey, horse, camel, nightmare = skeleton
      horse), five tiers of training (speed, jump, health within vanilla's horse ranges), titles
      (Pony, Courser, Charger, Destrier, Legendary Steed...), prices and training costs, names.
      A mount lives in its **Riding Whistle** (`rpg:whistle`, generated texture; custom data
      holds breed, tier, name, coat, id). Using it (`game/mounts.rs`) summons the mount tamed,
      saddled, with the tier's attributes, and seats the player; using it again sends it home,
      as does a minute unridden, falling 48 blocks behind, or logging out. Only the owner takes
      the reins; a mount that dies rests 2 minutes and drops nothing (summon tag); riding your
      own trains Taming. Innkeepers (donkey, horse) and new **Stablemasters** (in half of town
      and capital storehouses; camels too) offer "About the stables...": buy, or train the mount
      whose whistle is held. Crypt bosses drop a nightmare's whistle (40%), bandit chiefs a
      tier III horse (20%). New Shadow spell **Spectral Steed** (a temporary nightmare to ride).
      `pulses::summon`/`dismiss` now shared by wolves and mounts (orphans cleared on load).
      Ability Bar tiles shrank to fit 29 spells. Wiki page `mounts.md`. **Verified in game:**
      bought Bolt the Pony from an innkeeper (coins and change right), called and rode it (speed
      attribute 0.2, owner set), Taming XP from riding, whistle sends it home (no saddle
      dropped), trained to Courser and Charger, unridden horse went home after a minute,
      Spectral Steed III (25-health nightmare), its death message and no drops.

- [x] **The forge.** Core `rpg/loot/forge.rs`: honing (+1 to +5: +8% base damage/armour and
      +6% affixes a step, for coin and the piece's own material), reforging (new affixes for the
      rarity and level), imbuing weapons with an element (Flame, Frost, Venom, Storm, Radiant,
      Vampiric) for a catalyst; `on_hit` says what an element does. `Gear` gained `honed` and
      `imbue` (appended to its codec; older gear loads). Blacksmiths offer "Could you work my
      gear?" for the held piece (`Scene::held`), plain vanilla weapons and armour included; the
      adapter re-checks and charges, then writes the gear onto the same stack (enchantments and
      wear kept). Imbued hits: Radiant scales damage in the damage hook; the rest run at tick
      end (`ImbuedHit` queue: fire, slowness, poison, healing, an arc of lightning to the next
      foe). **Verified in game:** honed a plain iron sword to +1 (5.4 damage, 3 ingots and 5
      silver taken), imbued Flame (a husk burned), honed an enchanted sword (Sharpness kept),
      the page offers the next step after honing.

- [x] **Artifacts.** Core `rpg/artifacts.rs`: four one-of-a-kind items (Thunderfall the storm
      hammer, Dawnstring the sun bow, the Verdant Lantern, the Hourglass of Echoes), each with a
      use power and a sneak-use power and cooldowns, where each can be found (delve themes,
      shrines), the `Ledger` (found by whom and when, who bears each; codec, level attachment
      `ARTIFACTS`), the Lantern's construct shapes and the Hourglass's echoes. Adapter
      `game/artifacts.rs`: items with their own drawn textures (`tools/gen_artifacts.py`),
      unbreakable, glinting; Thunderfall's throw is an item display flying out and back
      (smiting foes it passes, back to the same slot); Stormcall's lightning is drawn, not real
      (real bolts burn towns); Sunfall is a pulse column; Lantern bridges and walls are lime
      glass placed only in air and removed after 15 s (and on shutdown); Rewind teleports to
      the oldest of 3 s of echoes and restores the health of then; Stillness freezes foes.
      Dawnstring's arrows burn and triple damage to undead. Dropped artifacts are invulnerable
      and never expire (`item_expire`); `H` (`Request::CallArtifacts`, protocol 4) calls home
      the bearer's artifacts lying in loaded places. Bosses (25%, by theme) and won shrine
      trials (1 in 12) grant an unfound artifact; the world hears of it. `/rpg artifacts`,
      `/rpg artifact <key>` (op). Wiki page `artifacts.md`. **Verified in game:** granted
      once only (second refused), Thunderfall's throw hit two husks and came back to its slot,
      Stormcall killed the husk in range only, Lantern bridge and wall appeared and faded,
      Rewind returned position and full health, Sunfall burned a husk, a dropped Thunderfall
      answered `H` from 25 blocks.

- [x] **Four more artifacts** (eight in all): **Wyrmhook** (grapple: flung toward where the
      hook bites, with slow falling; reel: drag a foe to your feet), **the Midas Coin** (flip:
      heads blesses with strength, speed and luck, tails hails gold on nearby foes and drops a
      few coins; golden touch: a foe freezes, glows, and drops 40-120 copper in coin and gold
      nuggets if it dies gilded), **the Wildheart Horn** (stampede: six strides of spirit beasts
      trampling and tossing foes; charm: a monster fights the nearest other foe for 30 s, never
      its charmer; bosses refuse), **the Veil of the Unseen** (vanish: invisible and swift, and
      monsters hunting you drop the trail; shadow dance: behind up to three foes in turn, a
      strike each). Drawn textures; core tests for the grapple arc, the flip, gilded worth.
      Fixes found in testing: an artifact granted to a dead player was lost (now it lands at
      their feet); the reel's own hit knocked the foe away (hit first, then pull);
      `/rpg artifact <key>` (op) restores a copy of a lost artifact. **Verified in game:**
      grapple 20 blocks onto a ledge, reel from 16 blocks to the feet, tails paid coins, a
      gilded husk dropped 4 silver 6 copper and nuggets, a charmed zombie fought two others,
      stampede tossed a zombie 12 blocks, shadow dance struck two zombies from behind, and
      four artifacts lost in a river when the tester drowned came back with `H`.

- [x] **Factions.** Core `rpg/faction.rs`: each kingdom is a faction; reputation -1000..1000 in
      seven standings (Hated, Hostile, Unfriendly, Neutral, Friendly, Honored, Exalted) with price
      and quest-reward factors, greetings, and whether people deal with you; deeds (quests by
      their worth, delve bosses, shrine trials, murders) spill a third to allies and cost a third
      with rivals (relations from temperament and the seed, symmetric). Reputation lives in the
      profile (record field 8). Adapter `game/factions.rs`: deeds recorded at quest turn-in (the
      giver's kingdom), boss deaths (the delve's), trial wins (the shrine's), and NPC murders
      (the resident's or traveller's), with a chat line on every change of standing (Exalted:
      "hailed as a Champion"). Dialogue (`Scene::standing`): greeting by standing; Hostile and
      Hated get news and directions only. Shops reprice (`Shop::reprice`); quest coin scales.
      The region banner shows your standing. `/rpg reputation`. Wiki page `factions.md`.
      **Verified in game:** `/rpg reputation` lists three kingdoms with a rivalry; killing three
      residents took Skystfraness to Unfriendly then Hostile (the rival kingdom unmoved); a bard
      then greeted "We know what you've done" and offered only news, directions and farewell.

- [x] **Great Delves.** About a third of delves
      (by seed) in worlds planned from now on are Great: 13-18 rooms on a 7x7 grid, two warden
      rooms (a named elite with 70 health and a chest), rows of pressure-plate arrow traps
      (dispensers below, loot table `rpg:traps/arrows`), a larger arena, and a lord ("Overlord of
      the Deep") with 2.5x health that grows with the party (+60% a player), rallies two wardens
      at 2/3 and 1/3 health, and drops 3 pieces (one epic+), a tome, double coin and artifacts
      twice as often. `WorldPlan::great_delves` (codec, false for older saved plans; the saved
      plan's flag wins over a fresh one) keeps old worlds' delves exactly as built; the feature
      piece carries "great" so it rebuilds as planned. `/rpg realm delve` names delves.
      Traps are sprung by the mod, not redstone (an arrow from beneath passes through whoever
      stands on the plate): stepping on a trap plate (a stone plate over an upward dispenser)
      drops two arrows from murder holes in the ceiling, rearming after 2.5 s. Wardens have 60
      health and 6 armour and keep their own weapon's hit (a raised attack on a vindicator's axe
      killed a player at once). `/rpg stampdelve` (op) builds a Great Delve where you stand, for
      a look. **Verified in game** (stamped): the Great Smugglers' Den with 2 "Bandit Lieutenant"
      wardens, 18 trap dispensers, 10 chests filled; a trap hit the player from the ceiling. The
      lord's rally and party scaling are unit-tested, not yet fought.

- [x] **3D artifacts, the Lantern's constructs, hidden spells.** `tools/gen_models.py` builds
      cuboid ("Blockbench-style") models and their texture atlases in code: Thunderfall (a
      banded stone hammer, runes pulsing), the Verdant Lantern (flickering green flame), the
      Hourglass (violet sand streaming up), Wyrmhook (bone hook on a chain), the Midas Coin (a
      gleam sweeping its face), the Wildheart Horn (an arched horn), Dawnstring (a gold bow, its
      sun boss glowing); the Veil stays flat. Animated textures use `.png.mcmeta`. Each item
      definition selects on `display_context`: the flat icon in inventories, the model in hand,
      on the ground, in frames and on stands. Artifacts lost the enchantment glint (it hid the
      models). The Lantern's Fist is now a real fist of light (seven block displays: back of
      the hand, four knuckles, thumb, forearm) that rises over where you aim, hangs, falls and
      slams (14 damage, knock-up); a new Cage shuts a foe in glass for 6 s. Artifact sneak
      powers read the live shift key (the crouch pose lagged, so a quick sneak-and-use fired the
      wrong power). Spells and abilities not yet earned show as "?"/"???" in the spellbook,
      loadout and character sheet. **Verified in game:** all models on stands, on the ground
      and in first person; fist and cage on a zombie; the hidden spellbook.

- [x] **New weapons and armour sets.** Six weapon bases (`rpg:dagger`, `scimitar`, `battleaxe`,
      `glaive`, `greatsword`, `warhammer`; content items on sword/axe templates) with 3D models
      from `tools/gen_gear.py` (the greatsword's fuller runes and the warhammer's ember cracks
      are animated; inventory icons are rendered from the models). Each has an art
      (`rpg/loot/arts.rs`): Backstab +75% from behind, Flurry (every third hit in a run strikes
      again), Cleave (40% to foes beside), Hamstring (+1.5 reach, slows), Executioner (+60%
      under 35% health), Quake (knock-up, 30% splash). Arts resolve after the hit, queued from
      the damage hook. Four armour sets (`rpg/loot/sets.rs`), 16 bases: Wardenplate (iron,
      diamond "silence" trim; Resistance I), Arcanist's Regalia (violet leather, gold "spire";
      +25% spell power, +40 mana, mana regen), Nightstalker's Garb (charcoal leather, emerald
      "eye"; Speed I), Dragonscale (netherite, redstone "rib"; fire immunity). Set bonuses
      need all four pieces. The looks are dye and trim components because Horizon's client
      doesn't yet draw a stack's own `equippable` asset (tested: the item's default wins). The
      mod's weapons skip the epic glint, which washed out their models. `/rpg gear <rarity>
      <level> <base>` makes a chosen base. **Verified in game:** all six weapons in hand and in
      the hotbar; all four looks worn; the Warden set's Resistance; Quake's splash on a second
      zombie (20 → 13.5).

- [x] **The main story, "The Hollow Crown"** (`rpg/story`, adapter `game/story.rs`). Composed
      per world from its plan (`Saga::of`): a prologue in the starter village (a ruin's ashen
      dead, a black sigil, the capital's loremaster and the old tale); a chapter per kingdom,
      home first then nearest capital (an audience; a trust task by temperament: bandit chief,
      shrine trial, tribute, Ash-Scribe, Blightbringer; sometimes a sealed letter to a town; the
      founder's vault in a delve, whose shardwarden rises once the delve's lord is down; the
      shard back to the keeper with a piece of the lore; ambushes on some roads); an interlude
      with the Herald, who flees at 40%; the finale at the **Hollow Citadel** (new worldgen,
      `build/citadel.rs`, placed by the planner in the wilds far from settlements and roads:
      walls, four towers, gatehouse, courtyard, throne hall, soul-fire spire) with its gate
      warden, the Herald and the Hollow King (giant wither skeleton, rallies his guard); an
      epilogue. Text in `story/script.rs`, paged for the dialogue box. Steps are quests
      (`Quest.story`, new objectives Meet / Slay / Trial), so the journal, tracker and map show
      them; the story never fills a quest slot and can't be abandoned. Story foes: boss bar,
      the delve bosses' moves, party scaling, shared credit, sent back if left alone or if no
      one is on their step. Story NPCs glow; `/rpg story` says where they are. Chapter banner
      on the HUD. Crown Shard keepsake item. Older worlds end in their farthest delve.
      `cargo run --release --manifest-path core-tests/Cargo.toml --example saga [seed]` prints a
      world's whole story. Fixed on the way: letter deliveries couldn't be handed in (talking
      to the recipient never met the objective). **Verified in game:** the story starting on
      join with the prologue heading; the paged speech and reply; a champion rising at its ruin
      with bar and moves, its fall told and the next step given; the chapter banner; the
      citadel built in the world; the gate warden waking; the Hollow King rising in the throne
      hall and the ending (narration, legendary gear, server-wide announcement, epilogue); a
      vault sealed until its delve's lord fell, then the shardwarden rising and the shard given.

### Still open
- Fight a Great Delve's lord in game (rally at 2/3 and 1/3, party scaling).
- Play the main story through without skips (balance of the story foes; the trust tasks).
- Custom worn armour textures once Horizon's client honours a stack's `equippable` asset.
- A dedicated-server run (needs the Minecraft EULA accepted for the server; not done without
  the owner's consent). Single player exercises the same client/server split and payloads.
- A balance pass from real play (XP curve, quest rewards, boss health, gear values); every knob
  that matters is in `rpg-server.toml` or one table in the core.
- Two building palettes not yet seen in game; trees right beside buildings may overhang.

## Phases (from DESIGN §11)
1. Foundation ✅
2. Skills ✅ (break speed pending)
3. UI framework + keybinds ✅
4. Abilities ✅
5. Magic ✅ (gear pending)
6. World plan ✅ (core)
7. Placement ✅
8. NPCs ✅ (skins, travellers pending)
9. Quests ✅
10. Economy ✅
11. Adventure content ✅ (delves, bosses, gear, shrine trials)
12. Polish (settings, docs ✅; dedicated-server run, balance pass pending)

## Known issues / notes
- `cargo horizon-mod` can't fetch the SDK (upstream release host down). Use `tools/build.sh`.
- No local crates under `mod/src` and no crates.io dependencies (see DEVELOPMENT.md).
- Combat XP classifies targets by id (core table); mod mobs default to the non-enemy rate
  until they're added to `sources::target_multiplier`.
