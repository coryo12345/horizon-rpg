# The Realm

> Generated from the mod's data by `core-tests/examples/wiki.rs`. Don't edit by hand: change the code or the generator and re-run it.

## The realm

When a world is created, the mod plans a realm in a 3 km square around spawn: 3 to 5 kingdoms, each with its own language (names of people and places), colours, banner and temperament (militant, mercantile, pious, scholarly or agrarian). Each kingdom has a capital, towns, villages and hamlets on flat land, joined by roads. The land beyond the realm is ordinary Minecraft.

## Settlements

| Kind | Size (radius) | What you'll find |
|---|---|---|
| Capital | 88 blocks | a keep and its lord, temple, taverns, smithies, shops, barracks, a library, market stalls, two ring streets |
| Town | 52 blocks | temple, tavern, smithy, shop, houses, a ring street |
| Village | 30 blocks | a tavern (always in the starter village), smithy, houses, farms |
| Hamlet | 16 blocks | a few houses and farms |

Towns and capitals are walled: a stone ring with towers, and gates where the streets and roads leave, each watched by guards (two at a capital's gates) who keep their post day and night.

Buildings are composed from parts in the kingdom's style (five palettes), with furnished interiors, signs and chests.

## Roads

Highways join capitals (wide, paved, lamp-lit), roads join towns, trails reach villages and hamlets. Bridges cross water. Travellers walk them.

## Places along the roads

| Place | |
|---|---|
| Waystone | a standing stone |
| Inn | a named roadside inn |
| Signpost | names where the road leads |
| Watchtower | guards a border |
| Bandit camp | pillagers and loot; quests send you to clear them |
| Merchant camp | traders resting with their llamas |
| Shrine | start a trial at its altar (see [Adventure](adventure.md)) |
| Ruin | old stones to poke around |
| Well | a well |
| Farmstead | a lone farm |
| Delve | a delve: a dungeon with a boss (see [Adventure](adventure.md)) |
| Citadel | the Hollow Citadel, alone in the wilds: where the main story ends (see [The Main Story](story.md)) |

## The map

`M` (or `J`) opens the Map & Journal. The map shows land you've explored (tinted by kingdom), water, roads, settlements (capitals are always shown), places you've seen, quest markers and you. Scroll or use +/- to zoom, drag to pan, hover for names. Entering a settlement or kingdom shows its name at the top of the screen. `/rpg realm` lists the kingdoms and what's near; `/rpg realm <place>` finds the nearest of a kind.
