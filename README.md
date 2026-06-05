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
| `0x06`  | AUTH_CHALLENGE| Bidirectional   | Fairlight Live beta challenge/response handshake  |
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


| Param ID     | Name              | Observed meaning                                              |
| ------------ | ----------------- | ------------------------------------------------------------- |
| `0x00000001` | Fader Level       | Input/bus fader in tenths of dB: `-1000` mute/-∞, `0` unity, `+100` +10 dB (max observed; higher values may exist) |
| `0x00000002` | Mute              | `0`=off, `1`=on                                               |
| `0x00000004` | Pan               | Input strip pan: `-1000` left, `0` center, `1000` right       |
| `0x0000000D` | Pan Enable        | Pan toggle, observed `0` / `1`                                |
| `0x00000018` | Source Assignment | Input/source token, shape `0x0784TT0f` (TT = source index)    |
| `0x0000001D` | Strip Enable      | `0` / `1`                                                     |
| `0x00000208` | Record Arm        | Input strip record arm: `0`=off, `1`=on                       |
| `0x00000243` | PLR/REC Mode      | Recorder mode: `0`=PLR, `1`=REC                               |
| `0x00000533` | Solo              | Input strip solo: `0`=off, `1`=on                             |
| `0x000004B5` | Bus Param         | Purpose TBD                                                   |
| `0x0000050D` | Bus Gain          | Positive int32                                                |
| `0x00020005` | Bus Fader         | Bus fader, earlier library value; Main 1 also uses `0x01`     |


## CAM to Strip Mapping

Each CAM corresponds to a stereo pair (L+R strips):


| CAM  | L Strip | R Strip |
| ---- | ------- | ------- |
| CAM1 | 0       | 1       |
| CAM2 | 2       | 3       |
| CAM3 | 4       | 5       |
| CAM4 | 6       | 7       |

## Source Assignment

Fairlight Live input assignment is observed as `MIXER_CONTROL` entries with
parameter `0x00000018`. The assignment value uses shape `0x0784TT0f`, where `TT`
is a source selection token from the active source list. This token identifies
the selected input lane (MADI, CAM, XLR, etc.) but is not a direct ATEM hardware
source ID.

### Example assignment tokens


The table below shows an example mapping of labels to assignment tokens
captured from ATEM Mini Extreme ISO G2 probes. Different ATEM models may
have different source lists or fewer channels.

| Order | Label               | Assignment Token |
| -----:| ------------------- | ---------------:|
| 1     | Input 1 : L         | 48               |
| 2     | Input 1 : R         | 49               |
| 3     | Input 2 : L         | 50               |
| 4     | Input 2 : R         | 51               |
| 5     | Input 3 : L         | 20               |
| 6     | Input 3 : R         | 21               |
| 7     | Input 4 : L         | 40               |
| 8     | Input 4 : R         | 41               |
| 9     | Input 5 : L         | 54               |
| 10    | Input 5 : R         | 55               |
| 11    | Input 6 : L         | 60               |
| 12    | Input 6 : R         | 61               |
| 13    | Input 7 : L         | 22               |
| 14    | Input 7 : R         | 23               |
| 15    | Input 8 : L         | 12               |
| 16    | Input 8 : R         | 13               |
| 17    | MADI 1/2 : L        | 42               |
| 18    | MADI 1/2 : R        | 43               |
| 19    | MADI 3/4 : L        | 34               |
| 20    | MADI 3/4 : R        | 35               |
| 21    | MADI 5/6 : L        | 14               |
| 22    | MADI 5/6 : R        | 15               |
| 23    | MADI 7/8 : L        | 10               |
| 24    | MADI 7/8 : R        | 11               |
| 25    | MADI 9/10 : L       | 52               |
| 26    | MADI 9/10 : R       | 53               |
| 27    | MADI 11/12 : L      | 32               |
| 28    | MADI 11/12 : R      | 33               |
| 29    | MADI 13/14 : L      | 44               |
| 30    | MADI 13/14 : R      | 45               |
| 31    | MADI 15/16 : L      | 30               |
| 32    | MADI 15/16 : R      | 31               |
| 33    | MADI 17/18 : L      | 58               |
| 34    | MADI 17/18 : R      | 59               |
| 35    | MADI 19/20 : L      | 46               |
| 36    | MADI 19/20 : R      | 47               |
| 37    | MADI 21/22 : L      | 16               |
| 38    | MADI 21/22 : R      | 17               |
| 39    | MADI 23/24 : L      | 38               |
| 40    | MADI 23/24 : R      | 39               |
| 41    | MADI 25/26 : L      | 28               |
| 42    | MADI 25/26 : R      | 29               |
| 43    | MADI 27/28 : L      | 24               |
| 44    | MADI 27/28 : R      | 25               |
| 45    | MADI 29/30 : L      | 36               |
| 46    | MADI 29/30 : R      | 37               |
| 47    | MADI 31/32 : L      | 56               |
| 48    | MADI 31/32 : R      | 57               |
| 49    | Media Player 1 : L  | 18               |
| 50    | Media Player 1 : R  | 19               |
| 51    | Media Player 2 : L  | 26               |
| 52    | Media Player 2 : R  | 27               |
| 53    | Thunderbolt : L     | 8                |
| 54    | Thunderbolt : R     | 9                |
| 55    | XLR 1               | 0                |
| 56    | XLR 2               | 2                |
| 57    | Monitor : L         | 4                |
| 58    | Monitor : R         | 5                |
| 59    | Program : L         | 6                |
| 60    | Program : R         | 7                |


**Current limitations:** On the ATEM Mini Extreme ISO G2, changing strip input
assignments via remote `MIXER_CONTROL` has been observed to commit successfully
into the `.flm` DB as long as the change is made using the correct sequence. 
This behavior was device-specific and may vary on other Fairlight systems. 
Reading current assignments via the mixer event stream remains the recommended 
method for monitoring automation state.


## License

MIT
