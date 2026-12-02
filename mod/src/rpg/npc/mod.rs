//! NPCs: who lives where, and who they are. Everything about a resident regenerates from the
//! plan and their [`NpcId`] (settlement, plot, slot), so an NPC entity saves only its id.
pub mod dialogue;
pub mod look;
pub mod music;
pub mod names;
pub mod schedule;
pub mod travel;

use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};
use crate::rpg::util::hash::{combine, hash_str};
use crate::rpg::util::rng::Rng;
use crate::rpg::world::WorldPlan;
use crate::rpg::world::build::buildings::Function;
use crate::rpg::world::settlement::{Layout, Plot};
use crate::rpg::world::{SettlementKind, plan::dist};
pub use names::Sex;

/// A resident's identity: the plot they live on and which of its residents they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NpcId {
    pub settlement: u16,
    pub plot: u16,
    pub slot: u8,
}

/// The `settlement` of a traveller's id: they belong to a road (`plot` is the road).
pub const TRAVELLER: u16 = u16::MAX;

/// Plot ids from here on are a settlement's gates (gate `plot - GATE_PLOT`); their residents
/// are the guards posted there.
pub const GATE_PLOT: u16 = 60_000;

impl NpcId {
    pub const fn is_traveller(&self) -> bool {
        self.settlement == TRAVELLER
    }

    /// A guard posted at a gate (slot 0 or 1: which side).
    pub const fn is_gate_guard(&self) -> bool {
        !self.is_traveller() && self.plot >= GATE_PLOT
    }
}

/// Where a resident lives or stands: their home's front step, or a gate guard's post.
pub fn post(layout: &Layout, id: NpcId) -> Option<[i32; 2]> {
    if id.is_gate_guard() {
        let gate = layout.walls.as_ref()?.gates.get((id.plot - GATE_PLOT) as usize)?;
        return gate.posts.get(id.slot as usize).copied();
    }
    layout.plots.get(id.plot as usize).map(Plot::front)
}

impl Codec for NpcId {
    fn encode(&self, w: &mut Writer) {
        w.varint(self.settlement as u64);
        w.varint(self.plot as u64);
        w.u8(self.slot);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(NpcId { settlement: r.varint()? as u16, plot: r.varint()? as u16, slot: r.u8()? })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Profession {
    /// Lives in the town; wanders the streets and plaza by day.
    Townsfolk,
    Farmer,
    Blacksmith,
    Innkeeper,
    Priest,
    Merchant,
    Stallkeeper,
    Guard,
    Scholar,
    Lord,
    /// A household's youngest: plays in the plaza by day.
    Child,
    /// Plays in the tavern of an evening and busks in the plaza by day.
    Bard,
    /// Keeps the town's stables (a storehouse): sells and trains mounts.
    Stablemaster,
}

impl Profession {
    pub const ALL: [Profession; 13] = [
        Profession::Townsfolk,
        Profession::Farmer,
        Profession::Blacksmith,
        Profession::Innkeeper,
        Profession::Priest,
        Profession::Merchant,
        Profession::Stallkeeper,
        Profession::Guard,
        Profession::Scholar,
        Profession::Lord,
        Profession::Child,
        Profession::Bard,
        Profession::Stablemaster,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Profession::Townsfolk => "townsfolk",
            Profession::Farmer => "farmer",
            Profession::Blacksmith => "blacksmith",
            Profession::Innkeeper => "innkeeper",
            Profession::Priest => "priest",
            Profession::Merchant => "merchant",
            Profession::Stallkeeper => "stallkeeper",
            Profession::Guard => "guard",
            Profession::Scholar => "scholar",
            Profession::Lord => "lord",
            Profession::Child => "child",
            Profession::Bard => "bard",
            Profession::Stablemaster => "stablemaster",
        }
    }

    /// The title shown under a name.
    pub fn title(self, settlement: &str) -> String {
        match self {
            Profession::Townsfolk => format!("of {settlement}"),
            Profession::Lord => format!("Steward of {settlement}"),
            Profession::Innkeeper => "Innkeeper".into(),
            Profession::Child => format!("a child of {settlement}"),
            p => {
                let n = p.name();
                let mut c = n.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            }
        }
    }

    /// Sells and trains mounts.
    pub const fn keeps_stables(self) -> bool {
        matches!(self, Profession::Stablemaster | Profession::Innkeeper)
    }

    /// Sells things (later: a shop screen).
    pub const fn trades(self) -> bool {
        matches!(self, Profession::Blacksmith | Profession::Innkeeper | Profession::Merchant | Profession::Stallkeeper)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trait {
    Cheerful,
    Gruff,
    Greedy,
    Pious,
    Nervous,
    Boastful,
    Kind,
    Curious,
}

impl Trait {
    pub const ALL: [Trait; 8] =
        [Trait::Cheerful, Trait::Gruff, Trait::Greedy, Trait::Pious, Trait::Nervous, Trait::Boastful, Trait::Kind, Trait::Curious];

    pub const fn name(self) -> &'static str {
        match self {
            Trait::Cheerful => "cheerful",
            Trait::Gruff => "gruff",
            Trait::Greedy => "greedy",
            Trait::Pious => "pious",
            Trait::Nervous => "nervous",
            Trait::Boastful => "boastful",
            Trait::Kind => "kind",
            Trait::Curious => "curious",
        }
    }
}

/// Everything about a resident, derived from the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Npc {
    pub id: NpcId,
    pub name: String,
    pub family: String,
    pub sex: Sex,
    pub profession: Profession,
    /// What townsfolk do for a living ("Weaver"), shown under their name.
    pub occupation: Option<&'static str>,
    pub traits: [Trait; 2],
    /// The plot they sleep in.
    pub home: u16,
    /// The plot they work at, if any (farmers work a farm; workers work where they live).
    pub work: Option<u16>,
    pub seed: u64,
    /// Tags for quests, dialogue and shops: `profession:*`, `place:*`, `kingdom:*`, `trait:*`.
    pub tags: Vec<String>,
}

impl Npc {
    pub fn full_name(&self) -> String {
        match (self.profession, self.sex) {
            (Profession::Lord, Sex::Male) => format!("Lord {} {}", self.name, self.family),
            (Profession::Lord, Sex::Female) => format!("Lady {} {}", self.name, self.family),
            _ => format!("{} {}", self.name, self.family),
        }
    }

    /// The line under their name: what they do, and where.
    pub fn title(&self, settlement: &str) -> String {
        match (self.profession, self.occupation) {
            (Profession::Townsfolk, Some(o)) => format!("{o} of {settlement}"),
            (p, _) => p.title(settlement),
        }
    }

    pub fn has(&self, t: Trait) -> bool {
        self.traits.contains(&t)
    }
}

/// The residents a plot houses: their professions, in slot order.
pub fn residents_of(plot: &Plot, kind: SettlementKind) -> Vec<Profession> {
    let r = Rng::new(combine(plot.id as u64, plot.center[0] as u64 ^ ((plot.center[1] as u64) << 20)));
    let mut rng = r;
    match plot.spec.function {
        Function::House => {
            let n = rng.range_usize(1, 3);
            let first = if matches!(kind, SettlementKind::Village | SettlementKind::Hamlet) { Profession::Farmer } else { Profession::Townsfolk };
            let mut out: Vec<Profession> = (0..n).map(|i| if i == 0 { first } else { Profession::Townsfolk }).collect();
            // Families with two grown-ups often have a child.
            if n >= 2 && rng.chance(0.55) {
                out.push(Profession::Child);
            }
            out
        }
        Function::Tavern => vec![Profession::Innkeeper, if rng.chance(0.65) { Profession::Bard } else { Profession::Townsfolk }],
        Function::Smithy => vec![Profession::Blacksmith],
        Function::Temple => vec![Profession::Priest],
        Function::Shop => vec![Profession::Merchant],
        Function::Stall => vec![Profession::Stallkeeper],
        Function::Barracks => vec![Profession::Guard, Profession::Guard],
        Function::Library => vec![Profession::Scholar],
        Function::Keep => vec![Profession::Lord, Profession::Guard],
        // Towns keep stables in some of their storehouses.
        Function::Storehouse if matches!(kind, SettlementKind::Town | SettlementKind::Capital) && rng.chance(0.5) => vec![Profession::Stablemaster],
        Function::Farm | Function::Storehouse => Vec::new(),
    }
}

/// Every resident of a settlement, gate guards included.
pub fn residents(plan: &WorldPlan, layout: &Layout) -> Vec<NpcId> {
    let Some(s) = plan.settlement(layout.settlement) else { return Vec::new() };
    let mut out: Vec<NpcId> = layout
        .plots
        .iter()
        .flat_map(|p| {
            (0..residents_of(p, s.kind).len()).map(move |slot| NpcId { settlement: layout.settlement, plot: p.id, slot: slot as u8 })
        })
        .collect();
    if let Some(w) = &layout.walls {
        let per_gate = if s.kind == SettlementKind::Capital { 2 } else { 1 };
        for i in 0..w.gates.len() {
            for slot in 0..per_gate {
                out.push(NpcId { settlement: layout.settlement, plot: GATE_PLOT + i as u16, slot });
            }
        }
    }
    out
}

/// What travellers on a road are: merchants, patrols and pilgrims.
pub fn traveller_profession(slot: u8) -> Profession {
    match slot % 4 {
        0 | 3 => Profession::Merchant,
        1 => Profession::Guard,
        _ => Profession::Priest,
    }
}

/// A traveller on road `id.plot` (`id.slot` tells them apart), named in the language of the
/// kingdom the road starts in.
pub fn traveller(plan: &WorldPlan, id: NpcId) -> Option<Npc> {
    if !id.is_traveller() {
        return None;
    }
    let road = plan.roads.get(id.plot as usize)?;
    let from = plan.settlement(road.ends[0])?;
    let k = plan.kingdom(from.kingdom)?;
    let seed = combine(plan.seed, hash_str(&format!("traveller/{}/{}", id.plot, id.slot)));
    let mut rng = Rng::new(seed);
    let profession = traveller_profession(id.slot);
    let sex = Sex::roll(&mut rng);
    let trade = match profession {
        Profession::Merchant => Function::Shop,
        Profession::Guard => Function::Barracks,
        _ => Function::Temple,
    };
    let family = names::family(trade, &mut rng);
    let name = names::given(sex, &mut rng);
    let first = *rng.pick(&Trait::ALL).unwrap_or(&Trait::Kind);
    let mut second = *rng.pick(&Trait::ALL).unwrap_or(&Trait::Curious);
    if second == first {
        second = Trait::ALL[(Trait::ALL.iter().position(|t| *t == first).unwrap_or(0) + 3) % Trait::ALL.len()];
    }
    let tags = vec![
        format!("profession:{}", profession.name()),
        "place:road".to_string(),
        format!("kingdom:{}", k.id),
        format!("trait:{}", first.name()),
        format!("trait:{}", second.name()),
    ];
    Some(Npc { id, name, family, sex, profession, occupation: None, traits: [first, second], home: 0, work: None, seed, tags })
}

/// A resident, in full.
pub fn npc(plan: &WorldPlan, layout: &Layout, id: NpcId) -> Option<Npc> {
    let s = plan.settlement(id.settlement)?;
    let k = plan.kingdom(s.kingdom)?;
    if id.is_gate_guard() {
        post(layout, id)?;
    }
    let profession = if id.is_gate_guard() {
        Profession::Guard
    } else {
        *residents_of(layout.plots.get(id.plot as usize)?, s.kind).get(id.slot as usize)?
    };
    // Where they live and work (a gate guard's "plot" is their gate).
    let home_at = post(layout, id)?;
    let seed = combine(plan.seed, hash_str(&format!("npc/{}/{}/{}", id.settlement, id.plot, id.slot)));
    let mut rng = Rng::new(seed);
    // A household shares a family name: in the kingdom's tongue for the lord's, otherwise
    // plain English, often from what the household does.
    let mut family_rng = Rng::new(combine(plan.seed, hash_str(&format!("family/{}/{}", id.settlement, id.plot))));
    let building = if id.is_gate_guard() { Function::Barracks } else { layout.plots.get(id.plot as usize)?.spec.function };
    let family = match building {
        Function::Keep => k.language().family_name(&mut family_rng),
        Function::House if matches!(s.kind, SettlementKind::Village | SettlementKind::Hamlet) => names::family(Function::Farm, &mut family_rng),
        f => names::family(f, &mut family_rng),
    };
    let sex = Sex::roll(&mut rng);
    let name = if profession == Profession::Lord { k.language().person_name(&mut rng) } else { names::given(sex, &mut rng) };
    let occupation = (profession == Profession::Townsfolk).then(|| names::occupation(sex, &mut rng));
    let first = *rng.pick(&Trait::ALL).unwrap_or(&Trait::Kind);
    let mut second = *rng.pick(&Trait::ALL).unwrap_or(&Trait::Curious);
    if second == first {
        second = Trait::ALL[(Trait::ALL.iter().position(|t| *t == first).unwrap_or(0) + 3) % Trait::ALL.len()];
    }
    let work = match profession {
        Profession::Townsfolk | Profession::Child => None,
        // Farmers work the nearest farm, if the place has one.
        Profession::Farmer => layout
            .plots
            .iter()
            .filter(|p| p.spec.function == Function::Farm)
            .min_by(|a, b| dist(a.center, home_at).total_cmp(&dist(b.center, home_at)))
            .map(|p| p.id),
        _ => Some(id.plot),
    };
    let tags = vec![
        format!("profession:{}", profession.name()),
        format!("place:{}", s.kind.name()),
        format!("kingdom:{}", k.id),
        format!("trait:{}", first.name()),
        format!("trait:{}", second.name()),
    ];
    Some(Npc { id, name, family, sex, profession, occupation, traits: [first, second], home: id.plot, work, seed, tags })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::world::index::PlanIndex;
    use crate::rpg::world::planner::{PlanConfig, plan};
    use crate::rpg::world::terrain::FakeTerrain;

    #[test]
    fn settlements_have_residents_with_jobs() {
        let plan = plan(21, &mut FakeTerrain { seed: 21 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        let mut total = 0;
        for s in &plan.settlements {
            let layout = index.layout(s.id).unwrap();
            let ids = residents(&plan, layout);
            total += ids.len();
            for id in &ids {
                let n = npc(&plan, layout, *id).unwrap();
                assert_eq!(n, npc(&plan, layout, *id).unwrap(), "deterministic");
                assert!(!n.name.is_empty() && !n.family.is_empty());
                assert_ne!(n.traits[0], n.traits[1]);
                if !matches!(n.profession, Profession::Townsfolk | Profession::Farmer | Profession::Child) {
                    assert_eq!(n.work, Some(n.home));
                }
            }
            if s.kind == SettlementKind::Capital {
                let lords = ids.iter().filter(|id| npc(&plan, layout, **id).unwrap().profession == Profession::Lord).count();
                assert_eq!(lords, 1);
            }
        }
        assert!(total > 100, "{total} residents");
        // Households share a family name.
        let s = &plan.settlements[0];
        let layout = index.layout(s.id).unwrap();
        let house = layout.plots.iter().find(|p| residents_of(p, s.kind).len() >= 2).unwrap();
        let a = npc(&plan, layout, NpcId { settlement: s.id, plot: house.id, slot: 0 }).unwrap();
        let b = npc(&plan, layout, NpcId { settlement: s.id, plot: house.id, slot: 1 }).unwrap();
        assert_eq!(a.family, b.family);
        let id = NpcId { settlement: 3, plot: 40, slot: 1 };
        assert_eq!(NpcId::from_bytes(&id.to_bytes()).unwrap(), id);
    }
}
