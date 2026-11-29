mod app;
mod config;
mod hid;
mod i18n;
mod platform;
mod protocol;
mod service;
mod telemetry;
mod tui;

use clap::Parser;
use config::AppConfig;
use log::info;
use std::sync::{Arc, Mutex};

#[derive(Parser, Debug)]
#[command(name = "rustcooling")]
#[command(author = "Qyzom & Contributors")]
#[command(version)]
#[command(
    about = "RustCooling CLI - Ultra-lightweight terminal interface and daemon for ID-COOLING FX series coolers",
    long_about = None
)]
struct CliArgs {
    /// Run in interactive TUI mode (default when run without arguments)
    #[arg(short, long)]
    tui: bool,

    /// Run in headless daemon mode without GUI (for background / systemd)
    #[arg(short, long)]
    daemon: bool,

    /// Override update interval in milliseconds
    #[arg(short, long)]
    interval: Option<u64>,

    /// Print current telemetry status and exit
    #[arg(short, long)]
    status: bool,

    /// Stop running background daemon and turn off LCD screen
    #[arg(long)]
    stop: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    app::install_windows_console_handler();

    let raw_args: Vec<String> = std::env::args().collect();
    let is_daemon = raw_args.iter().any(|a| a == "-d" || a == "--daemon");
    let is_status = raw_args.iter().any(|a| a == "-s" || a == "--status");

    // Suppress stderr logger during interactive TUI mode to prevent terminal artifacts
    if !is_daemon && !is_status {
        let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("off"))
            .is_test(false)
            .try_init();
    } else {
        let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
            .is_test(false)
            .try_init();
    }

    let args = CliArgs::parse();

    let mut cfg = AppConfig::load();
    if let Some(interval) = args.interval {
        cfg.update_interval_ms = interval.clamp(100, 3000);
    }
    cfg.normalize();
    i18n::I18n::init(&cfg.language);

    if args.stop {
        app::run_stop(&cfg);
        return Ok(());
    }

    let config_ref = Arc::new(Mutex::new(cfg));

    if args.status {
        app::run_status(config_ref);
        return Ok(());
    }

    if args.daemon {
        info!("Starting RustCooling CLI daemon...");
        app::run_daemon(config_ref);
        return Ok(());
    }

    // Default action for CLI version is directly opening TUI mode
    app::run_tui(config_ref);
    Ok(())
}
