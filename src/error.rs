use thiserror::Error;

#[derive(Debug, Error)]
pub enum FairlightError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("invalid magic number: expected 0x55667788, got {0:#010x}")]
    InvalidMagic(u32),

    #[error("unknown command type: {0:#04x}")]
    InvalidCommand(u8),

    #[error("protocol error: {0}")]
    Protocol(String),

    #[error("connection closed by remote")]
    ConnectionClosed,

    #[error("fader value {0} out of range (-1000..=1000)")]
    FaderOutOfRange(i32),

    #[error("invalid CAM number {0} (expected 1-4)")]
    InvalidCam(u8),

    #[error("invalid bus number {0} (expected 1-6)")]
    InvalidBus(u8),
}

pub type Result<T> = std::result::Result<T, FairlightError>;
