//! Weapon arts: what each of the mod's own weapon types does on a hit, beyond its damage.
//!
//! Pure rules: the game adapter measures the hit (is the bearer behind the foe, how hurt the
//! foe is, how many hits in a row) and acts on the [`ArtEffect`] that comes back.

/// A weapon type's art.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    /// Dagger: strikes from behind cut far deeper.
    Backstab,
    /// Scimitar: every third hit in a row strikes again.
    Flurry,
    /// Battleaxe: the blow carries on into foes beside the target.
    Cleave,
    /// Glaive: a long reach, and a hit hamstrings (slows) the foe.
    Hamstring,
    /// Greatsword: hits on badly hurt foes land far harder.
    Executioner,
    /// Warhammer: the ground shakes; the foe and those around it are thrown up.
    Quake,
}

impl Art {
    /// The art of a base item, if it has one.
    pub fn of(base_id: &str) -> Option<Art> {
        Some(match base_id {
            "rpg:dagger" => Art::Backstab,
            "rpg:scimitar" => Art::Flurry,
            "rpg:battleaxe" => Art::Cleave,
            "rpg:glaive" => Art::Hamstring,
            "rpg:greatsword" => Art::Executioner,
            "rpg:warhammer" => Art::Quake,
            _ => return None,
        })
    }

    pub const fn name(self) -> &'static str {
        match self {
            Art::Backstab => "Backstab",
            Art::Flurry => "Flurry",
            Art::Cleave => "Cleave",
            Art::Hamstring => "Hamstring",
            Art::Executioner => "Executioner",
            Art::Quake => "Quake",
        }
    }

    /// One tooltip line.
    pub const fn describe(self) -> &'static str {
        match self {
            Art::Backstab => "Backstab: +75% damage from behind",
            Art::Flurry => "Flurry: every third hit strikes again",
            Art::Cleave => "Cleave: 40% damage to foes beside the target",
            Art::Hamstring => "Hamstring: long reach; hits slow the foe",
            Art::Executioner => "Executioner: +60% damage to foes below 35% health",
            Art::Quake => "Quake: throws the foe up and shakes those near it",
        }
    }

    /// Extra reach (blocks) the weapon gives while held.
    pub const fn reach(self) -> f32 {
        match self {
            Art::Hamstring => 1.5,
            Art::Executioner => 0.5,
            Art::Backstab => -0.5,
            _ => 0.0,
        }
    }
}

/// What the game measured about a hit.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hit {
    /// The damage that landed.
    pub damage: f32,
    /// Whether the attacker stood behind the foe (outside its front half-circle).
    pub behind: bool,
    /// This hit's number in the attacker's run of hits (1 for the first).
    pub streak: u32,
    /// The foe's health after the hit, as a fraction of its maximum.
    pub health_frac: f32,
}

/// What the art does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArtEffect {
    /// More damage to the target, dealt at once after the hit.
    pub extra: f32,
    /// Damage to every other foe within `radius` of the target.
    pub splash: f32,
    pub radius: f64,
    /// Slowness on the target (ticks).
    pub slow_ticks: i32,
    /// Upward throw given to the target (and to splashed foes).
    pub knock_up: f64,
    /// A callout for the attacker, if the art fired visibly.
    pub callout: Option<&'static str>,
}

/// The art's effect on one hit.
pub fn on_hit(art: Art, hit: Hit) -> ArtEffect {
    let none = ArtEffect::default();
    match art {
        Art::Backstab if hit.behind => ArtEffect { extra: hit.damage * 0.75, callout: Some("Backstab!"), ..none },
        Art::Flurry if hit.streak > 0 && hit.streak % 3 == 0 => ArtEffect { extra: hit.damage * 0.5, callout: Some("Flurry!"), ..none },
        Art::Cleave => ArtEffect { splash: hit.damage * 0.4, radius: 2.5, ..none },
        Art::Hamstring => ArtEffect { slow_ticks: 40, ..none },
        // Judged on health before the hit took its share (the adapter passes health after).
        Art::Executioner if hit.health_frac > 0.0 && hit.health_frac < 0.35 => {
            ArtEffect { extra: hit.damage * 0.6, callout: Some("Execute!"), ..none }
        }
        Art::Quake => ArtEffect { splash: hit.damage * 0.3, radius: 2.5, knock_up: 0.55, ..none },
        _ => none,
    }
}

/// Whether `attacker` stands behind a foe at `foe` facing yaw `foe_yaw` (degrees, Minecraft's:
/// 0 faces +z, 90 faces -x).
pub fn is_behind(attacker: [f64; 3], foe: [f64; 3], foe_yaw: f32) -> bool {
    let yaw = (foe_yaw as f64).to_radians();
    let facing = [-yaw.sin(), yaw.cos()];
    let to = [attacker[0] - foe[0], attacker[2] - foe[2]];
    let len = (to[0] * to[0] + to[1] * to[1]).sqrt();
    if len < 1e-6 {
        return false;
    }
    (facing[0] * to[0] + facing[1] * to[1]) / len < -0.3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_art_base_is_a_weapon() {
        for b in super::super::BASES {
            if let Some(art) = Art::of(b.id) {
                assert_eq!(b.class, super::super::Class::Melee, "{}", b.id);
                assert!(!art.describe().is_empty());
            }
        }
        assert_eq!(Art::of("minecraft:iron_sword"), None);
    }

    #[test]
    fn arts_fire_when_they_should() {
        let hit = Hit { damage: 10.0, behind: false, streak: 1, health_frac: 0.8 };
        assert_eq!(on_hit(Art::Backstab, hit).extra, 0.0);
        assert_eq!(on_hit(Art::Backstab, Hit { behind: true, ..hit }).extra, 7.5);
        assert_eq!(on_hit(Art::Flurry, Hit { streak: 2, ..hit }).extra, 0.0);
        assert_eq!(on_hit(Art::Flurry, Hit { streak: 6, ..hit }).extra, 5.0);
        assert_eq!(on_hit(Art::Executioner, hit).extra, 0.0);
        assert_eq!(on_hit(Art::Executioner, Hit { health_frac: 0.2, ..hit }).extra, 6.0);
        // A dead foe (0 health) gets nothing more.
        assert_eq!(on_hit(Art::Executioner, Hit { health_frac: 0.0, ..hit }).extra, 0.0);
        let cleave = on_hit(Art::Cleave, hit);
        assert_eq!((cleave.splash, cleave.radius), (4.0, 2.5));
        assert!(on_hit(Art::Quake, hit).knock_up > 0.0);
        assert!(on_hit(Art::Hamstring, hit).slow_ticks > 0);
    }

    #[test]
    fn behind_is_the_back_half() {
        // A foe at the origin facing +z (yaw 0): +z is in front, -z behind.
        assert!(!is_behind([0.0, 0.0, 3.0], [0.0; 3], 0.0));
        assert!(is_behind([0.0, 0.0, -3.0], [0.0; 3], 0.0));
        // Facing -x (yaw 90): +x is behind.
        assert!(is_behind([3.0, 0.0, 0.0], [0.0; 3], 90.0));
        assert!(!is_behind([-3.0, 0.0, 0.0], [0.0; 3], 90.0));
        // Beside it is not behind.
        assert!(!is_behind([3.0, 0.0, 0.0], [0.0; 3], 0.0));
    }
}
