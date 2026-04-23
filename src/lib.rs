pub mod error;
pub mod mixer;
pub mod protocol;

mod client;

pub use client::FairlightClient;
pub use error::{FairlightError, Result};
pub use mixer::{BusState, MixerState, StripState};
pub use protocol::packet::Packet;
