//! The dialogue page: what an NPC says, and the answers. The server sends each page; a click
//! sends the answer back.
use super::draw::{self, GOLD, ROW_HOVER, TEXT, TEXT_DIM};
use super::state;
use crate::rpg::net::Request;
use crate::rpg::npc::dialogue::Choice;
use crate::rpg::ui::dialogue::{DialogueLayout, LINE_H, MAX_LINES};
use crate::rpg::ui::{argb, wrap};
use mod_api::DrawContext;

pub fn render(draw: &mut dyn DrawContext, mouse: [f32; 2]) {
    let Some(view) = state::lock().dialogue.clone() else { return };
    let layout = DialogueLayout::new(draw.size(), view.choices.len());
    draw::panel(draw, layout.panel);
    let h = layout.header;
    draw::text(draw, &view.name, [h.x + 2.0, h.y + 2.0], GOLD);
    draw.text(&view.title, [h.x + 2.0, h.y + 12.0], TEXT_DIM, false);
    draw.fill([h.x, h.bottom() - 2.0, h.w, 1.0], argb(0x90, 0xB89B5E));
    let measure = |s: &str| draw.text_width(s);
    let lines = wrap(&format!("\"{}\"", view.text), layout.text.w - 4.0, measure);
    for (i, line) in lines.iter().take(MAX_LINES).enumerate() {
        draw::text(draw, line, [layout.text.x + 2.0, layout.text.y + 3.0 + i as f32 * LINE_H], TEXT);
    }
    for (i, (choice, r)) in view.choices.iter().zip(&layout.choices).enumerate() {
        if r.contains(mouse) {
            draw.fill(r.arr(), ROW_HOVER);
        }
        draw::text(draw, &format!("{}. {}", i + 1, choice.label()), [r.x + 4.0, r.y + 3.0], if r.contains(mouse) { GOLD } else { TEXT });
    }
}

/// A click on the page; true when it hit an answer.
pub fn click(mouse: [f32; 2]) -> bool {
    let mut s = state::lock();
    let Some(view) = s.dialogue.clone() else { return false };
    let layout = DialogueLayout::new(s.screen_size, view.choices.len());
    let Some(i) = layout.choice_at(mouse) else { return false };
    let choice = view.choices[i];
    s.outbox.push(Request::Dialogue { entity: view.entity, choice: choice.tag() });
    if choice == Choice::Farewell {
        s.dialogue = None;
        s.close_requested = true;
    }
    true
}
