//! Client ↔ server messages. The bytes are the core's `rpg::net` encoding; this module only
//! carries them on registered payload channels and hands requests to the systems.
use super::log::rpg_warn;
use crate::rpg::net::{PROTOCOL, Request};
use crate::rpg::util::codec::Codec;
use mod_api::{
    ClientHost, HandlerThread, IPayloadContext, PayloadCodec, PayloadDecodeError, PayloadId, PayloadReader,
    PayloadWriter, Registrar, ToServer, payload_schema_leaf,
};
use std::sync::OnceLock;

/// The largest message body we send or accept.
const MAX_BYTES: usize = 64 * 1024;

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

pub fn register(registrar: &mut dyn Registrar) {
    let mut payloads = registrar.payload_handlers();
    let base = payloads.registrar(PROTOCOL);
    let mut view = base.executes_on(HandlerThread::Main);
    let token = view.play_to_server_typed::<Packet>(PayloadId("rpg:request".into()), handle_request);
    let _ = TO_SERVER.set(token);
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
    super::abilities::on_request(host, player, request);
    Ok(())
}

/// Sends a request from the client to the server.
pub fn send(host: &mut dyn ClientHost, request: &Request) {
    let Some(token) = TO_SERVER.get() else { return };
    if let Err(e) = token.send(host, &Packet(request.to_bytes())) {
        rpg_warn!("could not send request: {e:?}");
    }
}
