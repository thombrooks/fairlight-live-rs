# fairlight-live-rs

Blackmagic Design Fairlight Live protocol implementation for Rust.

Reverse-engineered TCP protocol client for Fairlight Live (port 23461).

## Features

- Async TCP client built on [Tokio](https://tokio.rs)
- Full packet framing via `tokio-util` codec
- Receive project database (SQLite `.flm`) over chunked transfer
- Real-time mixer control: mute, fader, bus parameters
- High-level API: `set_mute`, `set_fader`, `set_bus_fader`
- CLI example using `clap`

## Protocol Overview


| Command | Type          | Direction       | Description                                       |
| ------- | ------------- | --------------- | ------------------------------------------------- |
| `0x01`  | ACK           | Bidirectional   | Acknowledgement / state notification              |
| `0x02`  | MIXER_CONTROL | Client → Server | Mute, fader, and other parameter changes          |
| `0x05`  | PROJECT_OPEN  | Server → Client | Project file path + database total size           |
| `0x07`  | DATA_CHUNK    | Server → Client | SQLite database chunked transfer (16,000 B/chunk) |


All packets begin with magic number `0x55667788` (little-endian).

## Quick Start

```toml
[dependencies]
fairlight-live = { git = "https://github.com/FlowingSPDG/fairlight-live-rs" }
```

```rust
use fairlight_live::FairlightClient;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut client = FairlightClient::connect("127.0.0.1:23461").await?;
    // Mute CAM1
    client.set_mute(1, true).await?;
    // Set CAM2 fader to unity (0 dB)
    client.set_fader(2, 0).await?;
    Ok(())
}
```

## CLI Example

```
cargo run --example cli -- --help
cargo run --example cli -- connect
cargo run --example cli -- mute --cam 1 --on
cargo run --example cli -- fader --cam 2 --level -500
cargo run --example cli -- raw --object-type 0 --index 0 --param 1 --value -1000
```

## Mixer Parameter IDs


| Param ID     | Name         | Range          |
| ------------ | ------------ | -------------- |
| `0x00000001` | Fader Level  | -1000 to +1000 |
| `0x00000002` | Mute         | 0=OFF, 1=ON    |
| `0x00020005` | Bus Fader    | -1000 to +1000 |
| `0x0000050D` | Bus Gain     | positive int32 |
| `0x0000001D` | Strip Enable | 0 / 1          |


## CAM to Strip Mapping

Each CAM corresponds to a stereo pair (L+R strips):


| CAM  | L Strip | R Strip |
| ---- | ------- | ------- |
| CAM1 | 0       | 1       |
| CAM2 | 2       | 3       |
| CAM3 | 4       | 5       |
| CAM4 | 6       | 7       |


## License

MIT