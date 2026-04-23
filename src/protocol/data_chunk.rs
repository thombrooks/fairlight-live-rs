use bytes::{Buf, BufMut, BytesMut};
use crate::error::{FairlightError, Result};
use super::constants::{CHUNK_PACKET_SIZE, CHUNK_PAYLOAD_SIZE, MAGIC};
use super::header::PacketHeader;

/// DATA_CHUNK packet (16,016 bytes fixed).
///
/// Carries 16,000 bytes of SQLite database payload per packet.
///
/// Wire layout (offsets from packet start):
/// ```text
/// [0x00] 4B   magic
/// [0x04] 2B   length (= 0x3E90 = 16,016)
/// [0x06] 1B   command (0x07)
/// [0x07] 1B   sequence number (1-based, wraps at 0xFF)
/// [0x08] 2B   payload_size (= 0x3E80 = 16,000)
/// [0x0A] 2B   flags (0x0000)
/// [0x0C] 4B   chunk_index (0-based global counter, LE uint32)
/// [0x10] 16,000B  raw SQLite data
/// ```
#[derive(Debug, Clone)]
pub struct DataChunkPacket {
    /// 1-based sequence number from header seq_flags byte
    pub seq: u8,
    /// Payload data size (typically 16,000)
    pub payload_size: u16,
    /// Global chunk index (persists across sessions)
    pub chunk_index: u32,
    /// Raw SQLite database bytes
    pub data: Vec<u8>,
}

impl DataChunkPacket {
    /// Decode from a raw packet buffer (must be at least CHUNK_PACKET_SIZE bytes).
    pub fn decode(buf: &[u8]) -> Result<Self> {
        if buf.len() < CHUNK_PACKET_SIZE {
            return Err(FairlightError::Protocol(format!(
                "DATA_CHUNK packet too short: {} bytes",
                buf.len()
            )));
        }
        let header = PacketHeader::decode(&buf[0..8])?;
        let mut meta = &buf[8..16];
        let payload_size = meta.get_u16_le();
        let _flags = meta.get_u16_le();
        let chunk_index = meta.get_u32_le();

        let data = buf[16..16 + payload_size as usize].to_vec();

        Ok(DataChunkPacket {
            seq: header.seq_flags,
            payload_size,
            chunk_index,
            data,
        })
    }

    /// Encode into bytes (for testing / server-side simulation).
    pub fn encode(&self) -> BytesMut {
        let total = CHUNK_PACKET_SIZE;
        let mut buf = BytesMut::with_capacity(total);
        buf.put_slice(&MAGIC.to_le_bytes());
        buf.put_u16_le(total as u16);
        buf.put_u8(0x07); // DataChunk
        buf.put_u8(self.seq);
        buf.put_u16_le(CHUNK_PAYLOAD_SIZE as u16);
        buf.put_u16_le(0x0000); // flags
        buf.put_u32_le(self.chunk_index);
        buf.put_slice(&self.data);
        // Pad if data is shorter than CHUNK_PAYLOAD_SIZE
        if self.data.len() < CHUNK_PAYLOAD_SIZE {
            buf.put_bytes(0, CHUNK_PAYLOAD_SIZE - self.data.len());
        }
        buf
    }
}
