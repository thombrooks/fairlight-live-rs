use std::net::SocketAddr;

use bytes::BytesMut;
use futures::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_util::codec::Framed;
use tracing::{debug, info, warn};

use crate::error::{FairlightError, Result};
use crate::mixer::MixerState;
use crate::protocol::{
    ack::AckPacket,
    auth::AuthChallengePacket,
    codec::FairlightCodec,
    mixer::{MixerControlPacket, MixerEntry, ObjectType, ParameterId},
    packet::Packet,
    project_open::ProjectOpenPacket,
};

/// High-level async TCP client for Fairlight Live.
///
/// # Connection lifecycle
///
/// 1. TCP connect
/// 2. Receive `PROJECT_OPEN` — learn session ID and total DB size
/// 3. Receive `DATA_CHUNK` packets — reassemble SQLite DB (optional)
/// 4. Send `ACK {3,3,session_id}` on completion
/// 5. Receive server `ACK seq=total+1` confirming transfer complete
/// 6. Send initial mixer state sync (78-entry `MIXER_CONTROL` packets)
/// 7. Normal operation: send `MIXER_CONTROL` packets on demand
pub struct FairlightClient {
    framed: Framed<TcpStream, FairlightCodec>,
    session_id: u32,
    mixer_state: MixerState,
    /// Reassembled SQLite database bytes, available after `connect_and_sync`
    pub db_bytes: Option<Vec<u8>>,
    project_open: Option<ProjectOpenPacket>,
}

impl FairlightClient {
    /// Connect to a Fairlight Live server and perform the full handshake:
    /// receive PROJECT_OPEN, receive all DATA_CHUNKs, send ACKs, then wait
    /// for the server's transfer-complete notification.
    pub async fn connect(addr: impl Into<SocketAddr>) -> Result<Self> {
        let stream = TcpStream::connect(addr.into()).await?;
        info!("connected to Fairlight Live server");
        let framed = Framed::new(stream, FairlightCodec);

        let mut client = FairlightClient {
            framed,
            session_id: 0,
            mixer_state: MixerState::new(),
            db_bytes: None,
            project_open: None,
        };

        client.perform_handshake().await?;
        Ok(client)
    }

    /// Connect to `host:port`.
    pub async fn connect_str(host: &str, port: u16) -> Result<Self> {
        let addr: SocketAddr = format!("{host}:{port}")
            .parse()
            .map_err(|e| FairlightError::Protocol(format!("invalid address: {e}")))?;
        Self::connect(addr).await
    }

    async fn perform_handshake(&mut self) -> Result<()> {
        // 1. Receive PROJECT_OPEN
        let project_open = self.expect_project_open().await?;
        self.session_id = project_open.session_id;
        let db_size = project_open.db_size as usize;
        info!(
            session_id = project_open.session_id,
            db_size,
            path = %project_open.file_path,
            "received PROJECT_OPEN"
        );
        self.project_open = Some(project_open);

        // 2. Receive DATA_CHUNK stream; send periodic ACKs
        let total_chunks = db_size.div_ceil(16_000);
        let mut db = Vec::with_capacity(db_size);
        let mut received = 0u32;
        let mut last_ack_at = 0u32;

        loop {
            match self.recv_packet().await? {
                Packet::DataChunk(chunk) => {
                    debug!(
                        seq = chunk.seq,
                        chunk_index = chunk.chunk_index,
                        "DATA_CHUNK"
                    );
                    db.extend_from_slice(&chunk.data[..chunk.payload_size as usize]);
                    received += 1;

                    // Send ACK every ~10 chunks during transfer
                    if received - last_ack_at >= 10 {
                        self.send_ack(AckPacket::transferring(self.session_id))
                            .await?;
                        last_ack_at = received;
                    }

                    if received as usize >= total_chunks {
                        break;
                    }
                }
                Packet::Ack(ack) => {
                    debug!(?ack, "unexpected ACK during data transfer, ignoring");
                }
                other => {
                    warn!(?other, "unexpected packet during data transfer");
                }
            }
        }

        self.db_bytes = Some(db);
        info!(chunks = received, "DB transfer complete");

        // 3. Send transfer-complete ACK
        self.send_ack(AckPacket::complete(self.session_id)).await?;

        // 4. Wait for server's transfer-complete notification
        loop {
            match self.recv_packet().await? {
                Packet::Ack(ack) => {
                    debug!(?ack, "received server ACK");
                    // seq = total_chunks + 1 signals completion
                    if ack.seq_flags as usize > total_chunks {
                        info!("server confirmed transfer complete");
                        break;
                    }
                }
                Packet::MixerControl(ctrl) => {
                    // Initial state sync packets arrive here
                    debug!(entries = ctrl.entries.len(), "initial mixer sync");
                    self.mixer_state.apply_all(&ctrl.entries);
                }
                other => {
                    debug!(?other, "packet during post-transfer phase");
                    // Could be more mixer sync packets; keep reading until quiet
                    let _ = other;
                    break;
                }
            }
        }

        // Drain any remaining initial sync mixer packets (non-blocking best-effort)
        // We break after the first non-mixer, non-ACK to avoid blocking forever
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Low-level receive / send
    // -------------------------------------------------------------------------

    /// Receive the next packet from the wire.
    pub async fn recv_packet(&mut self) -> Result<Packet> {
        match self.framed.next().await {
            Some(Ok(pkt)) => Ok(pkt),
            Some(Err(e)) => Err(e),
            None => Err(FairlightError::ConnectionClosed),
        }
    }

    /// Send a raw `BytesMut` buffer.
    pub async fn send_raw(&mut self, buf: BytesMut) -> Result<()> {
        self.framed.send(buf).await
    }

    /// Send an ACK packet.
    pub async fn send_ack(&mut self, ack: AckPacket) -> Result<()> {
        self.send_raw(ack.encode()).await
    }

    /// Answer a Fairlight Live beta auth challenge.
    pub async fn send_auth_response(&mut self, challenge: &AuthChallengePacket) -> Result<()> {
        let response = challenge.response_for()?;
        debug!("sending Fairlight Live auth response");
        self.send_raw(response.encode()).await
    }

    /// Send a `MixerControlPacket`.
    pub async fn send_mixer_control(&mut self, pkt: MixerControlPacket) -> Result<()> {
        debug!(entries = pkt.entries.len(), "sending MIXER_CONTROL");
        self.send_raw(pkt.encode()).await
    }

    // -------------------------------------------------------------------------
    // High-level mixer API
    // -------------------------------------------------------------------------

    /// Return a reference to the current mixer state snapshot.
    pub fn mixer_state(&self) -> &MixerState {
        &self.mixer_state
    }

    /// Return project metadata received during handshake.
    pub fn project_open(&self) -> Option<&ProjectOpenPacket> {
        self.project_open.as_ref()
    }

    /// Set the mute state of a CAM channel (1-based, 1..=4).
    ///
    /// Sends a stereo-pair update (L + R strips simultaneously).
    pub async fn set_mute(&mut self, cam: u8, muted: bool) -> Result<()> {
        let (l, r) = cam_to_strips(cam)?;
        let value = if muted { 1 } else { 0 };
        let entries = vec![
            MixerEntry {
                object_type: ObjectType::InputStrip,
                index: l,
                param_id: ParameterId::Mute,
                value,
            },
            MixerEntry {
                object_type: ObjectType::InputStrip,
                index: r,
                param_id: ParameterId::Mute,
                value,
            },
        ];
        self.mixer_state.strips[l as usize].muted = muted;
        self.mixer_state.strips[r as usize].muted = muted;
        self.send_mixer_control(MixerControlPacket { entries })
            .await
    }

    /// Set the fader level of a CAM channel (1-based, 1..=4).
    ///
    /// `level` must be in the range -1000..=+1000.
    /// Sends a stereo-pair update (L + R strips simultaneously).
    pub async fn set_fader(&mut self, cam: u8, level: i32) -> Result<()> {
        if !(-1000..=1000).contains(&level) {
            return Err(FairlightError::FaderOutOfRange(level));
        }
        let (l, r) = cam_to_strips(cam)?;
        let entries = vec![
            MixerEntry {
                object_type: ObjectType::InputStrip,
                index: l,
                param_id: ParameterId::FaderLevel,
                value: level,
            },
            MixerEntry {
                object_type: ObjectType::InputStrip,
                index: r,
                param_id: ParameterId::FaderLevel,
                value: level,
            },
        ];
        self.mixer_state.strips[l as usize].fader = level;
        self.mixer_state.strips[r as usize].fader = level;
        self.send_mixer_control(MixerControlPacket { entries })
            .await
    }

    /// Set the bus fader level (bus: 1-based, 1..=6).
    pub async fn set_bus_fader(&mut self, bus: u8, level: i32) -> Result<()> {
        if !(1..=6).contains(&bus) {
            return Err(FairlightError::InvalidBus(bus));
        }
        if !(-1000..=1000).contains(&level) {
            return Err(FairlightError::FaderOutOfRange(level));
        }
        let idx = bus as u16; // 1-based in protocol
        let entries = vec![MixerEntry {
            object_type: ObjectType::OutputBus,
            index: idx,
            param_id: ParameterId::BusFader,
            value: level,
        }];
        self.mixer_state.buses[(bus - 1) as usize].fader = level;
        self.send_mixer_control(MixerControlPacket { entries })
            .await
    }

    /// Send an arbitrary mixer entry directly.
    pub async fn send_raw_entry(&mut self, entry: MixerEntry) -> Result<()> {
        self.send_mixer_control(MixerControlPacket {
            entries: vec![entry],
        })
        .await
    }

    // -------------------------------------------------------------------------
    // Helpers
    // -------------------------------------------------------------------------

    async fn expect_project_open(&mut self) -> Result<ProjectOpenPacket> {
        loop {
            match self.recv_packet().await? {
                Packet::ProjectOpen(p) => return Ok(p),
                Packet::AuthChallenge(challenge) => {
                    debug!("received Fairlight Live auth challenge");
                    self.send_auth_response(&challenge).await?;
                }
                other => {
                    warn!(
                        ?other,
                        "expected PROJECT_OPEN, got something else, skipping"
                    );
                }
            }
        }
    }
}

/// Convert a 1-based CAM number to the (L, R) strip index pair.
pub fn cam_to_strips(cam: u8) -> Result<(u16, u16)> {
    if !(1..=4).contains(&cam) {
        return Err(FairlightError::InvalidCam(cam));
    }
    let base = (cam as u16 - 1) * 2;
    Ok((base, base + 1))
}
