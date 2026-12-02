//! The words of the main story. Each function writes one scene from the world's own names; the
//! builder in `story/mod.rs` decides which scenes a world gets and in what order.
//!
//! Speech is plain text, split into dialogue pages by [`super::pages`] (paragraphs, marked by a
//! blank line, always start a new page).
use super::{Lore, Person, count_word};
use crate::rpg::world::plan::{Kingdom, Settlement, Temperament, dist};

/// The names every scene may use.
#[derive(Clone, Debug)]
pub struct Ctx {
    pub lore: Lore,
    /// Your home kingdom, its capital, and the village the tale starts in.
    pub home: String,
    pub home_capital: String,
    pub starter: String,
}

fn n_word(c: &Ctx) -> &'static str {
    count_word(c.lore.shards)
}

// ---- the prologue ----

/// Told the first time a player enters the world.
pub fn opening(c: &Ctx, elder: &Person) -> Vec<String> {
    vec![
        "Grey ash is drifting on the wind, though no fire burns anywhere in sight.".into(),
        format!("In {}, they say {} the {} has been asking after travellers.", c.starter, elder.name, elder.role),
    ]
}

pub fn elder_first(c: &Ctx, elder: &Person, site: &str, dir: &str) -> (String, String, String, String) {
    let speech = format!(
        "So you're the traveller they spoke of. Good. I need someone who isn't afraid of the dark.\n\n\
         Three nights now, ash has fallen on {starter} out of a clear sky. And the herders swear the dead are walking at {site}, {dir} of here. Grey things, they say, with eyes like cold coals.\n\n\
         I'm too old to go and look, and our young ones are too frightened. Will you go to {site} and see what stirs there? Whatever it is, put it down.",
        starter = c.starter
    );
    (
        "Ashes on the Wind".into(),
        format!("Speak with {} in {}.", elder.name, c.starter),
        speech,
        format!("I'll go to {site}."),
    )
}

pub fn sigil_found(foe: &str, elder: &Person) -> Vec<String> {
    vec![
        format!("{foe} comes apart into grey ash, and the wind takes it."),
        "Something clatters onto the stones where it stood: a sigil of black iron, cold as deep winter, shaped like a crown broken in two.".into(),
        format!("{} will want to see this.", elder.name),
    ]
}

pub fn elder_return(c: &Ctx, elder: &Person, loremaster: &Person, capital: &str) -> (String, String) {
    let _ = elder;
    let speech = format!(
        "You're back, and in one piece! Let me see what you've found.\n\n\
         ...Gods. A broken crown, on black iron. My grandmother used to frighten us with this mark when we wouldn't sleep. The Hollow Crown, she called it: the sign of the emperor who would not die. Children's stories, I always thought. But stories don't leave ash on your doorstep.\n\n\
         This is beyond me, and beyond {starter}. Take it to {capital}, to {lm}, the {role} there. If anyone in {home} knows what this means, it's them. It's a long road. Go carefully.",
        starter = c.starter,
        lm = loremaster.name,
        role = loremaster.role,
        home = c.home,
    );
    ("The Black Sigil".into(), speech)
}

pub fn loremaster_tale(c: &Ctx, lm: &Person, kingdom: &str) -> (String, String, String) {
    let _ = lm;
    let n = n_word(c);
    let speech = format!(
        "A traveller from {starter}, carrying... let me see that. Sit down. No, truly, sit. You've brought me something I hoped I would never hold.\n\n\
         Long before {kingdom}, before any of the kingdoms, this land was one empire, and its last emperor was {emperor}. He feared death above everything, and at the end he found a way to cheat it. He forged a crown of black iron and poured his own soul into it. The Hollow Crown.\n\n\
         While the crown endured he could not die, and neither could the dead he raised to march for him. The Hollow, the old books call them. Grey, and cold, and never tired.\n\n\
         It took {n} heroes to end him: the founders of the {n} kingdoms. They stormed {citadel}, broke the crown into {n} shards, and sealed him beneath his own throne. Each founder carried one shard home and hid it where only their heirs would know to look.\n\n\
         For a thousand years the shards have slept, and so has he. Ash on the wind and the dead in the fields mean the seal is failing. Someone is waking the Hollow, and that someone will want the shards. With the crown whole again, {emperor} will rise.\n\n\
         We have to reach the shards first.",
        starter = c.starter,
        emperor = c.lore.emperor,
        citadel = c.lore.citadel,
    );
    ("The Old Tale".into(), speech, "Where do I begin?".into())
}

/// Added to the loremaster's tale: where your own kingdom's shard lies.
pub fn home_vault(c: &Ctx, founder: &str, vault: &str, dir: &str) -> String {
    format!(
        "Our own shard first. {founder} hid it in {vault}, {dir} of {capital}. The chronicles say the vault opens only when its lord has fallen, and that something was left to guard the shard itself. Be ready for both.",
        capital = c.home_capital
    )
}

// ---- a kingdom's chapter ----

pub fn audience(c: &Ctx, kingdom: &Kingdom, capital: &Settlement, keeper: &Person) -> (String, String, String, String) {
    let greet = match kingdom.temperament {
        Temperament::Militant => format!("You've come a long way to stand in my hall with a sword on your hip, stranger. Speak quickly. {} has no patience for riddles.", kingdom.name),
        Temperament::Mercantile => format!("Another petitioner. Everyone who comes to {} wants something, friend. The question is always what they'll pay for it.", capital.name),
        Temperament::Pious => "Peace be with you, traveller. You carry a heavy darkness. I could feel it from across the hall.".into(),
        Temperament::Scholarly => format!("Ah. You're the one the riders spoke of, carrying the shard of {}. Yes, word travels. Words are what we do best here.", c.home),
        Temperament::Agrarian => format!("Sit, sit. You've road dust on you from here to {}. Now, what brings you so far from home?", c.home),
    };
    let speech = format!(
        "{greet}\n\n\
         ...The Hollow Crown. So it's true. We've had ash on the wind for a month, and I told myself it was a fire in the hills.\n\n\
         Yes, {kingdom}'s founder hid a shard, and yes, I know where. But I will not give the secret of {kingdom} to a stranger on the strength of one sad story and a lump of black iron. You'll have to earn it.",
        kingdom = kingdom.name,
    );
    (
        format!("An Audience in {}", capital.name),
        format!("Seek out {}, the {} of {}, and ask for the {} shard.", keeper.name, keeper.role, capital.name, kingdom.name),
        speech,
        "What would you have me do?".into(),
    )
}

pub fn trust_bandits(c: &Ctx, kingdom: &Kingdom, chief: &str) -> (String, String, Vec<String>) {
    let _ = c;
    let ask = format!(
        "In {kingdom} trust is earned with steel. A bandit chief who calls himself {chief} holds {{place}}, {{dir}} of here, and bleeds our roads dry. My soldiers can't find him; perhaps you can. Break his band and bring me the news, and then we'll speak of shards.",
        kingdom = kingdom.name
    );
    let taunt = format!("A horn sounds from the tents. \"Another hero!\" laughs {chief}, hefting an axe. \"Cut them down, lads!\"");
    let end = vec![format!("{chief} falls, and his band scatters into the hills. The road will be safer for a while."), "Word of it will reach the capital before you do.".into()];
    (ask, taunt, end)
}

pub fn trust_shrine(c: &Ctx, kingdom: &Kingdom, place: &str, dir: &str) -> String {
    let _ = c;
    format!(
        "Our founder's spirit keeps watch over {place}, {dir} of the city. Those who would be trusted with the founder's secret must face its trial and win. Go, kneel at the altar, and stand fast against what comes. If the spirit judges you worthy, {kingdom} will too.",
        kingdom = kingdom.name
    )
}

pub fn trust_scribe(c: &Ctx, kingdom: &Kingdom, name: &str) -> (String, String, Vec<String>) {
    let _ = c;
    let ask = format!(
        "Something has been burning our oldest records. Archives at {{place}}, {{dir}} of here, were found as ash, and the watchmen saw a grey figure in a scholar's robes walking out of the smoke. They call it {name}. If it finds the founder's writings before you find the shard, it will all be for nothing. Stop it. Then come back to me.",
    );
    let _ = kingdom;
    let taunt = format!("Pages of ash whirl up into the air, and a robed figure turns to face you, its eyes like embers: {name}!");
    let end = vec![format!("{name} crumbles, and the burning pages settle, unread."), "Among the ash you find a scrap of an old map, marked with a crown. Better take it back.".into()];
    (ask, taunt, end)
}

pub fn trust_blight(c: &Ctx, kingdom: &Kingdom, name: &str) -> (String, String, Vec<String>) {
    let _ = c;
    let ask = format!(
        "We are a land of farmers, and something is killing our farms. Where it walks the wheat turns grey and the cattle won't rise. The folk call it {name}. It was last seen at {{place}}, {{dir}} of here. End it, and {kingdom} will owe you more than I can say, a shard's secret included.",
        kingdom = kingdom.name
    );
    let taunt = format!("The grass around you greys and dies in a ring. Something shambles out of it, trailing ash like seed: {name}!");
    let end = vec![format!("{name} falls into the grey grass. Already, at the edges, there's a little green."), "The farmers will sleep tonight.".into()];
    (ask, taunt, end)
}

pub fn trust_tribute(c: &Ctx, kingdom: &Kingdom, count: u32, label: &str) -> String {
    let _ = c;
    match kingdom.temperament {
        Temperament::Mercantile => format!(
            "Nothing in {} is given away, not even secrets. Especially not secrets. The vault's old wards were paid for in gold, and they'll want paying again. Bring me {count} {label} and we'll call it a fair trade.",
            kingdom.name
        ),
        Temperament::Militant => format!("If the dead are coming, our smiths need iron. Bring me {count} {label} for the armouries, and I'll know you're with us."),
        Temperament::Agrarian => format!("A hard winter is coming and the ash has spoiled half our stores. Bring me {count} {label} for the granaries, and I'll know you care for {} as I do.", kingdom.name),
        Temperament::Scholarly => format!("The ash has burned half our library. Bring me {count} {label} to start again with, and I'll know you value what we keep."),
        Temperament::Pious => format!("Our temple keeps a vigil for the dead, and the vigil needs light. Bring me {count} {label}, and the founder's spirit will know your heart."),
    }
}

pub fn keeper_reveals(c: &Ctx, kingdom: &Kingdom, keeper: &Person, founder: &str, vault: &str, dir: &str) -> (String, String) {
    let _ = (c, keeper);
    let speech = format!(
        "It's done, then. I'll admit I didn't think you'd manage it. Very well: a bargain is a bargain.\n\n\
         {founder} hid {kingdom}'s shard in {vault}, {dir} of the city. The vault opens only when its lord has fallen, and the chronicles say something old was left to guard the shard itself. Bring it here when you have it. I want to see it with my own eyes before it leaves {kingdom}.",
        kingdom = kingdom.name
    );
    (speech, format!("I'll go to {vault}."))
}

pub fn keeper_sends_letter(c: &Ctx, kingdom: &Kingdom, keeper: &Person, lord: &Person, town: &Settlement) -> (String, String) {
    let _ = (c, keeper);
    let speech = format!(
        "It's done, then. You've earned the secret. The trouble is, I don't hold it.\n\n\
         When {kingdom} was young, the founder gave the vault's secret to one house and the vault's key to another, so no one could ever take the shard alone. The secret is kept in {town}, by {lord}. Take this letter under my seal. They'll tell you what they know.",
        kingdom = kingdom.name,
        town = town.name,
        lord = lord.name,
    );
    (speech, format!("I'll carry it to {}.", town.name))
}

#[allow(clippy::too_many_arguments)]
pub fn letter_read(c: &Ctx, kingdom: &Kingdom, keeper: &Person, lord: &Person, town: &Settlement, founder: &str, vault: &str, dir: &str) -> (String, String, String, String) {
    let _ = c;
    let speech = format!(
        "A letter, under {keeper}'s seal? Let me... I see. I see.\n\n\
         My family has kept this secret for thirty generations, and I'd hoped to die without having to tell it. {founder} hid {kingdom}'s shard in {vault}, {dir} of {town}. The way in is guarded by the vault's lord, and the shard by something worse.\n\n\
         Go, and gods go with you. And when this is over, I'd like my nights back.",
        keeper = keeper.name,
        kingdom = kingdom.name,
        town = town.name,
    );
    (
        format!("A Letter for {}", town.name),
        format!("Carry {}'s letter to {} in {}.", keeper.name, lord.name, town.name),
        speech,
        format!("I'll find {vault}."),
    )
}

pub fn vault(c: &Ctx, kingdom: &Kingdom, founder: &str, vault: &str, warden: &str, is_delve: bool) -> (String, Vec<String>) {
    let _ = c;
    let brief = if is_delve {
        format!("Descend into {vault}. Defeat its lord, then the warden that rises to guard {founder}'s shard.")
    } else {
        format!("Search {vault} for {founder}'s shard, and defeat whatever guards it.")
    };
    let end = vec![
        format!("{warden} breaks apart, and the ash of it settles over a stone casket."),
        format!("Inside, on a bed of old bones, lies the Shard of {}: a curved sliver of black iron that hums faintly against your palm.", kingdom.name),
        "For a moment you hear a voice, very far away, saying your name.".into(),
    ];
    (brief, end)
}

/// The keeper's words over a returned shard: a piece of the old story and where to go next.
#[allow(clippy::too_many_arguments)]
pub fn shard_returned(
    c: &Ctx,
    i: usize,
    kingdom: &Kingdom,
    capital: &Settlement,
    keeper: &Person,
    founder: &str,
    next: Option<(&Kingdom, &Settlement, &Person)>,
    herald_site: Option<&str>,
) -> (String, String, String) {
    let _ = keeper;
    let welcome = if i == 0 {
        "You have it. Gods, you actually have it. Feel how cold it is? It's been cold for a thousand years.".to_string()
    } else {
        format!("So that's the Shard of {}. I'd imagined it bigger. Terrible things usually are, in the imagining.", kingdom.name)
    };
    let fragment = match i % 5 {
        0 => format!(
            "I've been reading while you were gone. The founders didn't trust one another; they hated each other nearly as much as they hated him. They swore never to let the shards come together again, so that no one could ever remake the crown. That's why every kingdom kept its own, and why every keeper will make you earn it."
        ),
        1 => format!(
            "A scholar came to {} last spring, asking about the founders' vaults. Grey robes, a soft voice, an accent from {}. I sent them away. I've wondered since whether I should have had them followed.",
            capital.name, c.lore.herald_from
        ),
        2 => format!(
            "The old texts say the crown can be unmade only where it was made: on the throne in {}. Every shard must be carried there, before its master, and broken on the throne. Nowhere else will do. It's madness, of course. It's also the only way.",
            c.lore.citadel
        ),
        3 => format!(
            "{} isn't dead, not truly. He sleeps while the crown is broken, thin as smoke under his throne. But every shard brought back into the world loosens that sleep a little. You may start to dream of him. If you do, don't answer.",
            c.lore.emperor
        ),
        _ => format!(
            "Our founder, {founder}, didn't come home whole. The chronicles say they carried the shard a full year before hiding it, and it whispered to them every night. Don't listen to it. Whatever it promises."
        ),
    };
    let onward = match next {
        Some((nk, ncap, np)) => {
            let dir = crate::rpg::npc::dialogue::compass(capital.center, ncap.center);
            let far = crate::rpg::npc::dialogue::about(dist(capital.center, ncap.center));
            let then = format!(
                "The next shard is {}'s. Go to {}, {dir} of here, about {far} blocks, and find {}, the {}. Show them the shards you carry. It may open the door.",
                nk.name, ncap.name, np.name, np.role
            );
            match herald_site {
                Some(site) => format!(
                    "One more thing. Riders saw a figure in grey robes at {site}, watching the roads, and the dead follow wherever it walks. That's the Herald, I'd stake my life on it. Go there first, while the trail is warm.\n\n{then}"
                ),
                None => then,
            }
        }
        None => format!(
            "That's the last of them. Take them home to {}, to the loremaster who sent you. It's time someone decided what to do with {} shards of a dead god's crown.",
            c.home_capital,
            n_word(c)
        ),
    };
    let reply = match (next, herald_site) {
        (_, Some(_)) => "I'll hunt the Herald.".to_string(),
        (Some((_, ncap, _)), None) => format!("On to {}.", ncap.name),
        (None, None) => format!("Home to {}.", c.home_capital),
    };
    (format!("The Shard of {}", kingdom.name), format!("{welcome}\n\n{fragment}\n\n{onward}"), reply)
}

pub fn ambush(c: &Ctx, place: &str, name: &str, next_capital: &str, next_kingdom: &str) -> (Vec<String>, String, Vec<String>) {
    let _ = c;
    let begin = vec![format!(
        "On the road to {next_capital} a merchant stops you, white-faced: grey shapes have been seen at {place}, watching the road into {next_kingdom}. Waiting for someone."
    )];
    let brief = format!("The Herald's hunters lie in wait at {place}, on the road to {next_capital}. Deal with them.");
    let end = vec![format!("{name} falls, and the ambush with it. On the body, a scrap of grey cloth, embroidered with a broken crown."), format!("The road to {next_capital} is open.")];
    (begin, brief, end)
}

pub fn herald_first(c: &Ctx, place: &str, next_capital: Option<&str>) -> (String, String, Vec<String>) {
    let brief = format!("A figure in grey has been seen at {place}. Find the Herald.");
    let taunt = "A figure in grey robes turns to face you, and the air goes cold. \"The little thief,\" says the Herald softly. \"He told me you would come.\"".to_string();
    let mut end = vec![
        "The Herald staggers, then laughs: a dry, tired sound.".into(),
        format!("\"Keep running your errands, thief. Every shard you carry brings him closer to waking. {} remembers you already.\"", c.lore.emperor),
        "In a whirl of ash the Herald is gone. Where they stood lies a scorched letter. Most of it has burned, but not the signature:".into(),
        format!("{}, Loremaster of {}.", c.lore.herald, c.lore.herald_from),
    ];
    if let Some(n) = next_capital {
        end.push(format!("The road to {n} still waits."));
    }
    (brief, taunt, end)
}

// ---- the end ----

pub fn all_shards(c: &Ctx, lm: &Person, dir: &str, far: &str, is_citadel: bool) -> (String, String, String, String) {
    let n = n_word(c);
    let place = if is_citadel { format!("{}. It stands {dir} of {}, about {far} blocks, out in the wilds where no road goes. You'll know it by the pale fire on its spire.", c.lore.citadel, c.home_capital) } else { format!("{}, {dir} of {}, about {far} blocks.", c.lore.citadel, c.home_capital) };
    let speech = format!(
        "All {n} of them. Put them down here, on the table. Look how they lean towards each other, like iron filings to a lodestone. They want to be whole.\n\n\
         I found the last piece of the puzzle while you were gone. The crown can only be unmade on the throne where it was made, in the presence of its master. Which means you must carry every shard to {emperor}, wake him, and break them on his throne before his eyes.\n\n\
         And the Herald will be waiting. {herald} of {from}, a loremaster like me. I knew them, once. They were kind. Whatever is left of them now, don't hesitate.\n\n\
         The way is to {place}\n\n\
         I wish I could send an army with you. I can only send my hope. Go.",
        emperor = c.lore.emperor,
        herald = c.lore.herald,
        from = c.lore.herald_from,
    );
    let _ = lm;
    (
        "The Gathered Shards".into(),
        format!("Bring every shard home to {} in {}.", lm.name, c.home_capital),
        speech,
        "I'll end this.".into(),
    )
}

pub fn the_waste(c: &Ctx, dir: &str, is_citadel: bool) -> (Vec<String>, Vec<String>) {
    let begin = vec![format!("The shards grow colder with every step {dir}. Ahead, the land turns grey.")];
    let end = if is_citadel {
        vec![
            "The grass gives way to ash, and black towers rise out of it.".into(),
            format!("On the highest spire burns a pale flame that gives no warmth. {}.", capitalise(&c.lore.citadel)),
            "The shards in your pack are burning cold now. Something inside the walls knows you're here.".into(),
        ]
    } else {
        vec![format!("This is the place: {}. The shards in your pack are burning cold. Something below knows you're here.", c.lore.citadel)]
    };
    (begin, end)
}

pub fn gatewarden(c: &Ctx, name: &str) -> (String, String, Vec<String>) {
    let brief = format!("Force the gate of {}.", c.lore.citadel);
    let taunt = format!("Bones grind against stone. Something huge unfolds itself in the gateway, a sword of black iron in its fist: {name}!");
    let end = vec![format!("{name} topples like a falling tower, and the gate stands open."), "Inside, the courtyard is silent, and grey with a thousand years of ash.".into()];
    (brief, taunt, end)
}

pub fn herald_last(c: &Ctx) -> (String, String, Vec<String>) {
    let brief = format!("The Herald waits in the courtyard. End {}'s servant.", c.lore.emperor);
    let taunt = format!(
        "The Herald stands before the keep's great door, hood thrown back at last. \"I'm sorry,\" says {}. \"I truly am. But he promised me the end of dying, and I am so very tired of watching people die.\"",
        c.lore.herald
    );
    let end = vec![
        format!("{} sinks to the ash, and for a moment looks only tired, and very old.", c.lore.herald),
        "\"He lies,\" they whisper. \"He always lied. Break it. Please.\"".into(),
        "Behind you the keep's great doors grind open on their own. Something inside is waiting.".into(),
    ];
    (brief, taunt, end)
}

pub fn king(c: &Ctx) -> (String, String, Vec<String>) {
    let n = n_word(c);
    let brief = format!("Enter the throne hall. Break the {n} shards on the throne before {}.", c.lore.emperor);
    let taunt = format!(
        "The shards tear themselves from your pack and spin up into the dark above the throne. There they fit together, piece by piece, into a crown, and a crowned figure rises to meet it, thin as smoke and then not: {}, the Hollow King. \"At last,\" he says. \"Kneel.\"",
        c.lore.emperor
    );
    let end = vec![
        format!("{} falls to his knees before his own throne, and the crown tumbles from his head.", c.lore.emperor),
        format!("You bring it down on the throne's arm with everything you have left. It breaks, and breaks, and breaks again, into {n} pieces, then a hundred, then dust."),
        "The pale fire on the spire gutters out. The Hollow King looks up at you, and for one moment he is only an old man, frightened of the dark. Then he is gone.".into(),
        "Outside, for the first time in a thousand years, the ash stops falling.".into(),
    ];
    (brief, taunt, end)
}

pub fn epilogue(c: &Ctx, lm: &Person) -> (String, String, String, String) {
    let speech = format!(
        "We saw it from the walls. The whole sky over the wilds lit up white, and then the ash stopped. Just... stopped. The children are out in the streets catching the last of it like snow.\n\n\
         I'll write it all down, you know. Every word. A thousand years from now someone will read about the traveller from {starter} who carried {n} shards across the realm and broke the Hollow Crown. They'll think it's a children's story.\n\n\
         Let them. That's what peace is for.\n\n\
         Every kingdom owes you a debt, and I've made sure they know it. Whatever you do next, Crownbreaker, there will always be a fire and a chair for you in {capital}.",
        starter = c.starter,
        n = n_word(c),
        capital = c.home_capital,
    );
    (
        "The Ash Settles".into(),
        format!("Return to {} in {}.", lm.name, c.home_capital),
        speech,
        "Thank you, friend.".into(),
    )
}

fn capitalise(s: &str) -> String {
    let mut ch = s.chars();
    ch.next().map(|f| f.to_uppercase().collect::<String>() + ch.as_str()).unwrap_or_default()
}
