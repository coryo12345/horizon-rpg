//! Building styled chat text.
use mod_api::Text;
use mod_api::text::TextStyle;

/// Text in a colour (`0xRRGGBB`).
pub fn colored(s: impl Into<String>, rgb: u32) -> Text {
    let mut style = TextStyle::default();
    style.color = Some(format!("#{:06X}", rgb & 0xFF_FFFF));
    Text::literal(s).with_style(style)
}

/// Bold text in a colour.
pub fn bold(s: impl Into<String>, rgb: u32) -> Text {
    let mut style = TextStyle::default();
    style.color = Some(format!("#{:06X}", rgb & 0xFF_FFFF));
    style.bold = Some(true);
    Text::literal(s).with_style(style)
}

/// Joins pieces into one line.
pub fn line(parts: impl IntoIterator<Item = Text>) -> Text {
    parts.into_iter().fold(Text::literal(""), Text::append)
}

pub const GOLD: u32 = 0xF2C14E;
pub const GREY: u32 = 0xA8A8A8;
pub const WHITE: u32 = 0xFFFFFF;
pub const RED: u32 = 0xE05A47;
