//! How a resident looks: sex, height, skin tone, face, hair and beard, a hat, an outfit that
//! says what they do, and something they carry. The client draws residents from a [`Look`]
//! with a handful of grey textures, tinted per resident, so every NPC looks different without
//! a texture each.
use super::{Npc, Profession, Sex};
use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};
use crate::rpg::util::hash::combine;
use crate::rpg::util::rng::Rng;

/// Skin tones, light to dark (RGB tints for a near-white texture).
pub const SKIN_TONES: [u32; 6] = [0xF5D6BE, 0xE8B894, 0xD49A6A, 0xB07850, 0x8A5A3A, 0x5E3C26];
pub const HAIR_COLORS: [u32; 7] = [0x2A1E16, 0x4A3020, 0x7A5030, 0xB08040, 0xD8B868, 0x8C2E1A, 0xB8B8B8];
/// How many faces and hair styles there are.
pub const FACES: u8 = 8;
pub const HAIRS: u8 = 8;

/// Hair styles, as numbered in [`Look::hair`].
pub mod hair {
    pub const SHORT: u8 = 0;
    pub const LONG: u8 = 1;
    pub const BALDING: u8 = 2;
    pub const HOOD: u8 = 3;
    pub const PONYTAIL: u8 = 4;
    pub const BUN: u8 = 5;
    pub const BRAIDS: u8 = 6;
    pub const BALD: u8 = 7;
}

/// Beards, as numbered in [`Look::beard`].
pub mod beard {
    pub const NONE: u8 = 0;
    pub const FULL: u8 = 1;
    pub const MOUSTACHE: u8 = 2;
    pub const GOATEE: u8 = 3;
}

/// Outfit textures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outfit {
    Tunic,
    Apron,
    Robe,
    Armor,
    /// A long dress to the ankles.
    Dress,
    /// A fine doublet with gold trim.
    Doublet,
}

impl Outfit {
    pub const ALL: [Outfit; 6] = [Outfit::Tunic, Outfit::Apron, Outfit::Robe, Outfit::Armor, Outfit::Dress, Outfit::Doublet];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hat {
    None,
    /// A farmer's wide straw hat.
    Straw,
    /// A plain cloth cap.
    Cap,
    /// A bard's cap with a feather.
    Feathered,
    /// A lord's gold circlet.
    Circlet,
    /// A headscarf.
    Kerchief,
    /// A scholar's square cap.
    Mortar,
}

impl Hat {
    pub const ALL: [Hat; 7] = [Hat::None, Hat::Straw, Hat::Cap, Hat::Feathered, Hat::Circlet, Hat::Kerchief, Hat::Mortar];
}

/// Something worn or carried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    None,
    /// A pack on the back (merchants and pilgrims on the road).
    Pack,
    /// A lute slung on the back.
    Lute,
    /// A sword at the hip.
    Sword,
    /// A book under the arm.
    Book,
    /// A hammer at the belt.
    Hammer,
}

impl Extra {
    pub const ALL: [Extra; 6] = [Extra::None, Extra::Pack, Extra::Lute, Extra::Sword, Extra::Book, Extra::Hammer];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub skin: u32,
    pub face: u8,
    pub hair: u8,
    pub hair_color: u32,
    pub outfit: Outfit,
    /// The outfit's main colour (RGB).
    pub cloth: u32,
    pub female: bool,
    /// Height in hundredths of a grown man's (children are about 60).
    pub height: u8,
    pub beard: u8,
    pub hat: Hat,
    /// Trousers (or skirt) colour.
    pub legs: u32,
    pub extra: Extra,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            skin: SKIN_TONES[1],
            face: 0,
            hair: 0,
            hair_color: HAIR_COLORS[1],
            outfit: Outfit::Tunic,
            cloth: 0x7A6A50,
            female: false,
            height: 100,
            beard: beard::NONE,
            hat: Hat::None,
            legs: 0x4A3C2C,
            extra: Extra::None,
        }
    }
}

impl Look {
    pub fn face_texture(&self) -> String {
        format!("rpg:entity/npc_face_{}", self.face % FACES)
    }

    pub fn is_child(&self) -> bool {
        self.height < 80
    }
}

fn pick<T: Copy>(rng: &mut Rng, options: &[T]) -> T {
    *rng.pick(options).expect("options")
}

/// A resident's look, from who they are. Members of a household share a skin tone.
pub fn of(npc: &Npc) -> Look {
    let mut rng = Rng::new(combine(npc.seed, 0x100C));
    let mut family = Rng::new(combine(npc.id.settlement as u64, npc.id.plot as u64 ^ 0xFA111));
    let skin = SKIN_TONES[(family.below(SKIN_TONES.len() as u64) as usize + rng.below(2) as usize).min(SKIN_TONES.len() - 1)];
    let female = npc.sex == Sex::Female;
    let child = npc.profession == Profession::Child;
    let elder = !child && rng.chance(0.15);
    let hair_color = if elder { HAIR_COLORS[6] } else { pick(&mut rng, &HAIR_COLORS[..6]) };
    let (mut outfit, cloth) = match npc.profession {
        Profession::Farmer => (Outfit::Tunic, pick(&mut rng, &[0x7A8A3A, 0x8A6A3A, 0x6A7A5A, 0xA08A5A])),
        Profession::Blacksmith => (Outfit::Apron, pick(&mut rng, &[0x4A3A2A, 0x3A3A3A, 0x5A4030])),
        Profession::Innkeeper => (Outfit::Apron, pick(&mut rng, &[0xE8E0D0, 0xC8B890, 0x9A3A2A])),
        Profession::Priest => (Outfit::Robe, pick(&mut rng, &[0xF0ECE0, 0xE8D8A0])),
        Profession::Merchant => (if rng.chance(0.5) { Outfit::Doublet } else { Outfit::Robe }, pick(&mut rng, &[0x6A3A8A, 0x2A5A8A, 0x8A2A3A])),
        Profession::Stallkeeper => (Outfit::Tunic, pick(&mut rng, &[0xC87A2A, 0x3A8A6A, 0xB0A030])),
        Profession::Guard => (Outfit::Armor, pick(&mut rng, &[0xC0C4CC, 0xA8ACB4])),
        Profession::Scholar => (Outfit::Robe, pick(&mut rng, &[0x2A3A6A, 0x3A2A5A, 0x2A4A4A])),
        Profession::Lord => (Outfit::Doublet, pick(&mut rng, &[0x9A1A2A, 0x5A1A6A, 0x1A2A6A])),
        Profession::Bard => (Outfit::Doublet, pick(&mut rng, &[0xC83A3A, 0x3A9A4A, 0xE0A020, 0x3A6AC8, 0xA03AA0])),
        Profession::Child => (Outfit::Tunic, pick(&mut rng, &[0xC85A3A, 0x3A7AC8, 0x5AA040, 0xD8B040, 0x9A5AC0, 0xE08AA0])),
        Profession::Townsfolk => (Outfit::Tunic, pick(&mut rng, &[0x8A5A3A, 0x3A5A8A, 0x6A8A4A, 0x9A7A5A, 0x7A3A3A, 0x5A5A6A, 0xA08060])),
        Profession::Stablemaster => (Outfit::Apron, pick(&mut rng, &[0x6A4A2A, 0x5A3A1A, 0x7A5A3A])),
    };
    // Women of the town and village often wear dresses.
    if female && matches!(npc.profession, Profession::Townsfolk | Profession::Farmer | Profession::Stallkeeper | Profession::Child) && rng.chance(0.6) {
        outfit = Outfit::Dress;
    }
    let hair = if npc.profession == Profession::Priest && rng.chance(0.4) {
        hair::HOOD
    } else if female {
        pick(&mut rng, &[hair::LONG, hair::LONG, hair::PONYTAIL, hair::BUN, hair::BRAIDS, hair::SHORT])
    } else if elder {
        pick(&mut rng, &[hair::BALDING, hair::BALDING, hair::BALD, hair::SHORT])
    } else {
        pick(&mut rng, &[hair::SHORT, hair::SHORT, hair::LONG, hair::PONYTAIL, hair::HOOD, hair::BALD, hair::BALDING])
    };
    let face = if female {
        pick(&mut rng, &[1, 3, 4, 5, 6])
    } else if elder {
        pick(&mut rng, &[7, 7, 0, 3])
    } else {
        pick(&mut rng, &[0, 1, 2, 3, 6])
    };
    let beard = if female || child || rng.chance(0.45) {
        beard::NONE
    } else {
        pick(&mut rng, &[beard::FULL, beard::FULL, beard::MOUSTACHE, beard::GOATEE])
    };
    let hat = match npc.profession {
        Profession::Farmer if rng.chance(0.6) => Hat::Straw,
        Profession::Bard => Hat::Feathered,
        Profession::Lord => Hat::Circlet,
        Profession::Scholar if rng.chance(0.5) => Hat::Mortar,
        Profession::Merchant if rng.chance(0.4) => Hat::Cap,
        Profession::Stablemaster => Hat::Straw,
        Profession::Townsfolk | Profession::Stallkeeper if female && rng.chance(0.35) => Hat::Kerchief,
        Profession::Townsfolk | Profession::Stallkeeper if rng.chance(0.25) => Hat::Cap,
        _ => Hat::None,
    };
    // A hood and a hat don't sit together.
    let hat = if hair == hair::HOOD { Hat::None } else { hat };
    let height = if child {
        56 + rng.below(9) as u8
    } else if female {
        90 + rng.below(10) as u8
    } else {
        94 + rng.below(12) as u8
    };
    let legs = pick(&mut rng, &[0x4A3C2C, 0x3A3A44, 0x5A4A36, 0x2E3A2E, 0x6A5A48]);
    let extra = match npc.profession {
        Profession::Bard => Extra::Lute,
        Profession::Guard => Extra::Sword,
        Profession::Scholar => Extra::Book,
        Profession::Blacksmith => Extra::Hammer,
        Profession::Merchant | Profession::Priest if npc.id.is_traveller() => Extra::Pack,
        _ => Extra::None,
    };
    Look { skin, face, hair, hair_color, outfit, cloth, female, height, beard, hat, legs, extra }
}

fn index_of<T: PartialEq>(all: &[T], v: &T) -> u8 {
    all.iter().position(|o| o == v).unwrap_or(0) as u8
}

impl Codec for Look {
    fn encode(&self, w: &mut Writer) {
        w.varint(self.skin as u64);
        w.u8(self.face);
        w.u8(self.hair);
        w.varint(self.hair_color as u64);
        w.u8(index_of(&Outfit::ALL, &self.outfit));
        w.varint(self.cloth as u64);
        // Added later: looks saved before end here.
        w.bool(self.female);
        w.u8(self.height);
        w.u8(self.beard);
        w.u8(index_of(&Hat::ALL, &self.hat));
        w.varint(self.legs as u64);
        w.u8(index_of(&Extra::ALL, &self.extra));
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let mut l = Look {
            skin: r.varint()? as u32,
            face: r.u8()?,
            hair: r.u8()?,
            hair_color: r.varint()? as u32,
            outfit: Outfit::ALL[(r.u8()? as usize).min(Outfit::ALL.len() - 1)],
            cloth: r.varint()? as u32,
            ..Look::default()
        };
        if !r.is_empty() {
            l.female = r.bool()?;
            l.height = r.u8()?;
            l.beard = r.u8()?;
            l.hat = Hat::ALL[(r.u8()? as usize).min(Hat::ALL.len() - 1)];
            l.legs = r.varint()? as u32;
            l.extra = Extra::ALL[(r.u8()? as usize).min(Extra::ALL.len() - 1)];
        }
        Ok(l)
    }
}

/// The walk cycle: a limb's swing in degrees, as vanilla's humanoid model swings them.
pub fn limb_swing(walk_pos: f32, walk_speed: f32, opposite: bool) -> f32 {
    let phase = if opposite { std::f32::consts::PI } else { 0.0 };
    ((walk_pos * 0.6662 + phase).cos() * 1.4 * walk_speed * 0.5).to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::npc::{npc, residents};
    use crate::rpg::world::index::PlanIndex;
    use crate::rpg::world::planner::{PlanConfig, plan};
    use crate::rpg::world::terrain::FakeTerrain;
    use std::collections::HashSet;

    #[test]
    fn residents_look_varied_and_fit_their_work() {
        let plan = plan(5, &mut FakeTerrain { seed: 5 }, &PlanConfig::default());
        let index = PlanIndex::build(&plan);
        let mut looks = HashSet::new();
        let (mut children, mut bards, mut women) = (0, 0, 0);
        for s in plan.settlements.iter().take(4) {
            let layout = index.layout(s.id).unwrap();
            for id in residents(&plan, layout) {
                let n = npc(&plan, layout, id).unwrap();
                let l = of(&n);
                assert_eq!(l, of(&n));
                assert_eq!(Look::from_bytes(&l.to_bytes()).unwrap(), l);
                match n.profession {
                    Profession::Guard => assert_eq!(l.outfit, Outfit::Armor),
                    Profession::Child => {
                        children += 1;
                        assert!(l.is_child() && l.beard == beard::NONE);
                    }
                    Profession::Bard => {
                        bards += 1;
                        assert_eq!(l.extra, Extra::Lute);
                    }
                    _ => assert!(!l.is_child()),
                }
                if l.female {
                    women += 1;
                    assert_eq!(l.beard, beard::NONE);
                }
                looks.insert((l.skin, l.face, l.hair, l.hair_color, l.cloth, l.hat as u8, l.beard));
            }
        }
        assert!(looks.len() > 40, "{} distinct looks", looks.len());
        assert!(children > 2 && bards > 0 && women > 10, "{children} children, {bards} bards, {women} women");
        assert!(limb_swing(0.0, 1.0, false) > 0.0 && limb_swing(0.0, 1.0, true) < 0.0);
        // Looks saved before the newer fields still load.
        let old = Look::default();
        let mut w = Writer::new();
        w.varint(old.skin as u64);
        w.u8(old.face);
        w.u8(old.hair);
        w.varint(old.hair_color as u64);
        w.u8(0);
        w.varint(old.cloth as u64);
        assert_eq!(Look::from_bytes(w.as_bytes()).unwrap(), old);
    }
}
