# Gear and Loot

> Generated from the mod's data by `core-tests/examples/wiki.rs`. Don't edit by hand: change the code or the generator and re-run it.

Gear drops from monsters (rarely), bosses (always rare or better), shrine trials and some quests. Each piece has a **rarity**, an **item level** (higher further from the world's centre) and **affixes** that add stats. Its name comes from its affixes ("Keen Iron Sword of the Bear"); legendaries also get a title.

## Rarities

| Rarity | Affixes |
|---|---|
| Common | 0 |
| Uncommon | 1 |
| Rare | 2 |
| Epic | 3 |
| Legendary | 4 |

## Affixes

Values roll within about ±20% of these (rarer gear rolls higher).

| Affix | Item level 10 | Item level 30 | Item level 50 |
|---|---|---|---|
| Damage | +1.1 Attack Damage | +2.3 Attack Damage | +3.5 Attack Damage |
| Attack speed | +6% Attack Speed | +10% Attack Speed | +14% Attack Speed |
| Armour | +0.9 Armor | +1.7 Armor | +2.5 Armor |
| Health | +1.8 Max Health | +3.4 Max Health | +5.0 Max Health |
| Movement speed | +3% Movement Speed | +4% Movement Speed | +6% Movement Speed |
| Knockback resistance | +7% Knockback Resistance | +11% Knockback Resistance | +15% Knockback Resistance |
| Luck | +0.8 Luck | +1.4 Luck | +2.0 Luck |
| Spell power | +9% Spell Power | +17% Spell Power | +25% Spell Power |
| Max mana | +16 Max Mana | +32 Max Mana | +48 Max Mana |
| Mana regeneration | +12% Mana Regeneration | +20% Mana Regeneration | +28% Mana Regeneration |
| Skill XP | +4% Skill XP | +8% Skill XP | +10% Skill XP |

Spell power, mana, mana regeneration and skill XP are the mod's own stats: they count while the piece is worn (armour) or held (weapons, wands and staves).

## Bases

| Item | Kind | Slot | Base stats | From item level |
|---|---|---|---|---|
| Stone Sword | melee weapon | MainHand | +4 damage, -2.4 speed | 1 |
| Iron Sword | melee weapon | MainHand | +5 damage, -2.4 speed | 10 |
| Diamond Sword | melee weapon | MainHand | +6 damage, -2.4 speed | 25 |
| Netherite Sword | melee weapon | MainHand | +7 damage, -2.4 speed | 40 |
| Iron Axe | melee weapon | MainHand | +8 damage, -3.1 speed | 10 |
| Diamond Axe | melee weapon | MainHand | +8 damage, -3 speed | 25 |
| Bow | ranged weapon | MainHand | as vanilla | 1 |
| Crossbow | ranged weapon | MainHand | as vanilla | 10 |
| Wand | spell focus | MainHand | +1 damage, -2 speed | 1 |
| Staff | spell focus | MainHand | +3 damage, -3 speed | 15 |
| Leather Cap | armour | Head | 1 armour | 1 |
| Leather Tunic | armour | Chest | 3 armour | 1 |
| Leather Trousers | armour | Legs | 2 armour | 1 |
| Leather Boots | armour | Feet | 1 armour | 1 |
| Chain Coif | armour | Head | 2 armour | 8 |
| Chain Hauberk | armour | Chest | 5 armour | 8 |
| Iron Helmet | armour | Head | 2 armour | 12 |
| Iron Chestplate | armour | Chest | 6 armour | 12 |
| Iron Greaves | armour | Legs | 5 armour | 12 |
| Iron Boots | armour | Feet | 2 armour | 12 |
| Diamond Helm | armour | Head | 3 armour, 2 toughness | 30 |
| Diamond Breastplate | armour | Chest | 8 armour, 2 toughness | 30 |
| Diamond Greaves | armour | Legs | 6 armour, 2 toughness | 30 |
| Diamond Boots | armour | Feet | 3 armour, 2 toughness | 30 |
| Dagger | melee weapon | MainHand | +3 damage, -1.2 speed | 3 |
| Scimitar | melee weapon | MainHand | +5 damage, -2 speed | 14 |
| Battleaxe | melee weapon | MainHand | +9 damage, -3.1 speed | 18 |
| Glaive | melee weapon | MainHand | +6.5 damage, -2.8 speed | 22 |
| Greatsword | melee weapon | MainHand | +9 damage, -3.2 speed | 30 |
| Warhammer | melee weapon | MainHand | +11 damage, -3.4 speed | 36 |
| Arcanist's Hood | armour | Head | 1 armour | 12 |
| Arcanist's Robe | armour | Chest | 4 armour | 12 |
| Arcanist's Skirts | armour | Legs | 3 armour | 12 |
| Arcanist's Slippers | armour | Feet | 1 armour | 12 |
| Warden's Helm | armour | Head | 3 armour, 1 toughness | 18 |
| Warden's Cuirass | armour | Chest | 7 armour, 1 toughness | 18 |
| Warden's Tassets | armour | Legs | 5 armour, 1 toughness | 18 |
| Warden's Sabatons | armour | Feet | 2 armour, 1 toughness | 18 |
| Nightstalker's Mask | armour | Head | 2 armour | 22 |
| Nightstalker's Jerkin | armour | Chest | 6 armour | 22 |
| Nightstalker's Breeches | armour | Legs | 5 armour | 22 |
| Nightstalker's Treads | armour | Feet | 2 armour | 22 |
| Dragonscale Helm | armour | Head | 3 armour, 3 toughness | 35 |
| Dragonscale Hauberk | armour | Chest | 8 armour, 3 toughness | 35 |
| Dragonscale Greaves | armour | Legs | 6 armour, 3 toughness | 35 |
| Dragonscale Boots | armour | Feet | 3 armour, 3 toughness | 35 |

## The forge

Ask any **blacksmith** "Could you work my gear?" with the piece in your hand: rolled gear, or a plain vanilla weapon or armour piece from the table above. They keep its enchantments and wear.

- **Hone** (up to +5): each step adds 8% to its base damage or armour and 6% to its affixes, and a "+N" to its name. It costs coin and the stuff it's made of (iron ingots for iron, diamonds for diamond, leather, string for bows...), more each step.
- **Reforge**: new affixes, rolled again for its rarity and level (honing and element stay). Not for Common pieces.
- **Imbue** (weapons, bows too): work an element into it. A new one replaces the old.

| Element | On every hit | Catalyst |
|---|---|---|
| Flame | sets foes alight | 4 blaze powder |
| Frost | chills foes, slowing them | 8 packed ice |
| Venom | poisons foes | 8 spider eyes |
| Storm | 1 hit in 4 arcs to another foe | 16 copper ingots |
| Radiant | +50% damage to the undead | 12 glowstone dust |
| Vampiric | heals you for 15% of each hit | 4 fermented spider eye |

An iron sword's honing, step by step: +1: 5 silver, 3 iron ingots; +2: 2 gold, 6 iron ingots; +3: 4 gold, 5 silver, 9 iron ingots; +4: 8 gold, 12 iron ingots; +5: 12 gold, 5 silver, 15 iron ingots. Imbuing it costs 1 gold, 2 silver besides the catalyst.
