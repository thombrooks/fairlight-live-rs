use crate::protocol::mixer::{MixerEntry, ObjectType, ParameterId};

/// State of a single input strip
#[derive(Debug, Clone, Default)]
pub struct StripState {
    /// Fader level: -1000 (−∞) to 0 (0 dB) to +1000 (max)
    pub fader: i32,
    /// Mute state
    pub muted: bool,
    /// Strip enabled (from initial sync StripEnable param)
    pub enabled: bool,
}

/// State of a single output bus
#[derive(Debug, Clone, Default)]
pub struct BusState {
    /// Bus fader level
    pub fader: i32,
    /// Bus gain
    pub gain: i32,
}

/// Full mixer state snapshot.
///
/// Strips 0..=23 represent 24 input strips.
/// Buses 0..=5 represent 6 output buses (1-indexed in protocol).
#[derive(Debug, Clone, Default)]
pub struct MixerState {
    pub strips: [StripState; 24],
    pub buses: [BusState; 6],
}

impl MixerState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply a single MixerEntry to the state.
    pub fn apply(&mut self, entry: &MixerEntry) {
        match entry.object_type {
            ObjectType::InputStrip | ObjectType::InputStripEx => {
                let idx = entry.index as usize;
                if idx >= 24 {
                    return;
                }
                match entry.param_id {
                    ParameterId::FaderLevel => self.strips[idx].fader = entry.value,
                    ParameterId::Mute => self.strips[idx].muted = entry.value != 0,
                    ParameterId::StripEnable => self.strips[idx].enabled = entry.value != 0,
                    _ => {}
                }
            }
            ObjectType::OutputBus => {
                // Bus index in protocol is 1-based (bus 1-6)
                let idx = (entry.index as usize).saturating_sub(1);
                if idx >= 6 {
                    return;
                }
                match entry.param_id {
                    ParameterId::BusFader => self.buses[idx].fader = entry.value,
                    ParameterId::BusGain => self.buses[idx].gain = entry.value,
                    _ => {}
                }
            }
            ObjectType::RecorderTransport
            | ObjectType::MeterTelemetry
            | ObjectType::MonitorOutput
            | ObjectType::Unknown(_) => {}
        }
    }

    /// Apply a batch of MixerEntries.
    pub fn apply_all(&mut self, entries: &[MixerEntry]) {
        for entry in entries {
            self.apply(entry);
        }
    }
}
