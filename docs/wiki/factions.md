# Factions and Reputation

> Generated from the mod's data by `core-tests/examples/wiki.rs`. Don't edit by hand: change the code or the generator and re-run it.

Every kingdom is a faction, and remembers how you've treated it. Your reputation with each runs from -1000 to 1000, in standings. `/rpg reputation` shows yours with every kingdom, and how the kingdoms regard each other. Crossing into a kingdom's land, the banner shows your standing there (unless it's Neutral).

## Standings

| Standing | From | Prices | Quest coin | Will deal with you |
|---|---|---|---|---|
| Hated | -1000 | x1.50 | x0.80 | no: news and directions only |
| Hostile | -599 | x1.50 | x0.80 | no: news and directions only |
| Unfriendly | -249 | x1.20 | x0.80 | yes |
| Neutral | -59 | x1.00 | x1.00 | yes |
| Friendly | 100 | x0.95 | x1.00 | yes |
| Honored | 350 | x0.90 | x1.10 | yes |
| Exalted | 750 | x0.85 | x1.25 | yes |

Traders who'd sell to you also pay you less for what you sell them, by the same factor. People greet you by your standing: an Exalted visitor is hailed as a champion, a Hated one told to leave.

## Deeds

| Deed | Reputation with the kingdom |
|---|---|
| A quest handed in (worth 100 copper / 300 copper) | +26 / +60 |
| A delve's boss slain in its lands | +60 |
| A shrine's trial won in its lands | +15 |
| One of its people killed (travellers too) | -150 |

Quests count for the kingdom of the person who gave them. Bigger quests count for more, up to +60.

## Allies and rivals

Kingdoms have their own politics, settled when the world is made: militant realms clash, merchant realms trade with almost anyone, the pious and the scholarly mistrust each other. A good deed for a kingdom earns a third as much with its allies, and costs a third as much with its rivals. Harm done to a kingdom pleases no one.
