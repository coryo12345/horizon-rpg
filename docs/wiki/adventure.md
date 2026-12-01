# Delves, Bosses and Trials

> Generated from the mod's data by `core-tests/examples/wiki.rs`. Don't edit by hand: change the code or the generator and re-run it.

## Delves

A delve is a dungeon under a small stone gatehouse by the road. A ladder leads down to 7 to 10 rooms joined by corridors at y=12, guarded by creatures, with chests; the room farthest from the entrance holds the boss. `/rpg delve` names the nearest one and where its boss waits.

| Theme | Guards | Boss body | Boss titles |
|---|---|---|---|
| Crypt | zombie, skeleton, zombie, stray | wither skeleton | the Bone King, the Hollow Lord, the Grave Warden, the Deathless |
| Mine | zombie, cave spider, skeleton, husk | husk | the Tunnel Horror, the Deep Hunger, the Collapsed, the Pit Tyrant |
| Den | pillager, vindicator, pillager | vindicator | the Cutthroat, the Bandit Chief, Red-Hand, the Road Wolf |

## Bosses

A boss wakes when you reach its room: a named creature with a boss bar, much more health and armour, and moves it uses every few seconds: summoning help, a shockwave that throws you back, a curse (wither and slowness), a pounce onto whoever is farthest, and once below half health, a rage. Its level grows with distance from the world's centre. When it falls, everyone hears of it; it drops two pieces of rare-or-better gear, maybe a tome, and coins for whoever struck last. After a few days (3 by default) the delve resets when someone next comes to its entrance: the guards return, every chest is refilled with fresh loot (a broken chest is put back), and the boss waits again.

Coins from a level-10 boss: around 1 gold, 4 silver, 8 copper.

## Shrine trials

Right-click a wayside shrine's altar (on easy difficulty or harder) to call down 3 or 4 waves of foes around it. Stay within 24 blocks and survive them all to earn a ten-minute blessing, coins, and sometimes gear. Each shrine blesses each player once a day.

| Blessing | Effects |
|---|---|
| Blessing of Vigor | regeneration 1, health boost 2 |
| Blessing of Fortune | haste 2, luck 2 |
| Blessing of Might | strength 1, resistance 1 |
| Blessing of Swiftness | speed 2, jump boost 2 |
