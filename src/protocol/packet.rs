use super::ack::AckPacket;
use super::auth::AuthChallengePacket;
use super::data_chunk::DataChunkPacket;
use super::header::CommandType;
use super::mixer::MixerControlPacket;
use super::project_open::ProjectOpenPacket;
use crate::error::{FairlightError, Result};

/// All known packet types, plus a catch-all for future/unknown commands.
#[derive(Debug)]
pub enum Packet {
    Ack(AckPacket),
    MixerControl(MixerControlPacket),
    ProjectOpen(ProjectOpenPacket),
    AuthChallenge(AuthChallengePacket),
    DataChunk(DataChunkPacket),
    Unknown { command: u8, data: Vec<u8> },
}

impl Packet {
    /// Decode a complete framed packet from a byte slice.
    /// The caller must ensure `buf` contains exactly one full packet.
    pub fn decode(buf: &[u8]) -> Result<Self> {
        if buf.len() < 8 {
            return Err(FairlightError::Protocol(
                "packet too short to decode".into(),
            ));
        }

        // Peek at command byte without full header validation
        let command_byte = buf[6];

        match CommandType::try_from(command_byte) {
            Ok(CommandType::Ack) => Ok(Packet::Ack(AckPacket::decode(buf)?)),
            Ok(CommandType::MixerControl) => {
                Ok(Packet::MixerControl(MixerControlPacket::decode(buf)?))
            }
            Ok(CommandType::ProjectOpen) => {
                Ok(Packet::ProjectOpen(ProjectOpenPacket::decode(buf)?))
            }
            Ok(CommandType::AuthChallenge) => {
                Ok(Packet::AuthChallenge(AuthChallengePacket::decode(buf)?))
            }
            Ok(CommandType::DataChunk) => Ok(Packet::DataChunk(DataChunkPacket::decode(buf)?)),
            Err(_) => Ok(Packet::Unknown {
                command: command_byte,
                data: buf.to_vec(),
            }),
        }
    }
}
