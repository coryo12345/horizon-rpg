//! The mod's attachment types: where core data lives in the world.
//!
//! Every value is stored as one byte array produced by the core's codec, wrapped in a compound
//! (`{d: [B; ...]}`), so the on-disk and synced format is whatever the core defines.
use crate::rpg::MOD_ID;
use crate::rpg::magic::Mana;
use crate::rpg::npc::NpcId;
use std::collections::BTreeSet;
use crate::rpg::profile::PlayerProfile;
use crate::rpg::skills::placed::PlacedBlocks;
use crate::rpg::util::codec::{Codec, DecodeResult, Reader, Writer};
use crate::rpg::world::WorldPlan;
use mod_api::{AttachmentCodec, AttachmentError, AttachmentType, Compound, Tag};

const KEY: &str = "d";

fn encode<T: Codec>(value: &T) -> Result<Compound, AttachmentError> {
    Ok([(KEY.into(), Tag::ByteArray(value.to_bytes()))].into())
}

fn decode<T: Codec>(data: &Compound) -> Result<T, AttachmentError> {
    match data.get(&KEY.into()) {
        Some(Tag::ByteArray(bytes)) => T::from_bytes(bytes).map_err(|_| AttachmentError::Decode),
        _ => Err(AttachmentError::Decode),
    }
}

/// Everything about a player: skills, settings, later spells and quests. Kept through death and
/// synced to the client, which reads it for the HUD and screens.
pub static PROFILE: AttachmentType<PlayerProfile> = AttachmentType {
    namespace: MOD_ID,
    name: "profile",
    default: PlayerProfile::default,
    codec: Some(AttachmentCodec { encode: encode::<PlayerProfile>, decode: decode::<PlayerProfile> }),
    copy_on_death: true,
    sync: true,
};

/// A player's mana, separate from the profile because it changes constantly: syncing this
/// small value is cheap, re-sending the whole profile isn't.
pub static MANA: AttachmentType<Mana> = AttachmentType {
    namespace: MOD_ID,
    name: "mana",
    default: Mana::default,
    codec: Some(AttachmentCodec { encode: encode::<Mana>, decode: decode::<Mana> }),
    copy_on_death: false,
    sync: true,
};

/// Blocks players placed in a chunk (no skill XP for breaking them).
pub static PLACED: AttachmentType<PlacedBlocks> = AttachmentType {
    namespace: MOD_ID,
    name: "placed",
    default: PlacedBlocks::default,
    codec: Some(AttachmentCodec { encode: encode::<PlacedBlocks>, decode: decode::<PlacedBlocks> }),
    copy_on_death: false,
    sync: false,
};

/// The world plan, kept with the overworld. Worldgen plans the world only when it generates new
/// terrain, so after a restart the server reads the plan from here instead.
#[derive(Clone, Debug, Default)]
pub struct StoredPlan(pub Option<WorldPlan>);

impl Codec for StoredPlan {
    fn encode(&self, w: &mut Writer) {
        match &self.0 {
            Some(plan) => {
                w.varint(1);
                plan.encode(w);
            }
            None => w.varint(0),
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(StoredPlan(if r.varint()? == 1 { Some(WorldPlan::decode(r)?) } else { None }))
    }
}

pub static REALM: AttachmentType<StoredPlan> = AttachmentType {
    namespace: MOD_ID,
    name: "realm",
    default: StoredPlan::default,
    codec: Some(AttachmentCodec { encode: encode::<StoredPlan>, decode: decode::<StoredPlan> }),
    copy_on_death: false,
    sync: false,
};

/// Who an `rpg:npc` entity is, and how it looks (synced, so clients can draw it).
#[derive(Clone, Copy, Debug, Default)]
pub struct StoredNpc {
    pub id: Option<NpcId>,
    pub look: Option<crate::rpg::npc::look::Look>,
}

impl Codec for StoredNpc {
    fn encode(&self, w: &mut Writer) {
        self.id.encode(w);
        self.look.encode(w);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let id = Option::<NpcId>::decode(r)?;
        // Saves from before looks have nothing after the id.
        let look = if r.is_empty() { None } else { Option::decode(r)? };
        Ok(StoredNpc { id, look })
    }
}

pub static NPC: AttachmentType<StoredNpc> = AttachmentType {
    namespace: MOD_ID,
    name: "npc",
    default: StoredNpc::default,
    codec: Some(AttachmentCodec { encode: encode::<StoredNpc>, decode: decode::<StoredNpc> }),
    copy_on_death: false,
    sync: true,
};

/// The residents that have been spawned (alive somewhere, loaded or not), so each exists once.
/// One dies: they leave the set, and move back in later.
#[derive(Clone, Debug, Default)]
pub struct Population(pub BTreeSet<NpcId>);

impl Codec for Population {
    fn encode(&self, w: &mut Writer) {
        w.varint(self.0.len() as u64);
        for id in &self.0 {
            id.encode(w);
        }
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        let n = r.varint()?;
        let mut set = BTreeSet::new();
        for _ in 0..n {
            set.insert(NpcId::decode(r)?);
        }
        Ok(Population(set))
    }
}

pub static POPULATION: AttachmentType<Population> = AttachmentType {
    namespace: MOD_ID,
    name: "population",
    default: Population::default,
    codec: Some(AttachmentCodec { encode: encode::<Population>, decode: decode::<Population> }),
    copy_on_death: false,
    sync: false,
};

/// The chunk holding a block position.
pub fn chunk_of(pos: [i32; 3]) -> [i32; 2] {
    [pos[0].div_euclid(16), pos[2].div_euclid(16)]
}

/// Delves whose boss has fallen, and the day it fell (they fill up again after a few days).
#[derive(Clone, Debug, Default)]
pub struct Cleared(pub std::collections::BTreeMap<u16, u32>);

impl Codec for Cleared {
    fn encode(&self, w: &mut Writer) {
        self.0.encode(w);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(Cleared(std::collections::BTreeMap::decode(r)?))
    }
}

pub static DELVES: AttachmentType<Cleared> = AttachmentType {
    namespace: MOD_ID,
    name: "delves",
    default: Cleared::default,
    codec: Some(AttachmentCodec { encode: encode::<Cleared>, decode: decode::<Cleared> }),
    copy_on_death: false,
    sync: false,
};

/// The world's artifacts: which were found, and who bears them.
#[derive(Clone, Debug, Default)]
pub struct StoredLedger(pub crate::rpg::artifacts::Ledger);

impl Codec for StoredLedger {
    fn encode(&self, w: &mut Writer) {
        self.0.encode(w);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(StoredLedger(crate::rpg::artifacts::Ledger::decode(r)?))
    }
}

pub static ARTIFACTS: AttachmentType<StoredLedger> = AttachmentType {
    namespace: MOD_ID,
    name: "artifacts",
    default: StoredLedger::default,
    codec: Some(AttachmentCodec { encode: encode::<StoredLedger>, decode: decode::<StoredLedger> }),
    copy_on_death: false,
    sync: false,
};

/// The delve a boss guards (on the boss's entity).
#[derive(Clone, Copy, Debug, Default)]
pub struct StoredBoss(pub Option<u16>);

impl Codec for StoredBoss {
    fn encode(&self, w: &mut Writer) {
        self.0.encode(w);
    }
    fn decode(r: &mut Reader<'_>) -> DecodeResult<Self> {
        Ok(StoredBoss(Option::<u16>::decode(r)?))
    }
}

pub static BOSS: AttachmentType<StoredBoss> = AttachmentType {
    namespace: MOD_ID,
    name: "boss",
    default: StoredBoss::default,
    codec: Some(AttachmentCodec { encode: encode::<StoredBoss>, decode: decode::<StoredBoss> }),
    copy_on_death: false,
    sync: false,
};
