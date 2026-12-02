//! Draws residents as people: a humanoid built from boxes, each textured with a small grey
//! texture tinted from the resident's [`Look`] (skin tone, hair, outfit colours). Looks arrive
//! with the synced `NPC` attachment; the client tick copies them into a table the renderer reads
//! (renderers can't reach the world).
use crate::game::attachments::{NPC, StoredNpc};
use crate::rpg::npc::look::{self, Extra, Hat, Look, Outfit};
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

const GOLD: u32 = 0xE8C040;
const WOOD: u32 = 0xFFC890;

impl EntityRenderer for NpcRenderer {
    fn submit(&self, e: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let l = look_of(e.id);
        let (body, head_yaw, head_pitch, walk, speed, scale, dying) = match &e.living {
            Some(s) => (s.body_rot, s.y_rot, s.x_rot, s.walk_animation_pos, s.walk_animation_speed, s.scale * s.age_scale, s.death_time),
            None => (e.yaw, 0.0, e.pitch, 0.0, 0.0, 1.0, 0.0),
        };
        // People come in heights (children are small).
        let scale = scale * l.height as f32 / 100.0;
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
            Outfit::Tunic | Outfit::Dress => (cloth, false, l.legs, false),
            Outfit::Apron => (0xD8D0C0, false, l.legs, false),
            Outfit::Robe => (cloth, true, cloth, false),
            Outfit::Armor => (cloth, true, darken(cloth, 0.85), true),
            Outfit::Doublet => (cloth, true, l.legs, false),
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
        match l.outfit {
            Outfit::Apron => part(draw, [-3.5, 4.0, 2.3], [3.5, 22.0, 2.8], CLOTH, None, cloth),
            Outfit::Robe => {
                // The robe's hem hangs over the legs.
                let (ra, rb) = grow([-4.0, 2.0, -2.0], [4.0, 12.0, 2.0], 0.45);
                part(draw, ra, rb, CLOTH, None, darken(cloth, 0.9));
                part(draw, [-0.5, 12.0, 2.3], [0.5, 23.5, 2.5], CLOTH, None, darken(trim, 1.4));
            }
            Outfit::Dress => {
                // A skirt to the ankles, a little wider at the hem.
                let (ra, rb) = grow([-4.0, 5.0, -2.0], [4.0, 12.5, 2.0], 0.5);
                part(draw, ra, rb, CLOTH, None, cloth);
                let (ha, hb) = grow([-4.0, 1.0, -2.0], [4.0, 5.0, 2.0], 0.8);
                part(draw, ha, hb, CLOTH, None, darken(cloth, 0.85));
                // A bodice lace down the front.
                part(draw, [-0.4, 14.0, 2.3], [0.4, 22.0, 2.45], CLOTH, None, 0xF0E8D8);
            }
            Outfit::Doublet => {
                // Gold buttons down the front and a high collar.
                for y in [15.0f32, 17.5, 20.0, 22.5] {
                    part(draw, [-0.5, y, 2.25], [0.5, y + 1.0, 2.6], METAL, None, GOLD);
                }
                let (ca, cb) = grow([-4.0, 23.0, -2.0], [4.0, 24.2, 2.0], 0.5);
                part(draw, ca, cb, CLOTH, None, darken(cloth, 0.6));
            }
            _ => {}
        }
        // What they carry on their back or hip.
        match l.extra {
            Extra::Pack => {
                part(draw, [-3.5, 13.0, -5.8], [3.5, 23.0, -2.3], LEATHER, None, 0xD0B090);
                part(draw, [-3.8, 22.0, -6.0], [3.8, 23.5, -2.2], CLOTH, None, 0x8A6A4A);
            }
            Extra::Lute => {
                draw.push();
                draw.rotate_about([0.0, 0.0, 1.0], 35.0, [0.0, 18.0 * px, 0.0]);
                part(draw, [-2.6, 12.0, -4.6], [2.6, 18.0, -2.4], LEATHER, None, WOOD);
                part(draw, [-0.6, 18.0, -4.0], [0.6, 27.0, -3.0], LEATHER, None, darken(WOOD, 0.6));
                draw.pop();
            }
            Extra::Sword => {
                part(draw, [4.3, 3.5, -0.6], [5.1, 12.5, 0.6], LEATHER, None, 0x806050);
                part(draw, [4.2, 12.5, -1.5], [5.2, 13.3, 1.5], METAL, None, 0xA0A0A8);
                part(draw, [4.35, 13.3, -0.4], [5.05, 16.0, 0.4], LEATHER, None, 0x705040);
            }
            Extra::Hammer => {
                part(draw, [2.4, 7.5, 2.3], [3.2, 13.0, 3.1], LEATHER, None, WOOD);
                part(draw, [1.4, 11.8, 2.1], [4.2, 13.6, 3.3], METAL, None, 0x6A6A70);
            }
            _ => {}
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
            if i == 1 && l.extra == Extra::Book {
                // A book held at the side.
                part(draw, [8.1, 13.0, -2.0], [9.4, 19.0, 2.4], CLOTH, None, 0x8A2A2A);
                part(draw, [8.0, 13.3, -1.7], [8.2, 18.7, 2.1], CLOTH, None, 0xF0E8D0);
            }
            draw.pop();
        }
        // Head, turned and tipped about the neck. Children's heads are big for their bodies.
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], -head_yaw, [0.0, 24.0 * px, 0.0]);
        draw.rotate_about([1.0, 0.0, 0.0], head_pitch, [0.0, 24.0 * px, 0.0]);
        if l.is_child() {
            draw.translate([0.0, 24.0 * px, 0.0]);
            draw.scale([1.2, 1.2, 1.2]);
            draw.translate([0.0, -24.0 * px, 0.0]);
        }
        let face = l.face_texture();
        part(draw, [-4.0, 24.0, -4.0], [4.0, 32.0, 4.0], SKIN, Some((&face, [0.0, 0.0, 8.0, 8.0])), l.skin);
        head_wear(draw, &l, metal, trim);
        draw.pop();
        draw.pop();
        Ok(())
    }
}

/// Hair, beard and hat (or a guard's helmet).
fn head_wear(draw: &mut dyn BlockEntityDrawContext, l: &Look, metal: bool, trim: u32) {
    let hc = l.hair_color;
    match l.beard {
        look::beard::FULL => {
            part(draw, [-4.2, 23.3, 3.6], [4.2, 26.0, 4.5], HAIR, None, hc);
            part(draw, [-4.3, 24.0, 1.0], [-3.7, 27.5, 4.4], HAIR, None, hc);
            part(draw, [3.7, 24.0, 1.0], [4.3, 27.5, 4.4], HAIR, None, hc);
        }
        look::beard::MOUSTACHE => part(draw, [-2.6, 26.2, 4.0], [2.6, 27.0, 4.5], HAIR, None, hc),
        look::beard::GOATEE => {
            part(draw, [-1.3, 23.2, 4.0], [1.3, 26.0, 4.6], HAIR, None, hc);
            part(draw, [-2.2, 26.2, 4.0], [2.2, 26.9, 4.4], HAIR, None, hc);
        }
        _ => {}
    }
    if metal {
        // A helmet: cap and back, the face left open.
        part(draw, [-4.5, 29.5, -4.5], [4.5, 32.6, 4.5], METAL, None, l.cloth);
        part(draw, [-4.5, 25.0, -4.5], [4.5, 29.5, -3.5], METAL, None, l.cloth);
        return;
    }
    let cap = |draw: &mut dyn BlockEntityDrawContext| {
        part(draw, [-4.3, 30.0, -4.3], [4.3, 32.4, 4.3], HAIR, None, hc);
        part(draw, [-4.3, 27.0, -4.3], [4.3, 30.0, -3.5], HAIR, None, hc);
    };
    match l.hair % look::HAIRS {
        look::hair::SHORT => cap(draw),
        look::hair::LONG => {
            cap(draw);
            part(draw, [-4.4, 21.0, -4.4], [4.4, 30.0, -3.4], HAIR, None, hc);
            part(draw, [-4.4, 23.0, -3.4], [-3.6, 30.0, 2.0], HAIR, None, hc);
            part(draw, [3.6, 23.0, -3.4], [4.4, 30.0, 2.0], HAIR, None, hc);
        }
        look::hair::BALDING => part(draw, [-4.3, 27.0, -4.3], [4.3, 29.5, -3.5], HAIR, None, hc),
        look::hair::HOOD => {
            part(draw, [-4.5, 29.0, -4.5], [4.5, 32.6, 4.5], CLOTH, None, trim);
            part(draw, [-4.5, 23.5, -4.5], [4.5, 29.0, -3.5], CLOTH, None, trim);
            part(draw, [-4.6, 25.0, -3.5], [-3.8, 29.0, 3.8], CLOTH, None, trim);
            part(draw, [3.8, 25.0, -3.5], [4.6, 29.0, 3.8], CLOTH, None, trim);
        }
        look::hair::PONYTAIL => {
            cap(draw);
            part(draw, [-1.0, 28.5, -5.0], [1.0, 30.5, -4.2], CLOTH, None, darken(l.cloth, 0.7));
            part(draw, [-1.0, 21.5, -5.6], [1.0, 29.0, -4.3], HAIR, None, hc);
        }
        look::hair::BUN => {
            cap(draw);
            part(draw, [-1.8, 28.5, -6.2], [1.8, 31.8, -4.3], HAIR, None, hc);
        }
        look::hair::BRAIDS => {
            cap(draw);
            part(draw, [-4.4, 25.0, -4.4], [4.4, 30.0, -3.4], HAIR, None, hc);
            part(draw, [-5.0, 19.5, -1.0], [-3.8, 28.0, 1.0], HAIR, None, hc);
            part(draw, [3.8, 19.5, -1.0], [5.0, 28.0, 1.0], HAIR, None, hc);
        }
        _ => {}
    }
    match l.hat {
        Hat::Straw => {
            part(draw, [-7.0, 31.4, -7.0], [7.0, 32.1, 7.0], CLOTH, None, 0xD8C070);
            part(draw, [-4.4, 31.4, -4.4], [4.4, 34.6, 4.4], CLOTH, None, 0xD0B460);
            part(draw, [-4.5, 32.0, -4.5], [4.5, 32.7, 4.5], CLOTH, None, 0x8A3A2A);
        }
        Hat::Cap => part(draw, [-4.8, 31.0, -4.8], [4.8, 33.0, 4.8], CLOTH, None, darken(l.cloth, 0.75)),
        Hat::Feathered => {
            part(draw, [-4.8, 31.0, -4.8], [4.8, 33.2, 4.8], CLOTH, None, darken(l.cloth, 0.8));
            part(draw, [3.2, 31.5, -2.5], [4.2, 38.0, -1.3], CLOTH, None, 0xF4F0E8);
        }
        Hat::Circlet => {
            for (a, b) in [
                ([-4.45, 30.4, 4.0], [4.45, 31.4, 4.45]),
                ([-4.45, 30.4, -4.45], [4.45, 31.4, -4.0]),
                ([-4.45, 30.4, -4.0], [-4.0, 31.4, 4.0]),
                ([4.0, 30.4, -4.0], [4.45, 31.4, 4.0]),
                ([-0.6, 31.4, 4.0], [0.6, 32.6, 4.45]),
            ] {
                part(draw, a, b, METAL, None, GOLD);
            }
        }
        Hat::Kerchief => {
            let c = darken(l.cloth, 1.35);
            part(draw, [-4.45, 29.5, -4.45], [4.45, 32.5, 4.45], CLOTH, None, c);
            part(draw, [-4.45, 25.5, -4.6], [4.45, 29.5, -3.6], CLOTH, None, c);
        }
        Hat::Mortar => {
            part(draw, [-4.4, 31.0, -4.4], [4.4, 32.6, 4.4], CLOTH, None, 0x2A2A30);
            part(draw, [-5.6, 32.6, -5.6], [5.6, 33.2, 5.6], CLOTH, None, 0x24242A);
            part(draw, [4.6, 28.0, -0.3], [5.0, 33.0, 0.3], CLOTH, None, GOLD);
        }
        Hat::None => {}
    }
}
