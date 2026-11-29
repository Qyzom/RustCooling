#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod gui;
mod hid;
mod i18n;
mod platform;
mod protocol;
mod service;
mod telemetry;
mod tray;
mod tui;

use clap::Parser;
use config::{AppConfig, AutostartMode};
use i18n::I18n;
use log::info;
use service::autostart::set_autostart_mode;
use std::sync::{Arc, Mutex};

slint::include_modules!();

#[derive(Parser, Debug)]
#[command(name = "RustCooling")]
#[command(author = "Qyzom & Contributors")]
#[command(version)]
#[command(about = "RustCooling - Lightweight LCD Display controller for ID-COOLING FX series coolers", long_about = None)]
struct CliArgs {
    /// Run in interactive TUI mode (Terminal User Interface)
    #[arg(short, long)]
    tui: bool,

    /// Run in headless daemon mode without GUI (for background / systemd)
    #[arg(short, long)]
    daemon: bool,

    /// Start minimized to background / tray
    #[arg(short, long)]
    minimized: bool,

    /// Override update interval in milliseconds
    #[arg(short, long)]
    interval: Option<u64>,

    /// Install Ring 0 driver service (internal helper called with elevated privileges)
    #[arg(long)]
    install_driver: bool,

    /// Print current telemetry status and exit
    #[arg(short, long)]
    status: bool,

    /// Stop running background daemon and turn off LCD screen
    #[arg(long)]
    stop: bool,

    /// Install udev rules for USB LCD display (internal helper called with elevated privileges)
    #[arg(long)]
    setup_udev: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    platform::set_process_high_priority();
    app::install_windows_console_handler();

    let mut raw_args: Vec<String> = std::env::args().collect();
    for arg in raw_args.iter_mut() {
        match arg.as_str() {
            "-tui" | "tui" => *arg = "--tui".to_string(),
            "daemon" => *arg = "--daemon".to_string(),
            "stop" => *arg = "--stop".to_string(),
            "status" => *arg = "--status".to_string(),
            _ => {}
        }
    }
    let args = CliArgs::parse_from(raw_args);
    let is_headless = platform::is_headless_environment();
    let launch_tui =
        args.tui || (!args.minimized && !args.daemon && !args.status && !args.stop && is_headless);

    if launch_tui {
        let mut builder =
            env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"));
        let log_path = AppConfig::config_dir().join("rustcooling.log");
        if let Ok(file) = std::fs::File::create(log_path) {
            builder.target(env_logger::Target::Pipe(Box::new(file)));
        }
        let _ = builder.try_init();
    } else {
        let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
            .try_init();
    }

    #[cfg(windows)]
    if args.install_driver {
        info!("Running with --install-driver. Setting up WinRing0 service...");
        match telemetry::driver::install_service() {
            Ok(_) => {
                info!("Driver service successfully installed!");
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("Error installing driver: {}", e);
                std::process::exit(1);
            }
        }
    }

    let mut config = AppConfig::load();
    if let Some(interval) = args.interval {
        config.update_interval_ms = interval.clamp(100, 3000);
    }
    config.normalize();
    I18n::init(&config.language);

    if config.auto_start {
        if config.autostart_mode == AutostartMode::None {
            config.autostart_mode = AutostartMode::Gui;
            let _ = config.save();
        }
        set_autostart_mode(config.autostart_mode);
    }

    if args.stop {
        app::run_stop(&config);
        return Ok(());
    }

    #[cfg(not(windows))]
    if args.setup_udev {
        let success = platform::request_udev_setup(config.custom_vid, config.custom_pid);
        if success {
            println!("[✓] udev rules installed successfully!");
        } else {
            eprintln!("[!] Failed to install udev rules. Please run manually:");
            eprintln!(
                "    echo 'SUBSYSTEM==\"hidraw\", ATTRS{{idVendor}}==\"1a86\", ATTRS{{idProduct}}==\"e317\", MODE=\"0666\"' | sudo tee /etc/udev/rules.d/99-idcooling.rules && sudo udevadm control --reload-rules && sudo udevadm trigger"
            );
        }
        return Ok(());
    }

    let config_ref = Arc::new(Mutex::new(config));

    info!("==================================================");
    info!(
        " RustCooling v{} - ID-COOLING FX LCD Controller",
        env!("CARGO_PKG_VERSION")
    );
    info!("==================================================");

    if args.status {
        app::run_status(config_ref);
        return Ok(());
    }

    if args.daemon {
        app::run_daemon(config_ref);
        return Ok(());
    }

    if launch_tui {
        app::run_tui(config_ref);
        return Ok(());
    }

    gui::run_gui(config_ref, args.minimized)
}

#[cfg(test)]
mod window_tests {
    use super::*;
    use gui::translations::apply_translations;
    use slint::ComponentHandle;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn test_main_window_lifecycle_and_interactions() {
        let win = MainWindow::new().expect("Failed to create MainWindow");
        apply_translations(&win);
        assert!(win.show().is_ok());

        let settings_opened = Arc::new(AtomicBool::new(false));
        let settings_opened_clone = Arc::clone(&settings_opened);
        let win_weak1 = win.as_weak();
        win.on_open_settings(move || {
            settings_opened_clone.store(true, std::sync::atomic::Ordering::SeqCst);
            if let Some(w) = win_weak1.upgrade() {
                w.set_show_settings(true);
            }
        });

        let saved = Arc::new(AtomicBool::new(false));
        let saved_clone = Arc::clone(&saved);
        win.on_save_settings(
            move |_mode, _auto, _int, _lang, _anim, _src, _vid, _pid, _smoothing| {
                saved_clone.store(true, std::sync::atomic::Ordering::SeqCst);
            },
        );

        assert!(!win.get_show_settings(), "Initially should be in monitor view");
        win.invoke_open_settings();
        assert!(
            settings_opened.load(std::sync::atomic::Ordering::SeqCst),
            "open_settings callback must fire"
        );
        assert!(win.get_show_settings(), "View must switch to settings");

        win.invoke_save_settings(
            "temp".into(),
            true,
            500,
            "ru".into(),
            false,
            "core0".into(),
            "1A86".into(),
            "E317".into(),
            1,
        );
        assert!(saved.load(std::sync::atomic::Ordering::SeqCst));

        // Drag safety
        let drag_started = Arc::new(AtomicBool::new(false));
        let s1 = Arc::clone(&drag_started);
        win.on_drag_start(move || {
            s1.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        win.invoke_drag_start();
        assert!(drag_started.load(std::sync::atomic::Ordering::SeqCst));

        let button_after_drag = Arc::new(AtomicBool::new(false));
        let bad_clone = Arc::clone(&button_after_drag);
        win.on_open_settings(move || {
            bad_clone.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        win.invoke_open_settings();
        assert!(button_after_drag.load(std::sync::atomic::Ordering::SeqCst));

        // High-frequency telemetry updates
        for i in 0..600 {
            win.set_cpu_temp(35 + (i % 30));
            win.set_cpu_load(i % 100);
            win.set_broadcast_value(format!("{} °C", 35 + (i % 30)).into());
            win.set_is_connected(i % 2 == 0);
        }

        win.window().set_minimized(true);
    }
}
