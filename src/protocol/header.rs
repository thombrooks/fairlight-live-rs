use super::constants::{MAGIC, MAGIC_BYTES};
use crate::error::{FairlightError, Result};

/// Command type byte (offset 0x06 in packet header)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CommandType {
    Ack = 0x01,
    MixerControl = 0x02,
    ProjectOpen = 0x05,
    AuthChallenge = 0x06,
    DataChunk = 0x07,
}

impl TryFrom<u8> for CommandType {
    type Error = FairlightError;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            0x01 => Ok(CommandType::Ack),
            0x02 => Ok(CommandType::MixerControl),
            0x05 => Ok(CommandType::ProjectOpen),
            0x06 => Ok(CommandType::AuthChallenge),
            0x07 => Ok(CommandType::DataChunk),
            other => Err(FairlightError::InvalidCommand(other)),
        }
    }
}

/// Common 8-byte packet header
///
/// Layout (all little-endian):
/// ```text
/// [0x00] 4B  magic: 0x55667788
/// [0x04] 2B  total packet length (including magic)
/// [0x06] 1B  command type
/// [0x07] 1B  sequence number / flags
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketHeader {
    /// Total packet length including the 4-byte magic prefix
    pub length: u16,
    /// Command type
    pub command: CommandType,
    /// Sequence number or flags byte
    pub seq_flags: u8,
}

impl PacketHeader {
    /// Decode a header from an 8-byte slice.
    /// The first 4 bytes must be the magic number.
    pub fn decode(buf: &[u8]) -> Result<Self> {
        assert!(buf.len() >= 8, "buf must be at least 8 bytes");

        let magic = u32::from_be_bytes(buf[0..4].try_into().unwrap());
        if magic != MAGIC {
            return Err(FairlightError::InvalidMagic(magic));
        }

        let length = u16::from_le_bytes(buf[4..6].try_into().unwrap());
        let command = CommandType::try_from(buf[6])?;
        let seq_flags = buf[7];

        Ok(PacketHeader {
            length,
            command,
            seq_flags,
        })
    }

    /// Encode header into an 8-byte array.
    pub fn encode(&self) -> [u8; 8] {
        let mut out = [0u8; 8];
        out[0..4].copy_from_slice(&MAGIC_BYTES);
        out[4..6].copy_from_slice(&self.length.to_le_bytes());
        out[6] = self.command as u8;
        out[7] = self.seq_flags;
        out
    }
}
