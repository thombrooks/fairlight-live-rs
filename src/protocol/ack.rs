use super::constants::{ACK_PACKET_SIZE, MAGIC_BYTES};
use super::header::{CommandType, PacketHeader};
use crate::error::{FairlightError, Result};
use bytes::{Buf, BufMut, BytesMut};

/// ACK / Response packet (20 bytes fixed).
///
/// Used bidirectionally:
/// - Client → Server: periodic acknowledgement during DB transfer
/// - Server → Client: transfer-complete notification
///
/// Wire layout (after magic + length + cmd + seq, offsets from start of packet):
/// ```text
/// [0x08] 4B  param1       — always 3 in client→server direction
/// [0x0C] 4B  param2       — 2=transferring, 3=complete
/// [0x10] 4B  session_id   — echoes PROJECT_OPEN session counter
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AckPacket {
    /// Sequence / flags byte from the header
    pub seq_flags: u8,
    pub param1: u32,
    pub param2: u32,
    pub session_id: u32,
}

impl AckPacket {
    /// Decode from the raw payload slice (full packet bytes, starting at magic).
    pub fn decode(buf: &[u8]) -> Result<Self> {
        if buf.len() < ACK_PACKET_SIZE {
            return Err(FairlightError::Protocol(format!(
                "ACK packet too short: {} bytes",
                buf.len()
            )));
        }
        let header = PacketHeader::decode(&buf[0..8])?;
        let mut payload = &buf[8..];
        let param1 = payload.get_u32_le();
        let param2 = payload.get_u32_le();
        let session_id = payload.get_u32_le();
        Ok(AckPacket {
            seq_flags: header.seq_flags,
            param1,
            param2,
            session_id,
        })
    }

    /// Encode into a BytesMut buffer.
    pub fn encode(&self) -> BytesMut {
        let mut buf = BytesMut::with_capacity(ACK_PACKET_SIZE);
        buf.put_slice(&MAGIC_BYTES);
        buf.put_u16_le(ACK_PACKET_SIZE as u16);
        buf.put_u8(CommandType::Ack as u8);
        buf.put_u8(self.seq_flags);
        buf.put_u32_le(self.param1);
        buf.put_u32_le(self.param2);
        buf.put_u32_le(self.session_id);
        buf
    }

    /// Create a client→server ACK for DB transfer in progress.
    pub fn transferring(session_id: u32) -> Self {
        AckPacket {
            seq_flags: 0x00,
            param1: 3,
            param2: 2,
            session_id,
        }
    }

    /// Create a client→server ACK for DB transfer complete.
    pub fn complete(session_id: u32) -> Self {
        AckPacket {
            seq_flags: 0x00,
            param1: 3,
            param2: 3,
            session_id,
        }
    }
}
