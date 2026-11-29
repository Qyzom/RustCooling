use crate::config::AppConfig;
use crate::hid::DeviceManager;
use crate::service::MonitorService;
use crate::{service, telemetry, tui};
use log::{info, warn};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

static DAEMON_STOP: AtomicBool = AtomicBool::new(false);
static TUI_HANDOFF_DAEMON: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "linux")]
extern "C" fn daemon_sig_handler(_: libc::c_int) {
    DAEMON_STOP.store(true, Ordering::SeqCst);
}

#[cfg(target_os = "linux")]
extern "C" fn tui_sig_handler(_: libc::c_int) {
    TUI_HANDOFF_DAEMON.store(true, Ordering::SeqCst);
}

#[cfg(windows)]
unsafe extern "system" fn console_ctrl_handler(
    ctrl_type: u32,
) -> windows_sys::Win32::Foundation::BOOL {
    use windows_sys::Win32::System::Console::{
        CTRL_CLOSE_EVENT, CTRL_C_EVENT, CTRL_SHUTDOWN_EVENT,
    };
    match ctrl_type {
        CTRL_C_EVENT | CTRL_CLOSE_EVENT | CTRL_SHUTDOWN_EVENT => {
            DAEMON_STOP.store(true, Ordering::SeqCst);
            let _ = crate::telemetry::driver::stop_service();
            1
        }
        _ => 0,
    }
}

pub fn install_windows_console_handler() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
        SetConsoleCtrlHandler(Some(console_ctrl_handler), 1);
    }
}

pub fn run_stop(config: &AppConfig) {
    println!("Stopping RustCooling background daemon...");
    let stopped = service::lifecycle::stop_daemon();
    let dev = DeviceManager::new();
    if dev.open_device(config.custom_vid, config.custom_pid) {
        let _ = dev.send_show(false);
    }
    if stopped {
        println!("RustCooling daemon stopped and display powered off.");
    } else {
        println!("RustCooling display powered off.");
    }
}

pub fn run_status(config_ref: Arc<Mutex<AppConfig>>) {
    if let Some(pid) = service::lifecycle::get_daemon_pid() {
        let mut provider = telemetry::create_telemetry_provider();
        provider.update();
        std::thread::sleep(Duration::from_millis(200));
        provider.update();
        let metrics = provider.get_metrics();
        println!("RustCooling Telemetry Status:");
        println!("  Daemon:         Active (PID {})", pid);
        println!(
            "  CPU Temp:       {} °C",
            metrics
                .temperature
                .map(|t| t.round() as i32)
                .unwrap_or(0)
        );
        println!(
            "  CPU Load:       {} %",
            metrics
                .load_percent
                .map(|l| l.round() as i32)
                .unwrap_or(0)
        );
        return;
    }

    let monitor = Arc::new(MonitorService::new(config_ref));
    monitor.start();
    std::thread::sleep(Duration::from_millis(400));
    let state = monitor.get_state();
    let is_conn = state.is_connected.load(Ordering::Relaxed);
    let (temp, load) = if let Ok(m) = state.metrics.lock() {
        (
            m.temperature.map(|t| t.round() as i32).unwrap_or(0),
            m.load_percent.map(|l| l.round() as i32).unwrap_or(0),
        )
    } else {
        (0, 0)
    };
    let b_val = state
        .broadcast_value
        .lock()
        .map(|v| v.clone())
        .unwrap_or_else(|_| "0".to_string());
    println!("RustCooling Telemetry Status:");
    println!("  Connected:      {}", is_conn);
    println!("  CPU Temp:       {} °C", temp);
    println!("  CPU Load:       {} %", load);
    println!("  Display Output: {}", b_val);
    monitor.leave_screen_on();
    monitor.stop();
}

pub fn run_daemon(config_ref: Arc<Mutex<AppConfig>>) {
    if let Some(pid) = service::lifecycle::get_daemon_pid() {
        if pid != std::process::id() {
            info!(
                "Another daemon instance is already active (PID {}). Exiting.",
                pid
            );
            return;
        }
    }
    service::lifecycle::write_daemon_pid(std::process::id());

    let monitor = Arc::new(MonitorService::new(config_ref));
    monitor.start();

    info!(
        "RustCooling running in headless daemon mode (~2MB RAM, PID {}).",
        std::process::id()
    );

    #[cfg(target_os = "linux")]
    unsafe {
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
        libc::signal(libc::SIGINT, daemon_sig_handler as *const () as usize);
        libc::signal(libc::SIGTERM, daemon_sig_handler as *const () as usize);
    }

    while !DAEMON_STOP.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(500));
    }

    info!("Shutting down daemon...");
    service::lifecycle::remove_daemon_pid();
    monitor.stop();
    #[cfg(windows)]
    {
        let _ = crate::telemetry::driver::stop_service();
    }
}

pub fn run_tui(config_ref: Arc<Mutex<AppConfig>>) {
    info!("Launching interactive TUI mode...");
    service::lifecycle::stop_daemon();
    let monitor = Arc::new(MonitorService::new(Arc::clone(&config_ref)));
    // Pre-arm screen persistence so terminal closure does not shut down the display
    monitor.leave_screen_on();
    monitor.start();

    TUI_HANDOFF_DAEMON.store(false, Ordering::SeqCst);

    #[cfg(target_os = "linux")]
    unsafe {
        libc::signal(libc::SIGHUP, tui_sig_handler as *const () as usize);
        libc::signal(libc::SIGTERM, tui_sig_handler as *const () as usize);
    }

    let mut app = tui::TuiApp::new(config_ref, Arc::clone(&monitor));
    let keep_daemon = app.run(Some(&TUI_HANDOFF_DAEMON)).unwrap_or(true);

    if keep_daemon {
        monitor.leave_screen_on();
        monitor.stop();
        if !service::lifecycle::spawn_daemon() {
            warn!("Failed to spawn daemon process.");
        }
    } else {
        // User explicitly requested power off with X
        monitor.power_off_on_stop();
        monitor.stop();
        #[cfg(windows)]
        {
            let _ = crate::telemetry::driver::stop_service();
        }
    }
}
