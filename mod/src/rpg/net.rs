//! Messages between client and server, encoded with the core codec. The adapter carries the
//! bytes on one channel per direction; everything about their meaning lives here.
//!
//! Clients only *ask*: the server validates every request against its own state.
use crate::rpg::abilities::{BAR_PAGES, TOTAL_SLOTS};
use crate::rpg::util::codec::{Codec, DecodeError, DecodeResult, Reader, Writer};

/// Bumped when a message's meaning changes incompatibly. Part of the channel's version, so
/// mismatched clients are refused at join with a clear reason.
pub const PROTOCOL: &str = "4";

/// Client → server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// Use whatever is in ability bar slot `slot`.
    UseSlot { slot: u8 },
    /// Put an action (or nothing) in a bar slot.
    SetSlot { slot: u8, action: Option<String> },
    /// Put an action in the first empty slot, or take it off the bar if it's there.
    ToggleAction { action: String },
    /// Answer an NPC's dialogue (`choice` is a [`crate::rpg::npc::dialogue::Choice`] tag).
    Dialogue { entity: u32, choice: u16 },
    /// Give up the quest at this index of the log.
    AbandonQuest { index: u8 },
    /// Show this quest on the HUD tracker.
    PinQuest { index: u8 },
    /// Buy line `line` of a trader's stock.
    Buy { entity: u32, line: u8 },
    /// Sell one (or all) of an item to a trader.
    Sell { entity: u32, item: String, all: bool },
    /// Show this page of the ability bar.
    BarPage { page: u8 },
    /// Call the artifacts you bear back to you.
    CallArtifacts,
}

mod tag {
    pub const USE_SLOT: u8 = 1;
    pub const SET_SLOT: u8 = 2;
    pub const TOGGLE_ACTION: u8 = 3;
    pub const DIALOGUE: u8 = 4;
    pub const ABANDON_QUEST: u8 = 5;
    pub const PIN_QUEST: u8 = 6;
    pub const BUY: u8 = 7;
    pub const SELL: u8 = 8;
    pub const BAR_PAGE: u8 = 9;
    pub const CALL_ARTIFACTS: u8 = 10;
}

impl Codec for Request {
    fn encode(&self, w: &mut Writer) {
        match self {
            Request::UseSlot { slot } => {
                w.u8(tag::USE_SLOT);
                w.u8(*slot);
            }
            Request::SetSlot { slot, action } => {
                w.u8(tag::SET_SLOT);
                w.u8(*slot);
                action.encode(w);
            }
            Request::ToggleAction { action } => {
                w.u8(tag::TOGGLE_ACTION);
                w.str(action);
            }
            Request::Dialogue { entity, choice } => {
                w.u8(tag::DIALOGUE);
                w.varint(*entity as u64);
                w.varint(*choice as u64);
            }
            Request::AbandonQuest { index } => {
                w.u8(tag::ABANDON_QUEST);
                w.u8(*index);
            }
            Request::PinQuest { index } => {
                w.u8(tag::PIN_QUEST);
                w.u8(*index);
            }
            Request::Buy { entity, line } => {
                w.u8(tag::BUY);
                w.varint(*entity as u64);
                w.u8(*line);
            }
            Request::Sell { entity, item, all } => {
                w.u8(tag::SELL);
                w.varint(*entity as u64);
                w.str(item);
                w.bool(*all);
            }
            Request::BarPage { page } => {
                w.u8(tag::BAR_PAGE);
                w.u8(*page);
            }
            Request::CallArtifacts => w.u8(tag::CALL_ARTIFACTS),
        }
    }

    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let slot = |r: &mut Reader<'_>| -> DecodeResult<u8> {
            let s = r.u8()?;
            if (s as usize) < TOTAL_SLOTS { Ok(s) } else { Err(DecodeError::Invalid("bar slot")) }
        };
        match r.u8()? {
            tag::USE_SLOT => Ok(Request::UseSlot { slot: slot(r)? }),
            tag::SET_SLOT => Ok(Request::SetSlot { slot: slot(r)?, action: Option::<String>::decode(r)? }),
            tag::TOGGLE_ACTION => Ok(Request::ToggleAction { action: r.str()? }),
            tag::DIALOGUE => Ok(Request::Dialogue { entity: r.varint()? as u32, choice: r.varint()? as u16 }),
            tag::ABANDON_QUEST => Ok(Request::AbandonQuest { index: r.u8()? }),
            tag::PIN_QUEST => Ok(Request::PinQuest { index: r.u8()? }),
            tag::BUY => Ok(Request::Buy { entity: r.varint()? as u32, line: r.u8()? }),
            tag::SELL => Ok(Request::Sell { entity: r.varint()? as u32, item: r.str()?, all: r.bool()? }),
            tag::BAR_PAGE => match r.u8()? {
                p if (p as usize) < BAR_PAGES => Ok(Request::BarPage { page: p }),
                _ => Err(DecodeError::Invalid("bar page")),
            },
            tag::CALL_ARTIFACTS => Ok(Request::CallArtifacts),
            _ => Err(DecodeError::Invalid("request tag")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        for req in [
            Request::UseSlot { slot: 4 },
            Request::SetSlot { slot: 0, action: Some("leap".into()) },
            Request::SetSlot { slot: 1, action: None },
            Request::ToggleAction { action: "dash".into() },
            Request::Dialogue { entity: 1234, choice: 0x302 },
            Request::AbandonQuest { index: 2 },
            Request::PinQuest { index: 0 },
            Request::Buy { entity: 9, line: 3 },
            Request::Sell { entity: 9, item: "minecraft:wheat".into(), all: true },
            Request::UseSlot { slot: 14 },
            Request::BarPage { page: 2 },
            Request::CallArtifacts,
        ] {
            assert_eq!(Request::from_bytes(&req.to_bytes()).unwrap(), req);
        }
    }

    #[test]
    fn rejects_bad_input() {
        assert!(Request::from_bytes(&[tag::USE_SLOT, 15]).is_err());
        assert!(Request::from_bytes(&[tag::BAR_PAGE, 3]).is_err());
        assert!(Request::from_bytes(&[200]).is_err());
        assert!(Request::from_bytes(&[]).is_err());
    }
}
