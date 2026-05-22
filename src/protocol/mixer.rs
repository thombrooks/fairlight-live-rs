use super::constants::{MAGIC_BYTES, MIXER_ENTRY_SIZE};
use super::header::{CommandType, PacketHeader};
use crate::error::{FairlightError, Result};
use bytes::{Buf, BufMut, BytesMut};

/// Object type in a MixerEntry
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum ObjectType {
    /// Input strip (CAM channels, basic parameters)
    InputStrip = 0x0000,
    /// Input strip extended (24-strip addressing, param 0x1D etc.)
    InputStripEx = 0x0005,
    /// Output bus
    OutputBus = 0x0007,
    /// Recorder transport / VTR controls
    RecorderTransport = 0x0009,
    /// Live meter telemetry
    MeterTelemetry = 0x000B,
    /// Control room / monitor output
    MonitorOutput = 0x0015,
    /// Unknown / raw value
    Unknown(u16),
}

impl From<u16> for ObjectType {
    fn from(v: u16) -> Self {
        match v {
            0x0000 => ObjectType::InputStrip,
            0x0005 => ObjectType::InputStripEx,
            0x0007 => ObjectType::OutputBus,
            0x0009 => ObjectType::RecorderTransport,
            0x000B => ObjectType::MeterTelemetry,
            0x0015 => ObjectType::MonitorOutput,
            other => ObjectType::Unknown(other),
        }
    }
}

impl From<ObjectType> for u16 {
    fn from(t: ObjectType) -> Self {
        match t {
            ObjectType::RecorderTransport => 0x0009,
            ObjectType::MeterTelemetry => 0x000B,
            ObjectType::MonitorOutput => 0x0015,
            ObjectType::InputStrip => 0x0000,
            ObjectType::InputStripEx => 0x0005,
            ObjectType::OutputBus => 0x0007,
            ObjectType::Unknown(v) => v,
        }
    }
}

/// Known parameter IDs used in mixer control entries
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterId {
    /// Fader level: -1000 (−∞ dB / muted) to 0 (0 dB / unity) to +100 (observed max: +10 dB)
    /// Values appear to be in tenths of dB. Higher values may exist but have not been observed.
    FaderLevel,
    /// Mute: 0 = OFF, 1 = ON
    Mute,
    /// Pan: -1000 (left) to 0 (center) to +1000 (right)
    Pan,
    /// Pan enable: 0 = OFF, 1 = ON
    PanEnable,
    /// Bus fader level
    BusFader,
    /// Bus gain
    BusGain,
    /// Strip enable / disable
    StripEnable,
    /// Bus parameter (purpose TBD)
    BusParam,
    /// Source assignment: token with shape 0x0784TT0f (TT = source index)
    SourceAssignment,
    /// Record arm: 0 = OFF, 1 = ON (isolated WAV file recording)
    RecordArm,
    /// PLR/REC mode: 0 = PLR, 1 = REC
    PlrRecMode,
    /// Solo: 0 = OFF, 1 = ON
    Solo,
    /// Raw / unknown parameter
    Raw(u32),
}

impl From<u32> for ParameterId {
    fn from(v: u32) -> Self {
        match v {
            0x00000001 => ParameterId::FaderLevel,
            0x00000002 => ParameterId::Mute,
            0x00000004 => ParameterId::Pan,
            0x0000000D => ParameterId::PanEnable,
            0x00020005 => ParameterId::BusFader,
            0x0000050D => ParameterId::BusGain,
            0x0000001D => ParameterId::StripEnable,
            0x000004B5 => ParameterId::BusParam,
            0x00000018 => ParameterId::SourceAssignment,
            0x00000208 => ParameterId::RecordArm,
            0x00000243 => ParameterId::PlrRecMode,
            0x00000533 => ParameterId::Solo,
            other => ParameterId::Raw(other),
        }
    }
}

impl From<ParameterId> for u32 {
    fn from(p: ParameterId) -> Self {
        match p {
            ParameterId::FaderLevel => 0x00000001,
            ParameterId::Mute => 0x00000002,
            ParameterId::Pan => 0x00000004,
            ParameterId::PanEnable => 0x0000000D,
            ParameterId::BusFader => 0x00020005,
            ParameterId::BusGain => 0x0000050D,
            ParameterId::StripEnable => 0x0000001D,
            ParameterId::BusParam => 0x000004B5,
            ParameterId::SourceAssignment => 0x00000018,
            ParameterId::RecordArm => 0x00000208,
            ParameterId::PlrRecMode => 0x00000243,
            ParameterId::Solo => 0x00000533,
            ParameterId::Raw(v) => v,
        }
    }
}

/// A single 12-byte mixer control entry
///
/// Wire layout:
/// ```text
/// [0x00] 2B  object_type  (LE uint16)
/// [0x02] 2B  index        (LE uint16) — strip or bus index
/// [0x04] 4B  param_id     (LE uint32)
/// [0x08] 4B  value        (LE int32)
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixerEntry {
    pub object_type: ObjectType,
    pub index: u16,
    pub param_id: ParameterId,
    pub value: i32,
}

impl MixerEntry {
    pub fn decode(buf: &[u8]) -> Result<Self> {
        if buf.len() < MIXER_ENTRY_SIZE {
            return Err(FairlightError::Protocol(format!(
                "MixerEntry too short: {} bytes",
                buf.len()
            )));
        }
        let mut b = buf;
        let object_type = ObjectType::from(b.get_u16_le());
        let index = b.get_u16_le();
        let param_id = ParameterId::from(b.get_u32_le());
        let value = b.get_i32_le();
        Ok(MixerEntry {
            object_type,
            index,
            param_id,
            value,
        })
    }

    pub fn encode_into(&self, buf: &mut BytesMut) {
        buf.put_u16_le(u16::from(self.object_type));
        buf.put_u16_le(self.index);
        buf.put_u32_le(u32::from(self.param_id));
        buf.put_i32_le(self.value);
    }
}

/// MIXER_CONTROL packet (variable length).
///
/// Wire layout:
/// ```text
/// [0x00] 4B       magic
/// [0x04] 2B       total length
/// [0x06] 1B       command (0x02)
/// [0x07] 1B       flags (0x00)
/// [0x08] 4B       entry_count (LE uint32)
/// [0x0C] 12B × N  entries
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixerControlPacket {
    pub entries: Vec<MixerEntry>,
}

impl MixerControlPacket {
    /// Total encoded size in bytes
    pub fn encoded_size(&self) -> usize {
        8 + 4 + self.entries.len() * MIXER_ENTRY_SIZE
    }

    pub fn decode(buf: &[u8]) -> Result<Self> {
        if buf.len() < 12 {
            return Err(FairlightError::Protocol(
                "MIXER_CONTROL packet too short".into(),
            ));
        }
        let _header = PacketHeader::decode(&buf[0..8])?;
        let mut meta = &buf[8..12];
        let entry_count = meta.get_u32_le() as usize;

        let expected_len = 12 + entry_count * MIXER_ENTRY_SIZE;
        if buf.len() < expected_len {
            return Err(FairlightError::Protocol(format!(
                "MIXER_CONTROL packet too short for {entry_count} entries: {} < {expected_len}",
                buf.len()
            )));
        }

        let mut entries = Vec::with_capacity(entry_count);
        let mut offset = 12;
        for _ in 0..entry_count {
            entries.push(MixerEntry::decode(&buf[offset..])?);
            offset += MIXER_ENTRY_SIZE;
        }

        Ok(MixerControlPacket { entries })
    }

    pub fn encode(&self) -> BytesMut {
        let size = self.encoded_size();
        let mut buf = BytesMut::with_capacity(size);
        buf.put_slice(&MAGIC_BYTES);
        buf.put_u16_le(size as u16);
        buf.put_u8(CommandType::MixerControl as u8);
        buf.put_u8(0x00);
        buf.put_u32_le(self.entries.len() as u32);
        for entry in &self.entries {
            entry.encode_into(&mut buf);
        }
        buf
    }
}
