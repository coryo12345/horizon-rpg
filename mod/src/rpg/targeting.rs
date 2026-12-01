//! Who area abilities and spells may hurt, and the shapes they cover.

/// Kinds no ability or spell should hurt: the mod's NPCs, villagers, golems that guard
/// them, and decorations that happen to be living.
const SPARED: &[&str] = &[
    "rpg:npc",
    "minecraft:villager",
    "minecraft:wandering_trader",
    "minecraft:iron_golem",
    "minecraft:snow_golem",
    "minecraft:armor_stand",
    "minecraft:allay",
];

/// Should an area effect leave this entity alone? Players are always spared (no PvP from
/// abilities), and so is anything someone has tamed.
pub fn spared(kind: &str, tamed: bool) -> bool {
    tamed || kind == "minecraft:player" || SPARED.contains(&kind)
}

/// Block offsets inside a sphere of `radius`, nearest first.
pub fn sphere(radius: f64) -> Vec<[i32; 3]> {
    let r = radius.max(0.0);
    let n = r.ceil() as i32;
    let mut out: Vec<([i32; 3], i32)> = Vec::new();
    for x in -n..=n {
        for y in -n..=n {
            for z in -n..=n {
                let d2 = x * x + y * y + z * z;
                if (d2 as f64) <= r * r {
                    out.push(([x, y, z], d2));
                }
            }
        }
    }
    out.sort_by_key(|&(_, d2)| d2);
    out.into_iter().map(|(p, _)| p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friends_are_spared() {
        assert!(spared("rpg:npc", false));
        assert!(spared("minecraft:villager", false));
        assert!(spared("minecraft:player", false));
        assert!(spared("minecraft:wolf", true));
        assert!(!spared("minecraft:wolf", false));
        assert!(!spared("minecraft:zombie", false));
    }

    #[test]
    fn sphere_shape() {
        assert_eq!(sphere(0.0), vec![[0, 0, 0]]);
        assert_eq!(sphere(1.0).len(), 7);
        let s = sphere(2.5);
        assert_eq!(s[0], [0, 0, 0]);
        assert!(s.iter().all(|[x, y, z]| ((x * x + y * y + z * z) as f64) <= 6.25));
        assert!(s.contains(&[2, 0, 0]) && !s.contains(&[2, 2, 2]));
    }
}
