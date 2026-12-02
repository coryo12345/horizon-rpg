//! Client ↔ server messages. The bytes are the core's `rpg::net` encoding; this module only
//! carries them on registered payload channels and hands requests to the systems.
use super::log::rpg_warn;
use crate::rpg::net::{PROTOCOL, Request};
use crate::rpg::util::codec::Codec;
use crate::rpg::economy::shop::ShopView;
use crate::rpg::npc::dialogue::DialogueView;
use mod_api::{
    ClientHost, HandlerThread, IPayloadContext, PayloadCodec, PayloadDecodeError, PayloadId, PayloadReader,
    PayloadWriter, PlayerRef, Registrar, ServerHost, ToClient, ToServer, payload_schema_leaf,
};
use std::sync::OnceLock;

/// The largest message body we send or accept.
const MAX_BYTES: usize = 256 * 1024;

/// One encoded core message.
pub struct Packet(pub Vec<u8>);

impl PayloadCodec for Packet {
    fn encode(&self, out: &mut PayloadWriter) {
        out.bytes(&self.0, MAX_BYTES);
    }
    fn decode(input: &mut PayloadReader<'_>) -> Result<Self, PayloadDecodeError> {
        Ok(Packet(input.bytes(MAX_BYTES)?.to_vec()))
    }
    fn schema(_: &mut Vec<std::any::TypeId>) -> u64 {
        payload_schema_leaf("rpg:packet")
    }
}

static TO_SERVER: OnceLock<ToServer<Packet>> = OnceLock::new();
static DIALOGUE: OnceLock<ToClient<Packet>> = OnceLock::new();
static SHOP: OnceLock<ToClient<Packet>> = OnceLock::new();
static ATLAS: OnceLock<ToClient<Packet>> = OnceLock::new();

pub fn register(registrar: &mut dyn Registrar) {
    let mut payloads = registrar.payload_handlers();
    let base = payloads.registrar(PROTOCOL);
    let mut view = base.executes_on(HandlerThread::Main);
    let token = view.play_to_server_typed::<Packet>(PayloadId("rpg:request".into()), handle_request);
    let _ = TO_SERVER.set(token);
    let token = view.play_to_client_typed::<Packet>(PayloadId("rpg:dialogue".into()), handle_dialogue);
    let _ = DIALOGUE.set(token);
    let token = view.play_to_client_typed::<Packet>(PayloadId("rpg:shop".into()), handle_shop);
    let _ = SHOP.set(token);
    let token = view.play_to_client_typed::<Packet>(PayloadId("rpg:atlas".into()), handle_atlas);
    let _ = ATLAS.set(token);
}

/// The realm's map arrives on the client.
fn handle_atlas(packet: Packet, _cx: &mut dyn IPayloadContext) -> Result<(), String> {
    match crate::rpg::world::atlas::Atlas::from_bytes(&packet.0) {
        Ok(a) => super::client::atlas::receive(a),
        Err(e) => rpg_warn!("ignoring malformed map: {e}"),
    }
    Ok(())
}

/// Sends the realm's map to a player.
pub fn send_atlas(host: &mut dyn ServerHost, player: PlayerRef, atlas: &crate::rpg::world::atlas::Atlas) -> bool {
    let Some(token) = ATLAS.get() else { return false };
    match token.send(host, player, &Packet(atlas.to_bytes())) {
        Ok(_) => true,
        Err(e) => {
            rpg_warn!("could not send the map: {e:?}");
            false
        }
    }
}

/// A trader's shop arrives on the client (empty: close it).
fn handle_shop(packet: Packet, _cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let mut s = super::client::state::lock();
    if packet.0.is_empty() {
        s.shop = None;
        s.close_requested = true;
        return Ok(());
    }
    match ShopView::from_bytes(&packet.0) {
        Ok(view) => {
            s.dialogue = None;
            s.shop = Some(view);
            s.open_shop_requested = true;
        }
        Err(e) => rpg_warn!("ignoring malformed shop: {e}"),
    }
    Ok(())
}

/// Sends a shop to a player (`None` closes it).
pub fn send_shop(host: &mut dyn ServerHost, player: PlayerRef, view: Option<&ShopView>) {
    let Some(token) = SHOP.get() else { return };
    let body = view.map_or_else(Vec::new, |v| v.to_bytes());
    if let Err(e) = token.send(host, player, &Packet(body)) {
        rpg_warn!("could not send shop: {e:?}");
    }
}

/// A conversation page arrives on the client: show it.
fn handle_dialogue(packet: Packet, _cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let mut s = super::client::state::lock();
    if packet.0.is_empty() {
        // The conversation ended (the NPC left, or said farewell).
        s.dialogue = None;
        s.close_requested = true;
        return Ok(());
    }
    match DialogueView::from_bytes(&packet.0) {
        Ok(view) => {
            s.dialogue = Some(view);
            s.open_requested = true;
        }
        Err(e) => rpg_warn!("ignoring malformed dialogue: {e}"),
    }
    Ok(())
}

/// Sends a conversation page to a player (`None` closes it).
pub fn send_dialogue(host: &mut dyn ServerHost, player: PlayerRef, view: Option<&DialogueView>) {
    let Some(token) = DIALOGUE.get() else { return };
    let body = view.map_or_else(Vec::new, |v| v.to_bytes());
    if let Err(e) = token.send(host, player, &Packet(body)) {
        rpg_warn!("could not send dialogue: {e:?}");
    }
}

/// A client's request arrives on the server thread.
fn handle_request(packet: Packet, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let request = match Request::from_bytes(&packet.0) {
        Ok(r) => r,
        Err(e) => {
            // A modified or mismatched client; ignore rather than kick.
            rpg_warn!("ignoring malformed request: {e}");
            return Ok(());
        }
    };
    let player = cx.player().map_err(|e| format!("{e:?}"))?;
    let host = cx.server_host().map_err(|e| format!("{e:?}"))?;
    match request {
        Request::Dialogue { entity, choice } => super::npc::on_dialogue(host, player, entity, choice),
        Request::AbandonQuest { index } => super::quests::abandon(host, player, index as usize),
        Request::PinQuest { index } => super::quests::pin(player, index as usize),
        Request::Buy { entity, line } => super::shops::buy(host, player, entity, line as usize),
        Request::Sell { entity, item, all } => super::shops::sell(host, player, entity, &item, all),
        Request::CallArtifacts => super::artifacts::call_home(host, player),
        other => super::abilities::on_request(host, player, other),
    }
    Ok(())
}

/// Sends a request from the client to the server.
pub fn send(host: &mut dyn ClientHost, request: &Request) {
    let Some(token) = TO_SERVER.get() else { return };
    if let Err(e) = token.send(host, &Packet(request.to_bytes())) {
        rpg_warn!("could not send request: {e:?}");
    }
}
