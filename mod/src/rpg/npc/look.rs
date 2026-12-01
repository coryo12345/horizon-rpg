//! How a resident looks: skin tone, face, hair, and an outfit that says what they do. The
//! client draws residents from a [`Look`] with a handful of grey textures, tinted per resident,
//! so every NPC looks different without a texture each.
use super::{Npc, Profession};
use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};
use crate::rpg::util::hash::combine;
use crate::rpg::util::rng::Rng;

/// Skin tones, light to dark (RGB tints for a near-white texture).
pub const SKIN_TONES: [u32; 6] = [0xF5D6BE, 0xE8B894, 0xD49A6A, 0xB07850, 0x8A5A3A, 0x5E3C26];
pub const HAIR_COLORS: [u32; 7] = [0x2A1E16, 0x4A3020, 0x7A5030, 0xB08040, 0xD8B868, 0x8C2E1A, 0xB8B8B8];
/// How many faces and hair styles there are.
pub const FACES: u8 = 4;
pub const HAIRS: u8 = 4;

/// Outfit textures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outfit {
    Tunic,
    Apron,
    Robe,
    Armor,
}

impl Outfit {
    pub const ALL: [Outfit; 4] = [Outfit::Tunic, Outfit::Apron, Outfit::Robe, Outfit::Armor];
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
}

impl Default for Look {
    fn default() -> Self {
        Look { skin: SKIN_TONES[1], face: 0, hair: 0, hair_color: HAIR_COLORS[1], outfit: Outfit::Tunic, cloth: 0x7A6A50 }
    }
}

impl Look {
    pub fn face_texture(&self) -> String {
        format!("rpg:entity/npc_face_{}", self.face % FACES)
    }

    pub fn hair_texture(&self) -> String {
        format!("rpg:entity/npc_hair_{}", self.hair % HAIRS)
    }
}

/// A resident's look, from who they are. Members of a household share a skin tone.
pub fn of(npc: &Npc) -> Look {
    let mut rng = Rng::new(combine(npc.seed, 0x100C));
    let mut family = Rng::new(combine(npc.id.settlement as u64, npc.id.plot as u64 ^ 0xFA111));
    let skin = SKIN_TONES[(family.below(SKIN_TONES.len() as u64) as usize + rng.below(2) as usize).min(SKIN_TONES.len() - 1)];
    let elder = rng.chance(0.15);
    let hair_color = if elder { HAIR_COLORS[6] } else { *rng.pick(&HAIR_COLORS[..6]).unwrap_or(&HAIR_COLORS[1]) };
    let pick = |rng: &mut Rng, colors: &[u32]| *rng.pick(colors).unwrap_or(&0x7A6A50);
    let (outfit, cloth) = match npc.profession {
        Profession::Farmer => (Outfit::Tunic, pick(&mut rng, &[0x7A8A3A, 0x8A6A3A, 0x6A7A5A, 0xA08A5A])),
        Profession::Blacksmith => (Outfit::Apron, pick(&mut rng, &[0x4A3A2A, 0x3A3A3A, 0x5A4030])),
        Profession::Innkeeper => (Outfit::Apron, pick(&mut rng, &[0xE8E0D0, 0xC8B890, 0x9A3A2A])),
        Profession::Priest => (Outfit::Robe, pick(&mut rng, &[0xF0ECE0, 0xE8D8A0])),
        Profession::Merchant => (Outfit::Robe, pick(&mut rng, &[0x6A3A8A, 0x2A5A8A, 0x8A2A3A])),
        Profession::Stallkeeper => (Outfit::Tunic, pick(&mut rng, &[0xC87A2A, 0x3A8A6A, 0xB0A030])),
        Profession::Guard => (Outfit::Armor, pick(&mut rng, &[0xC0C4CC, 0xA8ACB4])),
        Profession::Scholar => (Outfit::Robe, pick(&mut rng, &[0x2A3A6A, 0x3A2A5A, 0x2A4A4A])),
        Profession::Lord => (Outfit::Robe, pick(&mut rng, &[0x9A1A2A, 0x5A1A6A, 0x1A2A6A])),
        Profession::Townsfolk => (Outfit::Tunic, pick(&mut rng, &[0x8A5A3A, 0x3A5A8A, 0x6A8A4A, 0x9A7A5A, 0x7A3A3A, 0x5A5A6A, 0xA08060])),
    };
    Look {
        skin,
        face: rng.below(FACES as u64) as u8,
        hair: rng.below(HAIRS as u64) as u8,
        hair_color,
        outfit,
        cloth,
    }
}

impl Codec for Look {
    fn encode(&self, w: &mut Writer) {
        w.varint(self.skin as u64);
        w.u8(self.face);
        w.u8(self.hair);
        w.varint(self.hair_color as u64);
        w.u8(Outfit::ALL.iter().position(|o| *o == self.outfit).unwrap_or(0) as u8);
        w.varint(self.cloth as u64);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(Look {
            skin: r.varint()? as u32,
            face: r.u8()?,
            hair: r.u8()?,
            hair_color: r.varint()? as u32,
            outfit: Outfit::ALL[(r.u8()? as usize).min(3)],
            cloth: r.varint()? as u32,
        })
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
        for s in plan.settlements.iter().take(4) {
            let layout = index.layout(s.id).unwrap();
            for id in residents(&plan, layout) {
                let n = npc(&plan, layout, id).unwrap();
                let l = of(&n);
                assert_eq!(l, of(&n));
                assert_eq!(Look::from_bytes(&l.to_bytes()).unwrap(), l);
                if n.profession == Profession::Guard {
                    assert_eq!(l.outfit, Outfit::Armor);
                }
                looks.insert((l.skin, l.face, l.hair, l.hair_color, l.cloth));
            }
        }
        assert!(looks.len() > 40, "{} distinct looks", looks.len());
        assert!(limb_swing(0.0, 1.0, false) > 0.0 && limb_swing(0.0, 1.0, true) < 0.0);
    }
}
