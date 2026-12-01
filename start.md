This is a new repository, for you to work in. You are the owner of this code & project, so write maintainable and scalable code. 

The goal here is to write a huge comprehensive mod for the horizon project (minecraft rewrite in rust) - to add tons of RPG features which don't exist in the game. 

See @CLAUDE.md

in the README.md i have listed some of the features I would love to see in this mod. 

Here is some explanaton on each of them:
* MCMMO style skill rankups
MCMMO is an old plugin for minecraft, where doing certain actions would level up the corresponding "skill". So mining stone/ores would level up the mining skill. As you get to higher ranks of the ksill you get bonus passives and things that improve your mining.
We can also have active abilities as needed for this! 

* Abilities
This could come from the skill rankups, or a skill tree, up to you. But fun abilities like a leap, sword slahes, etc... some combat, some utility, some fun.

* Magic Spells
This one is open ended, take inspiration from the irons spells and spellbooks mods for minecraft, but don't copy, come up with a powerful and cool magic system. This should be integrated with the ability system mentioned above somehow. Up to you how yuo want to do mana/cooldowns etc...

* Quests
Add NPCs in the game. They should have quests that they can give the player, and give rewards to the player for completing. Maybe its skill XP for some skill? or items? XP? abilities/apssives, could be anything.
See note below on proedural generation.

* Towns/Cities and economies
Cities/towns/areas in the world should generate procedurally. You have complete control over the world generation with horizon, so we can do anything. This is your place to really get creative in how we generate these. 
The idea would be when we generate a new world, we generate a few regions/kingdoms, each with a capital and some smaller cities and villages. Connect them with roads, and put little camps and interesting thigns along the roads. Get creative.
But these shoudl all "generate" at the start of the world creation some how, and then if a player goes further out into the world, these complex kingdoms dont need to generate. We could have better villages or something that generate, but thats optional. Focus on the "known" areas. 

All of this needs to be prodedural. Generating two worlds should not have the same kingdoms, same layouts, same castles, etc... 
We can generate little pieces of buildings and compose them together to make full buildings, and compose those together to make cities and more. Really think this system through and make something amazing here.
NPCs should also be procedural, including their quests. Not ever npc needs a quest, but some do. We'll need a dialogue system/a way to interact with the npcs in-game. Ui to view the quest, and view all our current quests too. Up to you how to do this nicely. 
You'll likely want to create lists of object types and goals and stuff, so we can proceduraly/randomly generate the quests for npcs. Don't hardcode a list of 10 quests, create lists of data and components that can be combined to create thousands and thousands of quests. Ideally something like a miner npc might have a quest to get him a pick, or ore or stone or maybe even a snack,  lots of options. Tagging npcs as we generate them with labels and thigns based on where they are or what they look like, to decide what types of quests to give them.

Make some NPCs walk around cities, or travel on the roads, etc...
Make this world feel lived in and full, the characters playing are just a part of this world.

* New content and things to explore
Feel free to add new biomes, add new weapons/items/armor, etc... This is the "catch-all" ... just add fun things, that will be fun to explore and find. 

Dungeons/bosses/trials etc... things that players can do to use their skills/abilities is important. Make as many of these repeatable as possible.


-----

So to sumamrize: the goal is to turn minecraft into an RPG game. I've listed things above that i'd like to see, but i am giving you complete flexibilty here on what to add. However, this MUST be multiplayer friendly. This mod will be installed on the horizon server, and on the clients so you can do whatever you like, but everything must be multiplayer friendly!!!!

DO NOT use any assets that you have NOT MADE - unless they are CC0 - if they are, then you MUST include the source & link to the source where you got it from, and said source MUT list it as CC0. Would prefer you to make assets instead though.

The development pattern here is fully agentic. I will have the MCP setup for horizon so you can control the launcher & game as you need, in case you need to test/verify things. Feel free to take screenshots or whatever in game as you need. 

I want you to take some time to design and plan what the end goal should be - then start implementing. Do a piece at a time, testing, documenting, then committing and pushing. Always keep a list of where you are and where you are leaving off, in case a session dies or ends. We need to be able to pick back up at any point. 


Follow my instructions and restictions, but otherwise please be creative and make an awesome experience for me and friend(s) to enjoy. 
