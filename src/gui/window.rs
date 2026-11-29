use crate::config::AppConfig;
use crate::platform;
use crate::MainWindow;
use slint::ComponentHandle;

pub fn show_and_focus_window(w: &MainWindow) {
    w.window().set_minimized(false);
    let _ = w.show();
    w.window().request_redraw();
    #[cfg(windows)]
    platform::focus_existing_window();
}

pub fn hide_window_to_tray(w: &MainWindow) {
    w.window()
        .dispatch_event(slint::platform::WindowEvent::PointerExited);
    let _ = w.hide();
    platform::trim_process_memory();
}

pub fn center_window_on_screen(w: &MainWindow) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
        };
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let scale = w.window().scale_factor();
        let win_w = (360.0 * scale).round() as i32;
        let win_h = (360.0 * scale).round() as i32;
        let x = (screen_w - win_w) / 2;
        let y = (screen_h - win_h) / 2;
        w.window()
            .set_position(slint::PhysicalPosition::new(x, y));
    }
    #[cfg(not(windows))]
    {
        let _ = w;
    }
}

pub fn sync_ui_from_config(
    w: &MainWindow,
    cfg: &AppConfig,
    autostart: bool,
    driver_installed: bool,
) {
    w.set_setting_display_mode(cfg.display_mode.as_str().into());
    w.set_setting_autostart(autostart);
    w.set_setting_interval_ms(cfg.update_interval_ms as i32);
    w.set_setting_animation_enabled(cfg.animation_enabled);
    w.set_setting_language(cfg.language.as_str().into());
    w.set_setting_temp_source(cfg.temp_source.as_str().into());
    w.set_setting_temp_smoothing(cfg.temp_smoothing as i32);
    w.set_setting_vid_hex(format!("{:04X}", cfg.custom_vid).into());
    w.set_setting_pid_hex(format!("{:04X}", cfg.custom_pid).into());
    w.set_device_vid_pid_text(
        format!(
            "USB HID (VID {:04X}, PID {:04X})",
            cfg.custom_vid, cfg.custom_pid
        )
        .into(),
    );
    w.set_is_driver_installed(driver_installed);
}
