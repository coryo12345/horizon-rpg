//! The character sheet: every skill with its level and progress, and the selected skill's
//! rank, description and passives.
use super::draw::{self, GOLD, ROW_HOVER, ROW_SELECTED, TEXT, TEXT_DIM};
use super::state;
use crate::game::registry;
use crate::rpg::profile::PlayerProfile;
use crate::rpg::skills::{Rank, Skill, curve, perks};
use crate::rpg::ui::character::CharacterLayout;
use crate::rpg::ui::{Rect, argb, wrap};
use mod_api::{ClientHost, DrawContext};

pub fn render(_host: &dyn ClientHost, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
    let layout = CharacterLayout::new(draw.size());
    let (profile, selected) = {
        let s = state::lock();
        (s.profile.clone(), s.selected_skill)
    };
    let profile = profile.unwrap_or_default();

    draw.fill([0.0, 0.0, draw.size()[0], draw.size()[1]], 0x70000000);
    draw::panel(draw, layout.panel);
    header(draw, &layout, &profile);
    for (i, skill) in Skill::ALL.into_iter().enumerate() {
        skill_row(draw, layout.rows[i], &profile, skill, skill == selected, layout.rows[i].contains(mouse));
    }
    detail(draw, layout.detail, &profile, selected);
}

fn header(draw: &mut dyn DrawContext, layout: &CharacterLayout, profile: &PlayerProfile) {
    let h = layout.header;
    draw::text(draw, "Character", [h.x + 2.0, h.y + 3.0], GOLD);
    draw::text_right(
        draw,
        &format!("Power Level {}", profile.skills.power_level()),
        h.right() - 2.0,
        h.y + 3.0,
        TEXT,
    );
    draw.fill([h.x, h.bottom() - 4.0, h.w, 1.0], argb(0x90, 0xB89B5E));
}

fn skill_row(draw: &mut dyn DrawContext, r: Rect, profile: &PlayerProfile, skill: Skill, selected: bool, hovered: bool) {
    if selected {
        draw.fill(r.arr(), ROW_SELECTED);
    } else if hovered {
        draw.fill(r.arr(), ROW_HOVER);
    }
    if let Some(icon) = registry::skill_icon(skill) {
        draw.item(icon, [r.x + 1.0, r.y], 12.0);
    }
    let p = profile.skills.get(skill);
    draw::text(draw, skill.name(), [r.x + 15.0, r.y + 2.0], argb(0xFF, skill.color()));
    draw::text_right(draw, &format!("{}", p.level), r.right() - 30.0, r.y + 2.0, TEXT);
    draw::progress_bar(draw, Rect::new(r.right() - 27.0, r.y + 4.0, 25.0, 4.0), p.fraction(), skill.color());
}

fn detail(draw: &mut dyn DrawContext, r: Rect, profile: &PlayerProfile, skill: Skill) {
    let p = profile.skills.get(skill);
    let mut y = r.y + 2.0;
    if let Some(icon) = registry::skill_icon(skill) {
        draw.item(icon, [r.x, y], 16.0);
    }
    draw::text(draw, skill.name(), [r.x + 20.0, y], argb(0xFF, skill.color()));
    draw::text(draw, &format!("{} · {}", Rank::of(p.level).name(), skill.category().name()), [r.x + 20.0, y + 9.0], TEXT_DIM);
    y += 22.0;

    draw::text(draw, &format!("Level {}", p.level), [r.x, y], TEXT);
    let xp_text = if p.level >= curve::MAX_LEVEL {
        "MAX".to_string()
    } else {
        format!("{} / {} XP", p.xp, curve::xp_to_next(p.level))
    };
    draw::text_right(draw, &xp_text, r.right(), y, TEXT_DIM);
    y += 10.0;
    draw::progress_bar(draw, Rect::new(r.x, y, r.w, 6.0), p.fraction(), skill.color());
    y += 12.0;

    let measure = |s: &str| draw.text_width(s);
    let lines = wrap(skill.description(), r.w, measure);
    for line in lines {
        draw::text(draw, &line, [r.x, y], TEXT_DIM);
        y += 10.0;
    }
    y += 4.0;

    let perks = perks::describe(skill, p.level);
    if !perks.is_empty() {
        draw::text(draw, "Passives", [r.x, y], GOLD);
        y += 11.0;
        for perk in perks {
            draw::text(draw, perk.name, [r.x + 4.0, y], TEXT);
            draw::text_right(draw, &perk.value, r.right(), y, argb(0xFF, skill.color()));
            y += 10.0;
        }
    }
}

/// A click on the sheet: select the skill under the mouse.
pub fn click(mouse: [f32; 2]) -> bool {
    let size = state::lock().screen_size;
    let layout = CharacterLayout::new(size);
    if let Some(skill) = layout.skill_at(mouse) {
        state::lock().selected_skill = skill;
        return true;
    }
    false
}
