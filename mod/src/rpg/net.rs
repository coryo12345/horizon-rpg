//! Messages between client and server, encoded with the core codec. The adapter carries the
//! bytes on one channel per direction; everything about their meaning lives here.
//!
//! Clients only *ask*: the server validates every request against its own state.
use crate::rpg::abilities::BAR_SLOTS;
use crate::rpg::util::codec::{Codec, DecodeError, DecodeResult, Reader, Writer};

/// Bumped when a message's meaning changes incompatibly. Part of the channel's version, so
/// mismatched clients are refused at join with a clear reason.
pub const PROTOCOL: &str = "1";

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
    Dialogue { entity: u32, choice: u8 },
}

mod tag {
    pub const USE_SLOT: u8 = 1;
    pub const SET_SLOT: u8 = 2;
    pub const TOGGLE_ACTION: u8 = 3;
    pub const DIALOGUE: u8 = 4;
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
                w.u8(*choice);
            }
        }
    }

    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let slot = |r: &mut Reader<'_>| -> DecodeResult<u8> {
            let s = r.u8()?;
            if (s as usize) < BAR_SLOTS { Ok(s) } else { Err(DecodeError::Invalid("bar slot")) }
        };
        match r.u8()? {
            tag::USE_SLOT => Ok(Request::UseSlot { slot: slot(r)? }),
            tag::SET_SLOT => Ok(Request::SetSlot { slot: slot(r)?, action: Option::<String>::decode(r)? }),
            tag::TOGGLE_ACTION => Ok(Request::ToggleAction { action: r.str()? }),
            tag::DIALOGUE => Ok(Request::Dialogue { entity: r.varint()? as u32, choice: r.u8()? }),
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
            Request::Dialogue { entity: 1234, choice: 2 },
        ] {
            assert_eq!(Request::from_bytes(&req.to_bytes()).unwrap(), req);
        }
    }

    #[test]
    fn rejects_bad_input() {
        assert!(Request::from_bytes(&[tag::USE_SLOT, 9]).is_err());
        assert!(Request::from_bytes(&[200]).is_err());
        assert!(Request::from_bytes(&[]).is_err());
    }
}
