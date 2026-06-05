use super::constants::MAGIC_BYTES;
use super::header::{CommandType, PacketHeader};
use crate::error::{FairlightError, Result};
use bytes::{Buf, BufMut, BytesMut};

const AUTH_PAYLOAD_SIZE: usize = 772;
const AUTH_PACKET_SIZE: usize = 8 + AUTH_PAYLOAD_SIZE;
const AUTH_TOKEN_SIZE: usize = 64;
const AUTH_CHALLENGE_ROLE: u32 = 1;
const AUTH_RESPONSE_ROLE: u32 = 2;
const AUTH_CONSTANT: [u8; 32] = [
    0x4f, 0xa7, 0x3b, 0xe1, 0x9c, 0x52, 0xd8, 0x6f, 0x1a, 0xc4, 0x77, 0x2e, 0xb5, 0x08, 0x63, 0xf9,
    0x84, 0x3d, 0xae, 0x50, 0xc1, 0x7b, 0x26, 0xee, 0x49, 0x95, 0x0d, 0xf2, 0x68, 0xba, 0x34, 0x57,
];

/// Fairlight Live beta authentication packet (`0x06`).
///
/// Newer Fairlight Live betas send this before `PROJECT_OPEN`. The server
/// sends role=1 plus a 64-character hex challenge; the client answers with
/// role=2 plus a derived 64-character hex response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthChallengePacket {
    pub seq_flags: u8,
    pub role: u32,
    pub token: String,
}

impl AuthChallengePacket {
    pub fn decode(buf: &[u8]) -> Result<Self> {
        if buf.len() < AUTH_PACKET_SIZE {
            return Err(FairlightError::Protocol(format!(
                "AUTH packet too short: {} bytes",
                buf.len()
            )));
        }
        let header = PacketHeader::decode(&buf[0..8])?;
        let mut payload = &buf[8..];
        let role = payload.get_u32_le();
        let token_bytes = &payload[..AUTH_TOKEN_SIZE];
        let token = std::str::from_utf8(token_bytes)
            .map_err(|e| FairlightError::Protocol(format!("AUTH token is not ASCII/UTF-8: {e}")))?
            .to_owned();

        Ok(AuthChallengePacket {
            seq_flags: header.seq_flags,
            role,
            token,
        })
    }

    pub fn response_for(&self) -> Result<Self> {
        if self.role != AUTH_CHALLENGE_ROLE {
            return Err(FairlightError::Protocol(format!(
                "expected Fairlight auth challenge role=1, got role={}",
                self.role
            )));
        }
        Ok(AuthChallengePacket {
            seq_flags: 0,
            role: AUTH_RESPONSE_ROLE,
            token: compute_auth_response(&self.token)?,
        })
    }

    pub fn encode(&self) -> BytesMut {
        let mut buf = BytesMut::with_capacity(AUTH_PACKET_SIZE);
        buf.put_slice(&MAGIC_BYTES);
        buf.put_u16_le(AUTH_PACKET_SIZE as u16);
        buf.put_u8(CommandType::AuthChallenge as u8);
        buf.put_u8(self.seq_flags);
        buf.put_u32_le(self.role);
        buf.put_slice(self.token.as_bytes());
        buf.resize(AUTH_PACKET_SIZE, 0);
        buf
    }
}

pub fn compute_auth_response(challenge: &str) -> Result<String> {
    let challenge = challenge.trim();
    if challenge.len() != AUTH_TOKEN_SIZE {
        return Err(FairlightError::Protocol(
            "Fairlight auth challenge must be 64 hex characters".into(),
        ));
    }

    let mut bytes = [0u8; 32];
    for i in 0..32 {
        let hex = &challenge[i * 2..i * 2 + 2];
        bytes[i] = u8::from_str_radix(hex, 16).map_err(|e| {
            FairlightError::Protocol(format!("Fairlight auth challenge is not valid hex: {e}"))
        })?;
        bytes[i] ^= AUTH_CONSTANT[i];
    }

    for _ in 0..64 {
        for i in 0..32 {
            let mixed = ((bytes[i] ^ bytes[(i + 13) & 31]) as u16) + bytes[(i + 7) & 31] as u16;
            let rotated = ((mixed >> 5) & 0x07) | ((mixed << 3) & 0xffff);
            bytes[i] = (rotated & 0xff) as u8;
        }
    }

    let mut out = String::with_capacity(AUTH_TOKEN_SIZE);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_response_matches_captured_pairs() {
        let captures = [
            (
                "9f0622813da6eace51ed5fb0917e3308b9fd596f817b9e9d85de0b09a224d658",
                "8c09ea64941ca6ae01cb699680dcad3062691d6bc06589d988907719b72f451a",
            ),
            (
                "ca68b59305e34ac8db9bdb6fb7cc4a8b4c75092a079a443782e1754c6f3d2861",
                "e1fbf87de32cd2021d7a3ad506eaec2a983700970924ff70a65358a826e0d150",
            ),
            (
                "88beddb4ed2b419a9ab626430244e0279705ba9c9f59ecd9dcce7fd23b720feb",
                "1079b02665d06b65a00e4ea4b6b58b5ed42f57b869daa03fb5bde38ea9feb52c",
            ),
        ];

        for (challenge, response) in captures {
            assert_eq!(compute_auth_response(challenge).unwrap(), response);
        }
    }

    #[test]
    fn auth_response_packet_has_expected_wire_shape() {
        let packet = AuthChallengePacket {
            seq_flags: 0,
            role: AUTH_CHALLENGE_ROLE,
            token: "9f0622813da6eace51ed5fb0917e3308b9fd596f817b9e9d85de0b09a224d658".to_string(),
        };
        let response = packet.response_for().unwrap();
        let encoded = response.encode();

        assert_eq!(encoded.len(), AUTH_PACKET_SIZE);
        assert_eq!(&encoded[0..4], &MAGIC_BYTES);
        assert_eq!(u16::from_le_bytes(encoded[4..6].try_into().unwrap()), 780);
        assert_eq!(encoded[6], CommandType::AuthChallenge as u8);
        assert_eq!(
            u32::from_le_bytes(encoded[8..12].try_into().unwrap()),
            AUTH_RESPONSE_ROLE
        );
        assert_eq!(
            &encoded[12..76],
            b"8c09ea64941ca6ae01cb699680dcad3062691d6bc06589d988907719b72f451a"
        );
        assert!(encoded[76..].iter().all(|byte| *byte == 0));
    }
}
