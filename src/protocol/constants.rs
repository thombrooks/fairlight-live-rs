/// Packet boundary magic number as seen on the wire: 55 66 77 88
///
/// The four bytes appear in this exact order regardless of host endianness.
/// Use `MAGIC_BYTES` for direct byte operations; `MAGIC` is provided for
/// human-readable comparisons only (interpreted as big-endian / network byte
/// order so the value matches the visual wire representation).
pub const MAGIC: u32 = 0x55667788;

/// The four magic bytes as they appear on the wire (55 66 77 88).
pub const MAGIC_BYTES: [u8; 4] = MAGIC.to_be_bytes();

/// Default TCP port used by Fairlight Live
pub const DEFAULT_PORT: u16 = 23461;

/// Size of the common 8-byte packet header (magic + length + command + seq/flags)
pub const HEADER_SIZE: usize = 8;

/// Fixed payload size of each DATA_CHUNK packet
pub const CHUNK_PAYLOAD_SIZE: usize = 16_000;

/// Fixed total size of a DATA_CHUNK packet (header 16B + payload 16,000B)
pub const CHUNK_PACKET_SIZE: usize = 16_016;

/// Fixed total size of an ACK packet
pub const ACK_PACKET_SIZE: usize = 20;

/// Total size of a PROJECT_OPEN packet
pub const PROJECT_OPEN_PACKET_SIZE: usize = 532;

/// Size of a single MixerEntry (12 bytes)
pub const MIXER_ENTRY_SIZE: usize = 12;
