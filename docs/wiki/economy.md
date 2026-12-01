# Coins and Trading

> Generated from the mod's data by `core-tests/examples/wiki.rs`. Don't edit by hand: change the code or the generator and re-run it.

Coins are items (copper, silver, gold; 10 of each make one of the next), so they can be traded between players, stored in chests and lost on death. Quests pay coins; bosses drop them; shrine trials grant them.

## Shops

Right-click a trader and choose "Let's trade". Stock changes every day. Click a line to buy it (change is given), click one of your goods on the right to sell one, right-click to sell all. Traders pay 40% of an item's price when buying from you. Prices vary by kingdom: militant kingdoms pay more for weapons, pious ones for lore and magic, and so on.

| Trader | Sells | Buys |
|---|---|---|
| Blacksmith | tool, weapon, armor, metal | ore, metal, gem, weapon, armor, tool |
| Innkeeper | food | food, crop |
| Merchant | misc, cloth, lore, magic, gem, tool | gem, cloth, monster, lore, misc, magic |
| Stallkeeper | food, crop, cloth, wood | crop, food, wood, stone, cloth |

Travelling merchants on the roads trade too.

## Base values

Before regional prices and the trader's mood.

| Item | Kind | Value |
|---|---|---|
| Wheat | Crop | 1c |
| Carrots | Crop | 1c |
| Potatoes | Crop | 1c |
| Beetroots | Crop | 1c |
| Pumpkins | Crop | 4c |
| Melon slices | Crop | 1c |
| Sugar cane | Crop | 1c |
| Sweet berries | Crop | 1c |
| Apples | Food | 2c |
| Loaves of bread | Food | 4c |
| Cooked steaks | Food | 6c |
| Cooked porkchops | Food | 6c |
| Cooked chickens | Food | 5c |
| Cooked mutton | Food | 5c |
| Cooked cod | Food | 4c |
| Cooked salmon | Food | 5c |
| Raw cod | Food | 2c |
| Raw salmon | Food | 3c |
| Baked potatoes | Food | 3c |
| Pumpkin pies | Food | 8c |
| Cakes | Food | 2s 5c |
| Bowls of mushroom stew | Food | 6c |
| Honey bottles | Food | 8c |
| Eggs | Food | 1c |
| Buckets of milk | Food | 8c |
| Oak logs | Wood | 2c |
| Spruce logs | Wood | 2c |
| Birch logs | Wood | 2c |
| Oak planks | Wood | 1c |
| Sticks | Wood | 1c |
| Charcoal | Wood | 2c |
| Cobblestone | Stone | 1c |
| Stone bricks | Stone | 2c |
| Sand | Stone | 1c |
| Clay | Stone | 1c |
| Bricks | Stone | 3c |
| Glass | Stone | 2c |
| Flint | Stone | 2c |
| Coal | Ore | 3c |
| Raw iron | Ore | 6c |
| Raw copper | Ore | 3c |
| Raw gold | Ore | 1s 2c |
| Redstone dust | Ore | 4c |
| Lapis lazuli | Ore | 6c |
| Iron ingots | Metal | 9c |
| Copper ingots | Metal | 4c |
| Gold ingots | Metal | 1s 8c |
| Iron nuggets | Metal | 1c |
| Diamonds | Gem | 1g 2s |
| Emeralds | Gem | 4s |
| Amethyst shards | Gem | 1s |
| Nether quartz | Gem | 6c |
| Torches | Misc | 1c |
| Lanterns | Misc | 1s 2c |
| Candles | Misc | 4c |
| Buckets | Tool | 2s 8c |
| Shears | Tool | 2s |
| Fishing rods | Tool | 1s |
| Iron pickaxes | Tool | 4s |
| Iron axes | Tool | 4s |
| Iron shovels | Tool | 1s 5c |
| Iron hoes | Tool | 2s 5c |
| Stone pickaxes | Tool | 6c |
| Iron swords | Weapon | 3s |
| Bows | Weapon | 1s 8c |
| Crossbows | Weapon | 3s |
| Arrows | Weapon | 1c |
| Shields | Weapon | 2s 5c |
| Iron helmets | Armor | 5s |
| Iron chestplates | Armor | 8s |
| Iron leggings | Armor | 7s |
| Iron boots | Armor | 4s |
| Leather tunics | Armor | 2s |
| Leather | Cloth | 4c |
| White wool | Cloth | 3c |
| String | Cloth | 1c |
| Feathers | Cloth | 1c |
| Rabbit hides | Cloth | 2c |
| Paper | Lore | 2c |
| Books | Lore | 8c |
| Ink sacs | Lore | 3c |
| Blank journals | Lore | 1s 4c |
| Rotten flesh | Monster | 1c |
| Bones | Monster | 2c |
| Spider eyes | Monster | 4c |
| Gunpowder | Monster | 5c |
| Slimeballs | Monster | 6c |
| Ender pearls | Monster | 3s |
| Blaze rods | Monster | 3s |
| Phantom membranes | Monster | 2s |
| Glowstone dust | Magic | 6c |
| Glass bottles | Magic | 2c |
| Nether wart | Magic | 6c |
| Bottles o' enchanting | Magic | 4s |
| Golden apples | Magic | 1g 6s |
| Name tags | Misc | 4s |
| Saddles | Misc | 5s |
| Leads | Misc | 1s |
