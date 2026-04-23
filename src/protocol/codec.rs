use bytes::{Buf, BytesMut};
use tokio_util::codec::{Decoder, Encoder};

use crate::error::{FairlightError, Result};
use super::constants::MAGIC;
use super::packet::Packet;

const MAGIC_BYTES: [u8; 4] = MAGIC.to_le_bytes();

/// Tokio codec for framing Fairlight Live packets.
///
/// Each packet starts with `55 66 77 88` (MAGIC, LE) followed by a 2-byte
/// little-endian total length field.  The decoder buffers incoming bytes,
/// searches for the magic, reads the length, and yields complete frames.
pub struct FairlightCodec;

impl Decoder for FairlightCodec {
    type Item = Packet;
    type Error = FairlightError;

    fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Self::Item>> {
        loop {
            // Need at least 6 bytes to read magic (4) + length (2)
            if src.len() < 6 {
                return Ok(None);
            }

            // Search for magic number
            let magic_pos = find_magic(src);
            match magic_pos {
                None => {
                    // No magic found; discard all but the last 3 bytes
                    // (they might be the start of a magic number split across reads)
                    let keep = src.len().saturating_sub(3);
                    src.advance(keep);
                    return Ok(None);
                }
                Some(pos) if pos > 0 => {
                    // Discard bytes before the magic
                    src.advance(pos);
                    continue;
                }
                Some(_) => {}
            }

            // Now src starts at the magic.  Read the length field.
            if src.len() < 6 {
                return Ok(None);
            }

            let length = u16::from_le_bytes([src[4], src[5]]) as usize;
            if length < 8 {
                // Corrupt frame; skip past this magic and retry
                src.advance(4);
                continue;
            }

            // Wait for the full frame
            if src.len() < length {
                src.reserve(length - src.len());
                return Ok(None);
            }

            // Extract the exact frame
            let frame = src[..length].to_vec();
            src.advance(length);

            return Ok(Some(Packet::decode(&frame)?));
        }
    }
}

/// Encoder: raw bytes passthrough.  Callers pre-encode packets into `BytesMut`.
impl Encoder<BytesMut> for FairlightCodec {
    type Error = FairlightError;

    fn encode(&mut self, item: BytesMut, dst: &mut BytesMut) -> Result<()> {
        dst.extend_from_slice(&item);
        Ok(())
    }
}

/// Find the offset of the first occurrence of MAGIC_BYTES in `buf`.
fn find_magic(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == MAGIC_BYTES)
}
