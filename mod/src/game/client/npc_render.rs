//! Draws residents as people: a humanoid built from boxes, each textured with a small grey
//! texture tinted from the resident's [`Look`] (skin tone, hair, outfit colours). Looks arrive
//! with the synced `NPC` attachment; the client tick copies them into a table the renderer reads
//! (renderers can't reach the world).
use crate::game::attachments::{NPC, StoredNpc};
use crate::rpg::npc::look::{self, Look, Outfit};
use mod_api::{BlockEntityDrawContext, ClientHost, CubeFace, EntityRenderState, EntityRenderer, Holder};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

static LOOKS: Mutex<Option<HashMap<u32, Look>>> = Mutex::new(None);

pub fn register(event: &mut mod_api::RegisterEntityRenderersEvent<'_>) {
    event.renderers.register(crate::game::npc::KIND.into(), Arc::new(NpcRenderer));
}

/// Each second: the looks of the residents near the local player.
pub fn refresh(host: &mut dyn ClientHost, tick: u64) {
    if tick % 20 != 3 {
        return;
    }
    let Some(player) = host.local_player() else { return };
    let (Some(level), Some(p)) = (player.level(host), player.entity().position(host)) else { return };
    let r = 64.0;
    let mut found = HashMap::new();
    for e in level.entities_in(host, [p[0] - r, p[1] - r, p[2] - r], [p[0] + r, p[1] + r, p[2] + r]).unwrap_or_default() {
        if e.kind(host).map(|k| k.id(host)).as_deref() != Some(crate::game::npc::KIND) {
            continue;
        }
        if let Ok(Some(StoredNpc { look: Some(l), .. })) = NPC.get_existing(host.attachments(), Holder::Entity(e.id())) {
            found.insert(e.id(), l);
        }
    }
    *LOOKS.lock().unwrap_or_else(|p| p.into_inner()) = Some(found);
}

fn look_of(id: u32) -> Look {
    LOOKS.lock().ok().and_then(|g| g.as_ref().and_then(|m| m.get(&id).copied())).unwrap_or_default()
}

const SKIN: &str = "rpg:entity/npc_skin";
const CLOTH: &str = "rpg:entity/npc_cloth";
const HAIR: &str = "rpg:entity/npc_hair";
const METAL: &str = "rpg:entity/npc_metal";
const LEATHER: &str = "rpg:entity/npc_leather";

/// A box from `a` to `b` (texels), every face in `sprite` with UVs sized to the face, and the
/// front (south) face in `front` if given.
fn part(draw: &mut dyn BlockEntityDrawContext, a: [f32; 3], b: [f32; 3], sprite: &str, front: Option<(&str, [f32; 4])>, tint: u32) {
    let (w, h, d) = ((b[0] - a[0]).min(16.0), (b[1] - a[1]).min(16.0), (b[2] - a[2]).min(16.0));
    let f = |uw: f32, uh: f32| Some(CubeFace::new(sprite).with_uv([0.0, 0.0, uw.max(0.5), uh.max(0.5)]));
    let south = match front {
        Some((s, uv)) => Some(CubeFace::new(s).with_uv(uv)),
        None => f(w, h),
    };
    draw.cube(a, b, [f(w, d), f(w, d), f(w, h), south, f(d, h), f(d, h)], tint);
}

/// Grows a box by `by` texels on every side (an outer layer).
fn grow(a: [f32; 3], b: [f32; 3], by: f32) -> ([f32; 3], [f32; 3]) {
    ([a[0] - by, a[1] - by, a[2] - by], [b[0] + by, b[1] + by, b[2] + by])
}

fn darken(rgb: u32, f: f32) -> u32 {
    let c = |s: u32| ((((rgb >> s) & 0xFF) as f32 * f) as u32).min(255) << s;
    c(16) | c(8) | c(0)
}

struct NpcRenderer;

impl EntityRenderer for NpcRenderer {
    fn submit(&self, e: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let l = look_of(e.id);
        let (body, head_yaw, head_pitch, walk, speed, scale, dying) = match &e.living {
            Some(s) => (s.body_rot, s.y_rot, s.x_rot, s.walk_animation_pos, s.walk_animation_speed, s.scale * s.age_scale, s.death_time),
            None => (e.yaw, 0.0, e.pitch, 0.0, 0.0, 1.0, 0.0),
        };
        draw.push();
        // Feet at the origin; face the way the body faces (0 = south).
        draw.rotate_about([0.0, 1.0, 0.0], -body, [0.0; 3]);
        if dying > 0.0 {
            // Topple over sideways, as vanilla's death animation does.
            let t = ((dying - 1.0) / 20.0 * 1.6).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], t * 90.0, [0.0; 3]);
        }
        if scale != 1.0 && scale > 0.0 {
            draw.scale([scale, scale, scale]);
        }
        let px = 1.0 / 16.0;
        let cloth = l.cloth;
        let trim = darken(cloth, 0.7);
        let (shirt, sleeves_full, legs_cloth, metal) = match l.outfit {
            Outfit::Tunic => (cloth, false, darken(cloth, 0.6), false),
            Outfit::Apron => (0xD8D0C0, false, 0x5A4A3A, false),
            Outfit::Robe => (cloth, true, cloth, false),
            Outfit::Armor => (cloth, true, darken(cloth, 0.85), true),
        };
        let body_tex = if metal { METAL } else { CLOTH };

        // Legs, swinging about the hip.
        for (i, x0) in [-4.0f32, 0.0].into_iter().enumerate() {
            draw.push();
            let swing = look::limb_swing(walk, speed, i == 1);
            draw.rotate_about([1.0, 0.0, 0.0], swing, [0.0, 12.0 * px, 0.0]);
            let (a, b) = ([x0, 0.0, -2.0], [x0 + 4.0, 12.0, 2.0]);
            part(draw, a, b, SKIN, None, l.skin);
            let (ga, gb) = grow(a, [b[0], b[1], b[2]], 0.25);
            part(draw, [ga[0], 3.0, ga[2]], gb, body_tex, None, legs_cloth);
            let (ba, bb) = grow(a, [b[0], 3.0, b[2]], 0.3);
            part(draw, ba, bb, LEATHER, None, 0xFFFFFF);
            draw.pop();
        }
        // Body.
        let (a, b) = ([-4.0, 12.0, -2.0], [4.0, 24.0, 2.0]);
        let (ga, gb) = grow(a, b, 0.25);
        part(draw, ga, gb, body_tex, None, shirt);
        // A belt.
        let (ba, bb) = grow([-4.0, 12.0, -2.0], [4.0, 13.5, 2.0], 0.35);
        part(draw, ba, bb, LEATHER, None, 0xFFFFFF);
        if l.outfit == Outfit::Apron {
            part(draw, [-3.5, 4.0, 2.3], [3.5, 22.0, 2.8], CLOTH, None, cloth);
        }
        if l.outfit == Outfit::Robe {
            // The robe's hem hangs over the legs.
            let (ra, rb) = grow([-4.0, 2.0, -2.0], [4.0, 12.0, 2.0], 0.45);
            part(draw, ra, rb, CLOTH, None, darken(cloth, 0.9));
            part(draw, [-0.5, 12.0, 2.3], [0.5, 23.5, 2.5], CLOTH, None, darken(trim, 1.4));
        }
        // Arms, swinging opposite the legs.
        for (i, x0) in [-8.0f32, 4.0].into_iter().enumerate() {
            draw.push();
            let swing = look::limb_swing(walk, speed, i == 0);
            draw.rotate_about([1.0, 0.0, 0.0], swing, [0.0, 22.0 * px, 0.0]);
            let (a, b) = ([x0, 12.0, -2.0], [x0 + 4.0, 24.0, 2.0]);
            part(draw, a, b, SKIN, None, l.skin);
            let lower = if sleeves_full { 14.0 } else { 18.0 };
            let (sa, sb) = grow([a[0], lower, a[2]], b, 0.25);
            part(draw, sa, sb, body_tex, None, shirt);
            draw.pop();
        }
        // Head, turned and tipped about the neck.
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], -head_yaw, [0.0, 24.0 * px, 0.0]);
        draw.rotate_about([1.0, 0.0, 0.0], head_pitch, [0.0, 24.0 * px, 0.0]);
        let face = l.face_texture();
        part(draw, [-4.0, 24.0, -4.0], [4.0, 32.0, 4.0], SKIN, Some((&face, [0.0, 0.0, 8.0, 8.0])), l.skin);
        if metal {
            // A helmet: cap and back, the face left open.
            part(draw, [-4.5, 29.5, -4.5], [4.5, 32.6, 4.5], METAL, None, cloth);
            part(draw, [-4.5, 25.0, -4.5], [4.5, 29.5, -3.5], METAL, None, cloth);
        } else {
            match l.hair % look::HAIRS {
                0 => {
                    // Short: a cap and the back of the head.
                    part(draw, [-4.3, 30.0, -4.3], [4.3, 32.4, 4.3], HAIR, None, l.hair_color);
                    part(draw, [-4.3, 27.0, -4.3], [4.3, 30.0, -3.5], HAIR, None, l.hair_color);
                }
                1 => {
                    // Long: down the back and sides.
                    part(draw, [-4.3, 30.0, -4.3], [4.3, 32.4, 4.3], HAIR, None, l.hair_color);
                    part(draw, [-4.4, 21.0, -4.4], [4.4, 30.0, -3.4], HAIR, None, l.hair_color);
                    part(draw, [-4.4, 25.0, -3.4], [-3.6, 30.0, 2.0], HAIR, None, l.hair_color);
                    part(draw, [3.6, 25.0, -3.4], [4.4, 30.0, 2.0], HAIR, None, l.hair_color);
                }
                2 => {
                    // Balding, with a beard.
                    part(draw, [-4.3, 27.0, -4.3], [4.3, 29.5, -3.5], HAIR, None, l.hair_color);
                    part(draw, [-4.2, 23.5, 3.6], [4.2, 26.0, 4.4], HAIR, None, l.hair_color);
                }
                _ => {
                    // A hood in the outfit's colour.
                    part(draw, [-4.5, 29.0, -4.5], [4.5, 32.6, 4.5], CLOTH, None, trim);
                    part(draw, [-4.5, 23.5, -4.5], [4.5, 29.0, -3.5], CLOTH, None, trim);
                    part(draw, [-4.6, 25.0, -3.5], [-3.8, 29.0, 3.8], CLOTH, None, trim);
                    part(draw, [3.8, 25.0, -3.5], [4.6, 29.0, 3.8], CLOTH, None, trim);
                }
            }
        }
        draw.pop();
        draw.pop();
        Ok(())
    }
}
