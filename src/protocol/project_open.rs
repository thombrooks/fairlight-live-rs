use super::constants::{MAGIC_BYTES, PROJECT_OPEN_PACKET_SIZE};
use super::header::PacketHeader;
use crate::error::{FairlightError, Result};
use bytes::{Buf, BufMut, BytesMut};

/// PROJECT_OPEN packet (~532 bytes).
///
/// Sent from server to client at connection start.
///
/// Wire layout (offsets from packet start):
/// ```text
/// [0x00] 4B  magic
/// [0x04] 2B  length (= 0x0214 = 532)
/// [0x06] 1B  command (0x05)
/// [0x07] 1B  flags (0x00)
/// [0x08] 4B  session_id — increments on each connection
/// [0x0C] 4B  db_size    — total SQLite database size in bytes
/// [0x10] 4B  reserved   (0x00000000)
/// [0x14] variable  NULL-terminated UTF-8 file path, zero-padded to end of packet
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectOpenPacket {
    pub session_id: u32,
    pub db_size: u32,
    pub file_path: String,
}

impl ProjectOpenPacket {
    /// Decode from a raw packet buffer (must be at least PROJECT_OPEN_PACKET_SIZE bytes).
    pub fn decode(buf: &[u8]) -> Result<Self> {
        if buf.len() < PROJECT_OPEN_PACKET_SIZE {
            return Err(FairlightError::Protocol(format!(
                "PROJECT_OPEN packet too short: {} bytes",
                buf.len()
            )));
        }
        let _header = PacketHeader::decode(&buf[0..8])?;
        let mut payload = &buf[8..];
        let session_id = payload.get_u32_le();
        let db_size = payload.get_u32_le();
        let _reserved = payload.get_u32_le();

        // Remaining bytes up to the end of the packet are the NULL-terminated path
        let path_bytes = &buf[0x14..PROJECT_OPEN_PACKET_SIZE];
        let null_pos = path_bytes
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(path_bytes.len());
        let file_path = String::from_utf8_lossy(&path_bytes[..null_pos]).into_owned();

        Ok(ProjectOpenPacket {
            session_id,
            db_size,
            file_path,
        })
    }

    /// Encode into bytes (for testing / server-side simulation).
    pub fn encode(&self) -> BytesMut {
        let mut buf = BytesMut::with_capacity(PROJECT_OPEN_PACKET_SIZE);
        buf.put_slice(&MAGIC_BYTES);
        buf.put_u16_le(PROJECT_OPEN_PACKET_SIZE as u16);
        buf.put_u8(0x05); // ProjectOpen
        buf.put_u8(0x00);
        buf.put_u32_le(self.session_id);
        buf.put_u32_le(self.db_size);
        buf.put_u32_le(0x00000000); // reserved

        let path_bytes = self.file_path.as_bytes();
        let write_len = path_bytes.len().min(PROJECT_OPEN_PACKET_SIZE - 0x14 - 1);
        buf.put_slice(&path_bytes[..write_len]);
        // Zero-pad to fill the remainder of the packet
        let pad = PROJECT_OPEN_PACKET_SIZE - buf.len();
        buf.put_bytes(0, pad);
        buf
    }
}
