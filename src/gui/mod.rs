pub mod translations;
pub mod window;

use crate::config::{AppConfig, AutostartMode, DisplayMode, TempSource};
use crate::i18n::I18n;
use crate::service::autostart::{is_autostart_registered, set_autostart};
use crate::service::MonitorService;
use crate::tray::SystemTray;
use crate::{platform, service, tray, MainWindow};
use log::{info, warn};
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use translations::apply_translations;
use window::{
    center_window_on_screen, hide_window_to_tray, show_and_focus_window, sync_ui_from_config,
};

type MainWindowFactory = Box<dyn Fn() -> Option<MainWindow>>;

thread_local! {
    static MAIN_WIN: RefCell<Option<MainWindow>> = const { RefCell::new(None) };
    static MAIN_WIN_FACTORY: RefCell<Option<MainWindowFactory>> = const { RefCell::new(None) };
}

fn ensure_main_window() -> Option<slint::Weak<MainWindow>> {
    MAIN_WIN.with(|cell| {
        if let Some(w) = cell.borrow().as_ref() {
            return Some(w.as_weak());
        }
        let created = MAIN_WIN_FACTORY.with(|f| f.borrow().as_ref().and_then(|func| func()));
        if let Some(w) = created {
            let weak = w.as_weak();
            *cell.borrow_mut() = Some(w);
            Some(weak)
        } else {
            None
        }
    })
}

fn parse_hex_u16(s: &str) -> Option<u16> {
    let s = s.trim();
    let s = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    u16::from_str_radix(s, 16).ok()
}

pub fn run_gui(
    config_ref: Arc<Mutex<AppConfig>>,
    start_minimized: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    // Enforce single instance: prevent launching multiple concurrent GUI instances
    let _instance_lock =
        match service::single_instance::SingleInstanceLock::acquire("rustcooling-gui") {
            Some(lock) => lock,
            None => {
                info!(
                    "Another RustCooling GUI instance is already running. Focusing existing window and exiting."
                );
                #[cfg(windows)]
                platform::focus_existing_window();
                return Ok(());
            }
        };

    // Stop background daemon so GUI has direct device control
    service::lifecycle::stop_daemon();
    let monitor = Arc::new(MonitorService::new(Arc::clone(&config_ref)));
    monitor.start();

    #[cfg(unix)]
    unsafe {
        // Prevent terminal closure from abruptly killing GUI without daemon handoff
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
    }

    #[cfg(not(windows))]
    {
        std::env::set_var("SLINT_BACKEND", "winit");
        let mut backend_builder = i_slint_backend_winit::Backend::builder();
        backend_builder = backend_builder.with_window_attributes_hook(move |attrs| {
            #[cfg(target_os = "linux")]
            {
                use i_slint_backend_winit::winit::platform::wayland::WindowAttributesExtWayland;
                use i_slint_backend_winit::winit::platform::x11::WindowAttributesExtX11;
                let attrs =
                    WindowAttributesExtWayland::with_name(attrs, "rustcooling", "rustcooling");
                WindowAttributesExtX11::with_name(attrs, "rustcooling", "rustcooling")
                    .with_visible(!start_minimized)
            }
            #[cfg(not(target_os = "linux"))]
            {
                attrs
            }
        });
        if let Ok(backend) = backend_builder.build() {
            let _ = slint::platform::set_platform(Box::new(backend));
        }
        let _ = slint::set_xdg_app_id("rustcooling");
    }

    let state = monitor.get_state();

    let initial_visible = !start_minimized;
    let is_window_visible = Arc::new(AtomicBool::new(initial_visible));
    let keep_daemon_on_exit = Arc::new(AtomicBool::new(false));

    let vis_for_tray = Arc::clone(&is_window_visible);
    let keep_for_tray_exit = Arc::clone(&keep_daemon_on_exit);

    let on_tray_action: Arc<dyn Fn(tray::TrayAction) + Send + Sync> = {
        let vis = Arc::clone(&vis_for_tray);
        let keep_exit = Arc::clone(&keep_for_tray_exit);
        Arc::new(move |action: tray::TrayAction| {
            let vis = Arc::clone(&vis);
            let keep_exit = Arc::clone(&keep_exit);

            if action == tray::TrayAction::Exit {
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(350));
                    std::process::exit(0);
                });
            }

            let _ = slint::invoke_from_event_loop(move || match action {
                tray::TrayAction::Show => {
                    info!("Tray event: Show requested");
                    if let Some(w) = ensure_main_window().and_then(|wk| wk.upgrade()) {
                        show_and_focus_window(&w);
                        vis.store(true, Ordering::SeqCst);
                    }
                }
                tray::TrayAction::Toggle => {
                    info!("Tray event: Toggle requested");
                    if let Some(w) = ensure_main_window().and_then(|wk| wk.upgrade()) {
                        if vis.load(Ordering::SeqCst) {
                            hide_window_to_tray(&w);
                            vis.store(false, Ordering::SeqCst);
                        } else {
                            show_and_focus_window(&w);
                            vis.store(true, Ordering::SeqCst);
                        }
                    }
                }
                tray::TrayAction::Exit => {
                    info!("Tray event: Exit requested (stopping monitor and powering off display)");
                    keep_exit.store(false, Ordering::SeqCst);
                    let _ = slint::quit_event_loop();
                }
            });
        })
    };

    let on_tray_action_retry = Arc::clone(&on_tray_action);

    // On Linux, tray-icon relies on libappindicator3/GTK3 for the tray menu
    #[cfg(target_os = "linux")]
    {
        if let Err(e) = gtk::init() {
            warn!("Failed to initialize GTK for system tray: {:?}", e);
        }
    }

    let show_tray = config_ref.lock().map(|c| c.show_tray).unwrap_or(true);
    let tray = if show_tray {
        let cb = Arc::clone(&on_tray_action);
        match SystemTray::new(move |a| cb(a)) {
            Ok(t) => {
                info!("System tray successfully initialized!");
                Some(t)
            }
            Err(e) => {
                warn!("Failed to initialize system tray icon: {e}");
                None
            }
        }
    } else {
        info!("System tray disabled in configuration.");
        None
    };
    let tray_ref = Rc::new(RefCell::new(tray));

    {
        let cfg_for_win = Arc::clone(&config_ref);
        let tray_for_win = Rc::clone(&tray_ref);
        let vis_for_win = Arc::clone(&is_window_visible);
        let keep_for_win = Arc::clone(&keep_daemon_on_exit);
        MAIN_WIN_FACTORY.with(|cell| {
            *cell.borrow_mut() = Some(Box::new(move || {
                let w = match MainWindow::new() {
                    Ok(w) => {
                        info!("MainWindow created successfully.");
                        w
                    }
                    Err(e) => {
                        warn!("FAILED to create MainWindow: {:?}", e);
                        return None;
                    }
                };
                {
                    let cfg = cfg_for_win.lock().unwrap_or_else(|e| e.into_inner());
                    let actual_autostart = is_autostart_registered();
                    #[cfg(windows)]
                    let driver_installed = crate::telemetry::driver::is_driver_accessible();
                    #[cfg(not(windows))]
                    let driver_installed =
                        platform::is_hardware_access_granted(cfg.custom_vid, cfg.custom_pid);

                    sync_ui_from_config(&w, &cfg, actual_autostart, driver_installed);

                    let is_activation = !cfg.first_run_completed && !driver_installed;
                    w.set_is_activation_mode(is_activation);
                    w.set_show_driver_card(true);
                }
                apply_translations(&w);
                register_callbacks(
                    &w,
                    &cfg_for_win,
                    &tray_for_win,
                    &vis_for_win,
                    &keep_for_win,
                );
                center_window_on_screen(&w);
                Some(w)
            }));
        });
    }

    // Periodic UI update timer (250 ms as specified in AGENTS.md)
    let vis_for_timer = Arc::clone(&is_window_visible);
    let last_conn = Cell::new(false);
    let last_temp = Cell::new(-1i32);
    let last_load = Cell::new(-1i32);
    let last_label = RefCell::new(String::new());
    let last_val = RefCell::new(String::new());
    let tray_for_timer = Rc::clone(&tray_ref);
    let tray_retry_counter = Arc::new(AtomicUsize::new(0));
    let config_for_timer = Arc::clone(&config_ref);

    let ui_timer = slint::Timer::default();
    ui_timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(250),
        move || {
            #[cfg(target_os = "linux")]
            {
                while gtk::events_pending() {
                    gtk::main_iteration_do(false);
                }
            }

            // Single retry for tray initialization if DE wasn't ready at startup (~1.5s)
            let tick = tray_retry_counter.fetch_add(1, Ordering::Relaxed);
            if tick == 6
                && tray_for_timer.borrow().is_none()
                && config_for_timer.lock().map(|c| c.show_tray).unwrap_or(true)
            {
                let cb = Arc::clone(&on_tray_action_retry);
                match SystemTray::new(move |a| cb(a)) {
                    Ok(t) => {
                        info!("System tray successfully initialized on retry!");
                        *tray_for_timer.borrow_mut() = Some(t);
                    }
                    Err(e) => {
                        warn!("Tray retry unavailable: {:?}", e);
                    }
                }
            }

            if vis_for_timer.load(Ordering::Relaxed) {
                MAIN_WIN.with(|cell| {
                    if let Some(w) = cell.borrow().as_ref() {
                        let is_conn = state.is_connected.load(Ordering::Relaxed);
                        if last_conn.get() != is_conn {
                            last_conn.set(is_conn);
                            w.set_is_connected(is_conn);
                        }

                        if let Ok(m) = state.metrics.lock() {
                            let new_temp = m.temperature.map(|t| t.round() as i32).unwrap_or(0);
                            if last_temp.get() != new_temp {
                                last_temp.set(new_temp);
                                w.set_cpu_temp(new_temp);
                            }

                            let new_load = m.load_percent.map(|l| l.round() as i32).unwrap_or(-1);
                            if last_load.get() != new_load {
                                last_load.set(new_load);
                                w.set_cpu_load(new_load);
                            }
                        }

                        if let Ok(lbl) = state.broadcast_label.lock() {
                            if *last_label.borrow() != *lbl {
                                *last_label.borrow_mut() = lbl.clone();
                                w.set_broadcast_label(lbl.as_str().into());
                            }
                        }
                        if let Ok(val) = state.broadcast_value.lock() {
                            if *last_val.borrow() != *val {
                                *last_val.borrow_mut() = val.clone();
                                w.set_broadcast_value(val.as_str().into());
                            }
                        }
                    }
                });
            }
        },
    );

    if !start_minimized {
        info!("Showing main window...");
        if let Some(w) = ensure_main_window().and_then(|wk| wk.upgrade()) {
            w.show()?;
            w.window().request_redraw();
        }
    } else {
        // Deferred Window Surface Initialization: do NOT instantiate MainWindow until user opens from tray
        info!("Starting minimized to system tray (lazy MainWindow creation).");
    }

    let run_res = slint::run_event_loop_until_quit();
    info!("Event loop exited with result: {:?}", run_res);
    MAIN_WIN.with(|cell| *cell.borrow_mut() = None);
    MAIN_WIN_FACTORY.with(|cell| *cell.borrow_mut() = None);

    if keep_daemon_on_exit.load(Ordering::SeqCst) {
        info!("Handing off display to background daemon...");
        monitor.leave_screen_on();
        monitor.stop();
        let _ = service::lifecycle::spawn_daemon();
    } else {
        monitor.stop();
        #[cfg(windows)]
        {
            let _ = crate::telemetry::driver::stop_service();
        }
    }

    Ok(())
}

fn register_callbacks(
    main_window: &MainWindow,
    config_ref: &Arc<Mutex<AppConfig>>,
    tray_ref: &Rc<RefCell<Option<SystemTray>>>,
    is_window_visible: &Arc<AtomicBool>,
    keep_daemon_on_exit: &Arc<AtomicBool>,
) {
    // Request driver / udev installation callback
    let win_for_driver = main_window.as_weak();
    let config_for_driver = Arc::clone(config_ref);
    main_window.on_request_install_driver(move || {
        info!("UI Event: Request Install Driver/Permissions clicked");
        #[cfg(windows)]
        {
            let _ = &config_for_driver;
            if let Err(e) = crate::telemetry::driver::request_elevation_install() {
                warn!("Failed to request elevation: {}", e);
            } else {
                let win_clone = win_for_driver.clone();
                slint::Timer::single_shot(Duration::from_millis(1500), move || {
                    let accessible = crate::telemetry::driver::is_driver_accessible();
                    info!("Driver accessibility check after elevation: {}", accessible);
                    if let Some(w) = win_clone.upgrade() {
                        w.set_is_driver_installed(accessible);
                    }
                });
            }
        }
        #[cfg(not(windows))]
        {
            let (vid, pid) = {
                let cfg = config_for_driver.lock().unwrap_or_else(|e| e.into_inner());
                (cfg.custom_vid, cfg.custom_pid)
            };
            let win_clone = win_for_driver.clone();
            std::thread::spawn(move || {
                let success = platform::request_udev_setup(vid, pid);
                info!("udev setup finished, success: {}", success);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = win_clone.upgrade() {
                        w.set_is_driver_installed(success);
                    }
                });
            });
        }
    });

    // Finish activation callback
    let config_for_finish = Arc::clone(config_ref);
    let win_for_finish = main_window.as_weak();
    main_window.on_finish_activation(move || {
        info!("UI Event: Finish Activation clicked");
        if let Ok(mut cfg) = config_for_finish.lock() {
            cfg.first_run_completed = true;
            let _ = cfg.save();
        }
        if let Some(w) = win_for_finish.upgrade() {
            w.set_is_activation_mode(false);
        }
    });

    // Change language callback in activation view
    let config_for_lang = Arc::clone(config_ref);
    let win_for_lang = main_window.as_weak();
    let tray_for_lang = Rc::clone(tray_ref);
    main_window.on_change_language(move |lang| {
        let lang_str = lang.to_string();
        info!("UI Event: Change Language to {}", lang_str);
        I18n::set_language(&lang_str);
        if let Ok(mut cfg) = config_for_lang.lock() {
            cfg.language = lang_str.clone();
            let _ = cfg.save();
        }
        if let Some(w) = win_for_lang.upgrade() {
            w.set_setting_language(lang_str.as_str().into());
            apply_translations(&w);
        }
        if let Some(ref t) = *tray_for_lang.borrow() {
            t.update_labels();
        }
    });

    main_window.on_open_url(|url| {
        let u = url.to_string();
        info!("Opening external URL: {u}");
        platform::open_path_or_url(&u);
    });

    main_window.on_open_config_folder(|| {
        let path = AppConfig::config_dir();
        info!("Opening config directory: {:?}", path);
        platform::open_path_or_url(&path.to_string_lossy());
    });

    // Reset to defaults callback
    let config_for_reset = Arc::clone(config_ref);
    let win_for_reset = main_window.as_weak();
    let tray_for_reset = Rc::clone(tray_ref);
    main_window.on_reset_to_defaults(move || {
        info!("Resetting settings to defaults...");
        let default_cfg = AppConfig::default();
        set_autostart(false);
        let _ = default_cfg.save();
        I18n::set_language(&default_cfg.language);
        if let Ok(mut cfg) = config_for_reset.lock() {
            *cfg = default_cfg.clone();
        }
        #[cfg(windows)]
        {
            info!("Re-installing WinRing0 driver on reset...");
            let _ = crate::telemetry::driver::install_service();
        }
        #[cfg(windows)]
        let driver_installed = crate::telemetry::driver::is_driver_accessible();
        #[cfg(not(windows))]
        let driver_installed = crate::platform::is_hardware_access_granted(
            default_cfg.custom_vid,
            default_cfg.custom_pid,
        );

        if let Some(w) = win_for_reset.upgrade() {
            sync_ui_from_config(&w, &default_cfg, false, driver_installed);
            apply_translations(&w);
        }
        if let Some(ref t) = *tray_for_reset.borrow() {
            t.update_labels();
        }
        info!("Reset to defaults complete.");
    });

    // Save settings callback
    let config_for_save = Arc::clone(config_ref);
    let win_for_save = main_window.as_weak();
    let tray_for_save = Rc::clone(tray_ref);
    main_window.on_save_settings(
        move |mode, autostart, interval, lang, anim_enabled, temp_src, vid_hex, pid_hex, temp_smoothing| {
            let lang_str = lang.to_string();
            let parsed_mode = DisplayMode::from_str(mode.as_str()).unwrap_or_default();
            let parsed_src = TempSource::from_str(temp_src.as_str()).unwrap_or_default();

            I18n::set_language(&lang_str);
            if let Some(w) = win_for_save.upgrade() {
                apply_translations(&w);
            }
            if let Some(ref t) = *tray_for_save.borrow() {
                t.update_labels();
            }
            let parsed_vid = parse_hex_u16(&vid_hex).unwrap_or(0x1A86);
            let parsed_pid = parse_hex_u16(&pid_hex).unwrap_or(0xE317);

            set_autostart(autostart);
            let actual_autostart = is_autostart_registered();

            if let Ok(mut cfg) = config_for_save.lock() {
                cfg.display_mode = parsed_mode;
                cfg.auto_start = actual_autostart;
                cfg.autostart_mode = if actual_autostart {
                    if cfg.autostart_mode == AutostartMode::Daemon {
                        AutostartMode::Daemon
                    } else {
                        AutostartMode::Gui
                    }
                } else {
                    AutostartMode::None
                };
                cfg.update_interval_ms = (interval as u64).clamp(100, 3000);
                cfg.language = lang_str.clone();
                cfg.animation_enabled = anim_enabled;
                cfg.temp_source = parsed_src;
                cfg.temp_smoothing = (temp_smoothing as u32).min(5);
                cfg.custom_vid = parsed_vid;
                cfg.custom_pid = parsed_pid;
                let _ = cfg.save();
                info!(
                    "Settings applied: mode={}, autostart={}, interval={}ms, lang={}, anim_enabled={}, temp_src={}, smoothing={}C, vid=0x{:04X}, pid=0x{:04X}",
                    parsed_mode, actual_autostart, cfg.update_interval_ms, lang_str, anim_enabled, parsed_src, cfg.temp_smoothing, parsed_vid, parsed_pid
                );
            }
            if let Some(w) = win_for_save.upgrade() {
                w.set_setting_autostart(actual_autostart);
                w.set_device_vid_pid_text(
                    format!("USB HID (VID {:04X}, PID {:04X})", parsed_vid, parsed_pid).into(),
                );
            }
        },
    );

    // Open settings view callback
    let win_for_open = main_window.as_weak();
    main_window.on_open_settings(move || {
        info!("UI Event: Open Settings clicked");
        if let Some(w) = win_for_open.upgrade() {
            let actual_autostart = is_autostart_registered();
            w.set_setting_autostart(actual_autostart);
            #[cfg(windows)]
            w.set_is_driver_installed(crate::telemetry::driver::is_driver_accessible());
            w.set_show_settings(true);
        }
    });

    // Close settings view callback
    let win_for_close_settings = main_window.as_weak();
    main_window.on_close_settings(move || {
        info!("UI Event: Close Settings clicked");
        if let Some(w) = win_for_close_settings.upgrade() {
            w.set_show_settings(false);
        }
    });

    // Close window (top-right cross)
    let win_for_close = main_window.as_weak();
    let vis_for_close = Arc::clone(is_window_visible);
    let tray_for_close = Rc::clone(tray_ref);
    let keep_for_close = Arc::clone(keep_daemon_on_exit);
    main_window.on_close_window(move || {
        if tray_for_close.borrow().is_some() {
            info!("Window close requested -> hiding window to system tray");
            if let Some(w) = win_for_close.upgrade() {
                hide_window_to_tray(&w);
                vis_for_close.store(false, Ordering::SeqCst);
            }
        } else {
            info!("Window close requested (no tray) -> exiting GUI and switching to background daemon");
            keep_for_close.store(true, Ordering::SeqCst);
            let _ = slint::quit_event_loop();
        }
    });

    // Window manager close request (Super+Q, Alt+F4, Dock Quit) -> always quit cleanly
    let keep_for_req = Arc::clone(keep_daemon_on_exit);
    main_window.window().on_close_requested(move || {
        info!("WM/Dock Quit requested -> exiting RustCooling");
        keep_for_req.store(false, Ordering::SeqCst);
        let _ = slint::quit_event_loop();
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(350));
            std::process::exit(0);
        });
        slint::CloseRequestResponse::HideWindow
    });

    // Native window dragging
    let win_for_drag_start = main_window.as_weak();
    main_window.on_drag_start(move || {
        if let Some(w) = win_for_drag_start.upgrade() {
            use i_slint_backend_winit::WinitWindowAccessor;
            let res = w.window().with_winit_window(|win| win.drag_window());
            info!("Window drag initiated: {:?}", res);
        }
    });
}
