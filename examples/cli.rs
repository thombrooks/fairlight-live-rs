use clap::{Args, Parser, Subcommand};
use fairlight_live::{
    protocol::{
        constants::DEFAULT_PORT,
        mixer::{MixerEntry, ObjectType, ParameterId},
    },
    FairlightClient,
};
use tracing_subscriber::EnvFilter;

// ---------------------------------------------------------------------------
// CLI definition
// ---------------------------------------------------------------------------

/// Fairlight Live protocol CLI demo
#[derive(Debug, Parser)]
#[command(name = "fairlight-cli", version, about)]
struct Cli {
    /// Fairlight Live server hostname or IP address
    #[arg(long, default_value = "127.0.0.1")]
    host: String,

    /// Fairlight Live TCP port
    #[arg(long, default_value_t = DEFAULT_PORT)]
    port: u16,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Connect, receive the project DB, and display the mixer state
    Connect,

    /// Set the mute state of a CAM channel
    Mute(MuteArgs),

    /// Set the fader level of a CAM channel
    Fader(FaderArgs),

    /// Send an arbitrary mixer control entry
    Raw(RawArgs),
}

#[derive(Debug, Args)]
struct MuteArgs {
    /// CAM number (1-4)
    #[arg(long)]
    cam: u8,

    /// Enable mute (mute ON)
    #[arg(long, conflicts_with = "off")]
    on: bool,

    /// Disable mute (mute OFF)
    #[arg(long, conflicts_with = "on")]
    off: bool,
}

#[derive(Debug, Args)]
#[command(allow_negative_numbers = true)]
struct FaderArgs {
    /// CAM number (1-4)
    #[arg(long)]
    cam: u8,

    /// Fader level (-1000 = -inf dB, 0 = unity, +1000 = max)
    #[arg(long)]
    level: i32,
}

#[derive(Debug, Args)]
#[command(allow_negative_numbers = true)]
struct RawArgs {
    /// Object type (hex or decimal): 0=InputStrip, 5=InputStripEx, 7=OutputBus
    #[arg(long, value_parser = parse_u16_hex)]
    object_type: u16,

    /// Strip or bus index (0-based for strips; 1-based for buses)
    #[arg(long)]
    index: u16,

    /// Parameter ID (hex or decimal): 1=FaderLevel, 2=Mute, …
    #[arg(long, value_parser = parse_u32_hex)]
    param: u32,

    /// 32-bit signed integer value to set
    #[arg(long)]
    value: i32,
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialise tracing; RUST_LOG=debug for verbose output
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();
    let host = cli.host.clone();
    let port = cli.port;

    match cli.command {
        Command::Connect => cmd_connect(&host, port).await?,
        Command::Mute(args) => cmd_mute(&host, port, args).await?,
        Command::Fader(args) => cmd_fader(&host, port, args).await?,
        Command::Raw(args) => cmd_raw(&host, port, args).await?,
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Sub-command implementations
// ---------------------------------------------------------------------------

async fn cmd_connect(host: &str, port: u16) -> anyhow::Result<()> {
    println!("Connecting to {host}:{port} …");
    let client = FairlightClient::connect_str(host, port).await?;

    if let Some(p) = client.project_open() {
        println!("Project  : {}", p.file_path);
        println!("DB size  : {} bytes", p.db_size);
        println!("Session  : {}", p.session_id);
    }

    if let Some(db) = &client.db_bytes {
        println!("DB data  : {} bytes received", db.len());
    }

    let state = client.mixer_state();

    println!("\n--- Input Strips ---");
    println!(
        "{:<6} {:<8} {:<6} {:<8}",
        "Strip", "Fader", "Mute", "Enabled"
    );
    for (i, s) in state.strips.iter().enumerate() {
        println!(
            "{:<6} {:<8} {:<6} {:<8}",
            i,
            s.fader,
            if s.muted { "ON" } else { "off" },
            if s.enabled { "yes" } else { "no" }
        );
    }

    println!("\n--- Output Buses ---");
    println!("{:<5} {:<8} {:<8}", "Bus", "Fader", "Gain");
    for (i, b) in state.buses.iter().enumerate() {
        println!("{:<5} {:<8} {:<8}", i + 1, b.fader, b.gain);
    }

    Ok(())
}

async fn cmd_mute(host: &str, port: u16, args: MuteArgs) -> anyhow::Result<()> {
    let muted = if args.on {
        true
    } else if args.off {
        false
    } else {
        anyhow::bail!("specify either --on or --off");
    };

    println!("Connecting to {host}:{port} …");
    let mut client = FairlightClient::connect_str(host, port).await?;

    println!("Setting CAM{} mute = {muted}", args.cam);
    client.set_mute(args.cam, muted).await?;
    println!("Done.");

    Ok(())
}

async fn cmd_fader(host: &str, port: u16, args: FaderArgs) -> anyhow::Result<()> {
    println!("Connecting to {host}:{port} …");
    let mut client = FairlightClient::connect_str(host, port).await?;

    println!("Setting CAM{} fader = {}", args.cam, args.level);
    client.set_fader(args.cam, args.level).await?;
    println!("Done.");

    Ok(())
}

async fn cmd_raw(host: &str, port: u16, args: RawArgs) -> anyhow::Result<()> {
    println!("Connecting to {host}:{port} …");
    let mut client = FairlightClient::connect_str(host, port).await?;

    let entry = MixerEntry {
        object_type: ObjectType::from(args.object_type),
        index: args.index,
        param_id: ParameterId::from(args.param),
        value: args.value,
    };
    println!(
        "Sending entry: object_type={:#06x} index={} param={:#010x} value={}",
        args.object_type, args.index, args.param, args.value
    );
    client.send_raw_entry(entry).await?;
    println!("Done.");

    Ok(())
}

// ---------------------------------------------------------------------------
// Hex-aware value parsers for clap
// ---------------------------------------------------------------------------

fn parse_u16_hex(s: &str) -> Result<u16, String> {
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u16::from_str_radix(hex, 16).map_err(|e| e.to_string())
    } else {
        s.parse::<u16>().map_err(|e| e.to_string())
    }
}

fn parse_u32_hex(s: &str) -> Result<u32, String> {
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).map_err(|e| e.to_string())
    } else {
        s.parse::<u32>().map_err(|e| e.to_string())
    }
}
