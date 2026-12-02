//! The Hollow Citadel: the main story's last stronghold. A blackstone curtain wall with four
//! towers and a gatehouse around an ashen courtyard, and in the middle the keep: one great
//! throne hall under a spire crowned with soul fire, seen from far off.
//!
//! The story's last fights happen at the spots named below (offsets from the origin, standing
//! height `y = 1`).
use super::Build;
use crate::rpg::util::rng::Rng;

/// Just inside the gate, where its warden stands.
pub const GATE: [i32; 3] = [0, 1, 18];
/// The courtyard before the keep's door.
pub const COURTYARD: [i32; 3] = [0, 1, 15];
/// The throne hall's floor, in front of the dais.
pub const THRONE_HALL: [i32; 3] = [0, 1, -1];

/// The curtain wall's outer edge.
const WALL: i32 = 24;
/// The keep's outer edge.
const KEEP: i32 = 11;
const KEEP_H: i32 = 14;
const WALL_H: i32 = 10;

const BRICKS: &[&str] = &[
    "minecraft:polished_blackstone_bricks",
    "minecraft:polished_blackstone_bricks",
    "minecraft:polished_blackstone_bricks",
    "minecraft:cracked_polished_blackstone_bricks",
    "minecraft:blackstone",
];
const DARK: &[&str] = &["minecraft:deepslate_tiles", "minecraft:deepslate_bricks", "minecraft:cracked_deepslate_bricks", "minecraft:deepslate_tiles"];
const ASH: &[&str] = &["minecraft:blackstone", "minecraft:polished_blackstone", "minecraft:basalt", "minecraft:blackstone", "minecraft:soul_soil"];

fn pick(rng: &mut Rng, from: &[&'static str]) -> &'static str {
    from[rng.below(from.len() as u64) as usize]
}

pub fn build(seed: u64) -> Build {
    let mut b = Build::default();
    let mut rng = Rng::new(seed ^ 0xC17A_DE1);
    ground(&mut b, &mut rng);
    curtain(&mut b, &mut rng);
    for (sx, sz) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        tower(&mut b, &mut rng, [sx * WALL, sz * WALL], 4, 16, Some([sx, sz]));
    }
    gatehouse(&mut b, &mut rng);
    keep(&mut b, &mut rng);
    spire(&mut b, &mut rng);
    approach(&mut b, &mut rng);
    b
}

/// The foundation, a courtyard of ash and blackstone, and air cleared above it.
fn ground(b: &mut Build, rng: &mut Rng) {
    let r = WALL + 4;
    for z in -r..=r {
        for x in -r..=r {
            for y in -5..=-1 {
                b.set([x, y, z], pick(rng, DARK));
            }
            let floor = if rng.chance(0.08) { "minecraft:soul_soil" } else { pick(rng, ASH) };
            b.set([x, 0, z], floor);
        }
    }
    // Clear the courtyard (trees and hills inside the walls).
    for z in -(WALL - 3)..=(WALL - 3) {
        for x in -(WALL - 3)..=(WALL - 3) {
            for y in 1..=9 {
                b.set([x, y, z], "minecraft:air");
            }
        }
    }
    // Bones and withered things in the ash, kept off the path to the keep.
    for _ in 0..60 {
        let (x, z) = (rng.range_i32(-(WALL - 3), WALL - 3), rng.range_i32(-(WALL - 3), WALL - 3));
        if x.abs() <= KEEP + 1 && z.abs() <= KEEP + 1 || x.abs() <= 3 {
            continue;
        }
        match rng.below(5) {
            0 => {
                b.set([x, 0, z], "minecraft:soul_soil");
                b.set([x, 1, z], "minecraft:wither_rose");
            }
            1 => b.set([x, 1, z], "minecraft:bone_block"),
            2 => b.set([x, 1, z], "minecraft:cobweb"),
            3 => {
                b.set([x, 0, z], "minecraft:soul_soil");
                b.set([x, 1, z], "minecraft:soul_fire");
            }
            _ => b.set([x, 1, z], "minecraft:skeleton_skull"),
        }
    }
}

/// The curtain wall: three thick, its top broken here and there.
fn curtain(b: &mut Build, rng: &mut Rng) {
    for z in -WALL..=WALL {
        for x in -WALL..=WALL {
            let edge = x.abs().max(z.abs());
            if edge < WALL - 2 {
                continue;
            }
            // Broken in stretches of three, never below two thirds of its height.
            let stretch = ((x + 100) / 3) as u64 * 31 + ((z + 100) / 3) as u64 * 17;
            let top = if Rng::new(stretch).chance(0.25) { WALL_H - 2 - (stretch % 2) as i32 } else { WALL_H };
            for y in 1..=top {
                b.set([x, y, z], pick(rng, BRICKS));
            }
            // Crenellations on the outer face.
            if edge == WALL && top == WALL_H && (x + z).rem_euclid(2) == 0 {
                b.set([x, WALL_H + 1, z], "minecraft:polished_blackstone_brick_wall");
            }
        }
    }
    // Arrow slits.
    for i in (-WALL + 4..=WALL - 4).step_by(6) {
        for (x, z) in [(i, -WALL), (i, WALL), (-WALL, i), (WALL, i)] {
            if x.abs() <= 3 && z == WALL {
                continue;
            }
            for y in 4..=5 {
                b.set([x, y, z], "minecraft:iron_bars");
            }
        }
    }
}

/// A square tower around `c` (radius `r`), hollow, crenellated, lit with soul lanterns. A
/// corner tower (`corner` = its quadrant) gets a door from the courtyard and a chest.
fn tower(b: &mut Build, rng: &mut Rng, c: [i32; 2], r: i32, h: i32, corner: Option<[i32; 2]>) {
    for z in -r..=r {
        for x in -r..=r {
            let wall = x.abs() == r || z.abs() == r;
            for y in 1..=h {
                b.set([c[0] + x, y, c[1] + z], if wall { pick(rng, BRICKS) } else { "minecraft:air" });
            }
            b.set([c[0] + x, 0, c[1] + z], "minecraft:polished_blackstone");
            // A floor at the top, and crenellations around it.
            b.set([c[0] + x, h + 1, c[1] + z], if wall { "minecraft:chiseled_polished_blackstone" } else { "minecraft:polished_blackstone" });
            if wall && (x + z).rem_euclid(2) == 0 {
                b.set([c[0] + x, h + 2, c[1] + z], "minecraft:polished_blackstone_brick_wall");
            }
        }
    }
    for (dx, dz) in [(-r, -r), (r, -r), (-r, r), (r, r)] {
        b.set([c[0] + dx, h + 2, c[1] + dz], "minecraft:soul_lantern[hanging=false]");
    }
    if let Some([sx, sz]) = corner {
        // The door: in the face towards the courtyard.
        let door_x = c[0] - sx * r;
        let door_z = c[1] - sz * r + sz;
        for y in 1..=3 {
            b.set([door_x, y, door_z], "minecraft:air");
        }
        b.set([c[0] - sx * (r - 1), 1, c[1]], "minecraft:soul_lantern[hanging=false]");
        let facing = if sx > 0 { "west" } else { "east" };
        let chest = match facing {
            "west" => "minecraft:chest[facing=west]",
            _ => "minecraft:chest[facing=east]",
        };
        b.chest([c[0] + sx * (r - 1), 1, c[1] + sz * (r - 1)], chest, "minecraft:chests/bastion_other");
    }
}

/// The gate in the south wall, between two squat towers.
fn gatehouse(b: &mut Build, rng: &mut Rng) {
    for side in [-1, 1] {
        tower(b, rng, [side * 5, WALL - 1], 2, 13, None);
    }
    // The opening, and an arch over it.
    for z in (WALL - 3)..=WALL + 1 {
        for x in -2..=2 {
            for y in 1..=5 {
                b.set([x, y, z], "minecraft:air");
            }
            b.set([x, 0, z], "minecraft:polished_blackstone_bricks");
        }
    }
    for x in -2..=2 {
        b.set([x, 6, WALL], "minecraft:chiseled_polished_blackstone");
    }
    // The portcullis, left half-raised and rusted open.
    for x in -2..=2 {
        b.set([x, 5, WALL - 1], "minecraft:iron_bars");
    }
    b.set([-2, 4, WALL - 1], "minecraft:iron_bars");
    b.set([2, 4, WALL - 1], "minecraft:iron_bars");
    for x in [-3, 3] {
        b.set([x, 1, WALL + 2], "minecraft:polished_blackstone");
        b.set([x, 2, WALL + 2], "minecraft:soul_campfire");
    }
}

/// The keep: walls two thick around one great hall, a red carpet to a throne of blackstone,
/// crying obsidian and gold.
fn keep(b: &mut Build, rng: &mut Rng) {
    let k = KEEP;
    for z in -k..=k {
        for x in -k..=k {
            let edge = x.abs().max(z.abs());
            for y in -1..=0 {
                b.set([x, y, z], if edge < k - 1 && (x + z).rem_euclid(2) == 0 { "minecraft:polished_deepslate" } else { "minecraft:deepslate_tiles" });
            }
            for y in 1..=KEEP_H {
                b.set([x, y, z], if edge >= k - 1 { pick(rng, BRICKS) } else { "minecraft:air" });
            }
            b.set([x, KEEP_H + 1, z], if edge >= k - 1 { "minecraft:chiseled_polished_blackstone" } else { "minecraft:polished_blackstone" });
            if edge == k && (x + z).rem_euclid(2) == 0 {
                b.set([x, KEEP_H + 2, z], "minecraft:polished_blackstone_brick_wall");
            }
        }
    }
    // The door, south.
    for z in (k - 1)..=k {
        for x in -1..=1 {
            for y in 1..=5 {
                b.set([x, y, z], "minecraft:air");
            }
        }
    }
    for x in -2..=2 {
        b.set([x, 6, k], "minecraft:gilded_blackstone");
    }
    // Windows high in the walls.
    for i in [-6, -2, 2, 6] {
        for y in 8..=10 {
            b.set([i, y, -k], "minecraft:iron_bars");
            b.set([-k, y, i], "minecraft:iron_bars");
            b.set([k, y, i], "minecraft:iron_bars");
        }
    }
    // Pillars down both sides, each with a lantern hung beside it.
    for z in [-5, 0, 5] {
        for x in [-6, 6] {
            for y in 1..=KEEP_H {
                b.set([x, y, z], "minecraft:polished_basalt");
            }
            b.set([x, KEEP_H - 2, z + 1], "minecraft:iron_chain");
            b.set([x, KEEP_H - 3, z + 1], "minecraft:soul_lantern[hanging=true]");
            b.set([x, 1, z + 1], "minecraft:soul_lantern[hanging=false]");
        }
    }
    // The carpet from the door to the dais.
    for z in -5..=(k - 2) {
        b.set([0, 1, z], "minecraft:red_carpet");
        if z % 2 == 0 {
            b.set([-1, 1, z], "minecraft:red_carpet");
            b.set([1, 1, z], "minecraft:red_carpet");
        }
    }
    // The dais: a step, then the platform under the throne.
    for x in -4..=4 {
        b.set([x, 1, -6], "minecraft:polished_blackstone_stairs[facing=south]");
        for z in -(k - 2)..=-7 {
            b.set([x, 1, z], "minecraft:polished_blackstone");
            b.set([x, 2, z], if z == -7 { "minecraft:polished_blackstone_stairs[facing=south]" } else { "minecraft:polished_blackstone" });
        }
    }
    // The throne.
    b.set([0, 3, -8], "minecraft:polished_blackstone_stairs[facing=south]");
    for y in 3..=6 {
        b.set([0, y, -9], if y == 6 { "minecraft:gilded_blackstone" } else { "minecraft:polished_blackstone_bricks" });
    }
    b.set([-1, 3, -8], "minecraft:polished_blackstone_slab");
    b.set([1, 3, -8], "minecraft:polished_blackstone_slab");
    for x in [-3, 3] {
        for y in 3..=7 {
            b.set([x, y, -9], "minecraft:crying_obsidian");
        }
        b.set([x, 3, -7], "minecraft:soul_campfire");
    }
    // The old emperor's hoard, behind the throne.
    b.chest([2, 3, -(k - 2)], "minecraft:chest[facing=south]", "minecraft:chests/bastion_treasure");
}

/// The spire over the keep, crowned with soul fire.
fn spire(b: &mut Build, rng: &mut Rng) {
    let base = KEEP_H + 2;
    let top = base + 18;
    for y in base..=top {
        let r: i32 = if y > top - 4 { 1 } else { 2 };
        for z in -r..=r {
            for x in -r..=r {
                if x.abs() == r || z.abs() == r {
                    b.set([x, y, z], pick(rng, BRICKS));
                }
            }
        }
    }
    // Spikes around the crown.
    for (x, z) in [(-2, -2), (2, -2), (-2, 2), (2, 2)] {
        for y in (top - 3)..=(top + 1) {
            b.set([x, y, z], if y == top + 1 { "minecraft:gilded_blackstone" } else { "minecraft:polished_blackstone_brick_wall" });
        }
    }
    b.set([0, top, 0], "minecraft:soul_soil");
    b.set([0, top + 1, 0], "minecraft:soul_fire");
    for (x, z) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        b.set([x, top, z], "minecraft:crying_obsidian");
    }
}

/// The road up to the gate: blackstone between rows of skull-topped posts.
fn approach(b: &mut Build, rng: &mut Rng) {
    for z in (WALL + 1)..=(WALL + 14) {
        for x in -2..=2 {
            b.set([x, 0, z], if rng.chance(0.2) { "minecraft:cracked_polished_blackstone_bricks" } else { "minecraft:polished_blackstone_bricks" });
            for y in 1..=4 {
                b.set([x, y, z], "minecraft:air");
            }
        }
        if (z - WALL) % 4 == 0 {
            for x in [-4, 4] {
                b.set([x, 0, z], "minecraft:polished_blackstone");
                b.set([x, 1, z], "minecraft:polished_blackstone_brick_wall");
                b.set([x, 2, z], "minecraft:polished_blackstone_brick_wall");
                b.set([x, 3, z], "minecraft:skeleton_skull");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_citadel_stands_and_its_fights_have_room() {
        let b = build(7);
        assert_eq!(b, build(7));
        let (lo, hi) = b.bounds().unwrap();
        assert!(hi[1] > 30, "the spire should be seen from afar");
        assert!(lo[0] >= -40 && hi[0] <= 40 && hi[2] <= 40);
        let at = |p: [i32; 3]| b.blocks.iter().rev().find(|(q, _)| *q == p).map(|(_, s)| *s);
        // Every fight spot stands on something with headroom.
        for spot in [GATE, COURTYARD, THRONE_HALL] {
            assert_ne!(at([spot[0], 0, spot[2]]).unwrap_or("minecraft:air"), "minecraft:air", "{spot:?} has no floor");
            for y in 1..=3 {
                let s = at([spot[0], y, spot[2]]).unwrap_or("minecraft:air");
                assert!(s == "minecraft:air" || s.ends_with("carpet"), "{spot:?} blocked at {y} by {s}");
            }
        }
        // A way in: the gate and the keep's door are open.
        assert_eq!(at([0, 2, WALL]), Some("minecraft:air"));
        assert_eq!(at([0, 2, KEEP]), Some("minecraft:air"));
        assert_eq!(b.chests.len(), 5);
    }
}
