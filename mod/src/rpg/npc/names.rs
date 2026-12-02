//! People's names. Common folk carry plain English names: a given name, and a family name that
//! often says what the household does (a smith's family are Smiths or Hammonds, an innkeeper's
//! Brewers or Tappers), or where they came from (Ashford, Underhill), or whose children they
//! were (Wilkins, Jameson). Nobles keep names in their kingdom's own tongue, so a lord still
//! sounds like the land. Places are always named in the kingdom's language.
use crate::rpg::util::rng::Rng;
use crate::rpg::world::build::buildings::Function;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sex {
    Male,
    Female,
}

impl Sex {
    pub fn roll(rng: &mut Rng) -> Sex {
        if rng.chance(0.5) { Sex::Male } else { Sex::Female }
    }
}

const MALE: &[&str] = &[
    "Aldous", "Alfred", "Ambrose", "Arthur", "Baldwin", "Bartholomew", "Benedict", "Bertram", "Cedric", "Clement", "Colin",
    "Conrad", "Cuthbert", "Denis", "Duncan", "Edgar", "Edmund", "Edric", "Edward", "Edwin", "Eldred", "Ellis", "Emery",
    "Felix", "Frederick", "Gareth", "Geoffrey", "Gilbert", "Godfrey", "Godwin", "Gregory", "Hal", "Harold", "Henry",
    "Herbert", "Hob", "Hugh", "Humphrey", "Ivo", "Jack", "James", "Jasper", "John", "Lambert", "Lawrence", "Leofric",
    "Martin", "Matthew", "Miles", "Nicholas", "Ned", "Norman", "Odo", "Osbert", "Osric", "Oswald", "Percival", "Peter",
    "Piers", "Ralph", "Randall", "Reynold", "Richard", "Robert", "Roger", "Rowan", "Simon", "Stephen", "Thomas", "Tobias",
    "Wat", "Walter", "Warin", "William", "Wilfred", "Wulfric",
];

const FEMALE: &[&str] = &[
    "Ada", "Adela", "Agnes", "Alice", "Alys", "Amice", "Anne", "Avice", "Beatrice", "Bess", "Bridget", "Cecily", "Clemence",
    "Constance", "Edith", "Eleanor", "Elfrida", "Ella", "Emma", "Elsie", "Emmeline", "Eva", "Faith", "Gwen", "Hawise",
    "Helena", "Hilda", "Ida", "Isabel", "Isolde", "Joan", "Juliana", "Katherine", "Lettice", "Lucy", "Mabel", "Margery",
    "Marian", "Matilda", "Maud", "Mildred", "Muriel", "Nell", "Petronel", "Philippa", "Rosamund", "Rose", "Sabine",
    "Sarah", "Sybil", "Tamsin", "Wenna", "Willa", "Winifred",
];

/// Family names from the household's trade.
fn trade_names(f: Function) -> &'static [&'static str] {
    match f {
        Function::Smithy => &["Smith", "Hammond", "Ironside", "Forger", "Steel", "Anvill"],
        Function::Tavern => &["Brewer", "Tapper", "Barley", "Malter", "Hopkins", "Ale"],
        Function::Temple => &["Parsons", "Bishop", "Church", "Chapel", "Deacon", "Prior"],
        Function::Shop | Function::Stall => &["Chapman", "Mercer", "Marchant", "Draper", "Monger", "Spicer"],
        Function::Barracks | Function::Keep => &["Bowman", "Archer", "Sergeant", "Shields", "Spearing", "Armstrong"],
        Function::Library => &["Clark", "Scrivener", "Booker", "Inkpen", "Reader", "Writer"],
        Function::Farm => &["Farmer", "Fields", "Thresher", "Reeve", "Shepherd", "Granger"],
        Function::Storehouse => &["Stabler", "Marshall", "Horsley", "Ryder", "Coltman", "Palfrey"],
        Function::House => &["Miller", "Baker", "Cooper", "Fletcher", "Thatcher", "Weaver", "Tanner", "Carter", "Mason", "Wright", "Fisher", "Potter", "Turner", "Hunter", "Sawyer", "Dyer"],
    }
}

/// Family names from a place, a look or a forebear.
const OTHER: &[&str] = &[
    "Ashford", "Ashdown", "Blackwood", "Bramble", "Brook", "Brown", "Bywater", "Cotton", "Crane", "Dale", "Fairweather", "Fenwick",
    "Fox", "Goodman", "Green", "Greenhill", "Grey", "Hale", "Hawthorne", "Hayward", "Heath", "Hill", "Holloway", "Lane", "Little",
    "Longbottom", "Marsh", "Meadows", "Moore", "Nettles", "Oakes", "Reed", "Rivers", "Rook", "Rowe", "Stone", "Swift", "Thorne",
    "Underhill", "Underwood", "Wells", "White", "Whitlock", "Wood", "Wren", "Young",
];

/// Patronymics: a forebear's name and "-son" or "-s".
const FOREBEARS: &[&str] = &["Wilkin", "Jame", "Rob", "Hob", "Dick", "Hud", "Tom", "Jack", "Pier", "Wat", "Ste", "Har"];

pub fn given(sex: Sex, rng: &mut Rng) -> String {
    let pool = if sex == Sex::Male { MALE } else { FEMALE };
    rng.pick(pool).copied().unwrap_or("Ned").to_string()
}

/// A household's family name; `trade` is the building they live in.
pub fn family(trade: Function, rng: &mut Rng) -> String {
    let roll = rng.below(100);
    if roll < 45 {
        rng.pick(trade_names(trade)).copied().unwrap_or("Smith").to_string()
    } else if roll < 85 {
        rng.pick(OTHER).copied().unwrap_or("Wood").to_string()
    } else {
        let base = rng.pick(FOREBEARS).copied().unwrap_or("Wilkin");
        if rng.chance(0.5) { format!("{base}son") } else { format!("{base}s") }
    }
}

/// What townsfolk do for a living: shown under their name, and it colours their clothes.
pub const OCCUPATIONS: &[&str] = &[
    "Baker", "Weaver", "Cooper", "Carpenter", "Fisher", "Tanner", "Potter", "Mason", "Woodcutter", "Hunter", "Miller",
    "Seamstress", "Cobbler", "Candlemaker", "Herbalist", "Shepherd", "Miner", "Thatcher", "Washerwoman", "Rat-catcher",
];

/// A townsperson's occupation (the "-woman" and "Seamstress" ones only for women).
pub fn occupation(sex: Sex, rng: &mut Rng) -> &'static str {
    loop {
        let o = rng.pick(OCCUPATIONS).copied().unwrap_or("Baker");
        let womens = matches!(o, "Seamstress" | "Washerwoman");
        if sex == Sex::Female || !womens {
            return o;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_are_varied_and_fit() {
        let mut rng = Rng::new(9);
        let men: HashSet<String> = (0..200).map(|_| given(Sex::Male, &mut rng)).collect();
        let women: HashSet<String> = (0..200).map(|_| given(Sex::Female, &mut rng)).collect();
        assert!(men.len() > 40 && women.len() > 30);
        assert!(men.is_disjoint(&women));
        let families: HashSet<String> = (0..300).map(|_| family(Function::House, &mut rng)).collect();
        assert!(families.len() > 50, "{}", families.len());
        let smiths = (0..200).filter(|_| trade_names(Function::Smithy).contains(&family(Function::Smithy, &mut rng).as_str())).count();
        assert!(smiths > 60, "a smithy's household is often named for it ({smiths}/200)");
        for _ in 0..200 {
            assert_ne!(occupation(Sex::Male, &mut rng), "Seamstress");
        }
    }
}
