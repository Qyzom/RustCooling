# RustCooling — Architecture & Agent Guide

Technical architectural memo and codebase map for **RustCooling** — an ultra-lightweight, zero-bloat, cross-platform LCD display controller for **ID-COOLING FX Series** liquid coolers (FX240, FX280, FX360) and compatible WCH-based AIO hardware.

---

## 1. Repository & Codebase Structure

The crate builds **two binaries** from a shared modular core:
- `RustCooling` (`src/main.rs`) — full GUI + Tray + TUI + Daemon + CLI binary.
- `rustcooling-cli` (`src/cli_main.rs`) — headless/terminal-only TUI + Daemon + CLI binary (no Slint, no tray, no GTK).

```text
RustCooling/
├── Cargo.toml                  # Package metadata (v1.0.1), dual [[bin]] targets, dependencies
├── build.rs                    # Compiles ui/app.slint via slint-build + embeds Windows icon/resources
├── src/
│   ├── main.rs                 # Thin GUI entry point: CLI parsing, mode dispatch -> app::* / gui::*
│   ├── cli_main.rs             # Thin CLI/TUI entry point: CLI parsing, mode dispatch -> app::*
│   ├── app/
│   │   └── mod.rs              # Shared orchestration: run_stop, run_status, run_daemon, run_tui, signal handlers
│   ├── config/
│   │   └── mod.rs              # AppConfig, typed enums (DisplayMode, TempSource, AutostartMode), XDG persistence
│   ├── protocol/
│   │   ├── mod.rs
│   │   └── packet.rs           # 64-byte frame builder, 65-byte HID report (0x00 Report ID), checksum
│   ├── hid/
│   │   ├── mod.rs
│   │   └── device.rs           # DeviceManager (hidapi wrapper, reconnects, CMD_SHOW on Drop)
│   ├── telemetry/
│   │   ├── mod.rs              # TelemetryProvider trait, CpuMetrics, shared select_temperature()
│   │   ├── linux.rs            # LinuxTelemetry: cached /sys/class/hwmon paths + /proc/stat CPU load
│   │   ├── windows.rs          # WindowsTelemetry: WinRing0 MSR + sysinfo ACPI fallback
│   │   └── driver.rs           # Windows Ring 0 driver (WinRing0x64.sys) SCM installer & MSR reader
│   ├── service/
│   │   ├── mod.rs              # MonitorService worker thread, TempSmoother (EMA + hysteresis), roller animation
│   │   ├── lifecycle.rs        # Daemon PID file management, stop_daemon(), spawn_daemon()
│   │   ├── autostart.rs        # Windows Registry (auto_launch) & Linux XDG autostart .desktop generator
│   │   └── single_instance.rs  # Single-instance lock for GUI
│   ├── platform/
│   │   └── mod.rs              # OS utilities: open_path_or_url, is_headless_environment, trim_process_memory, udev setup, Win32 focus
│   ├── gui/
│   │   ├── mod.rs              # Slint + winit setup, system tray integration, UI callbacks, 250ms sync timer
│   │   ├── window.rs           # show_and_focus_window, hide_window_to_tray, center_window_on_screen, sync_ui_from_config
│   │   └── translations.rs     # apply_translations() binding I18n strings to MainWindow properties
│   ├── tray/
│   │   └── mod.rs              # SystemTray (tray-icon + muda), Windows dark menu hook, RGBA/PE icon loading
│   ├── tui/
│   │   └── mod.rs              # TuiApp (ratatui + crossterm), VecDeque sparklines, interactive settings
│   └── i18n/
│       └── mod.rs              # I18n singleton loading embedded JSON translations (en, ru, zh, de, fr)
├── ui/
│   ├── app.slint               # MainWindow shell, title bar, properties, callbacks, view router
│   ├── components/
│   │   └── widgets.slint       # Reusable UI primitives: AppButton, SelectPill, SettingHexInput, SettingSlider
│   └── views/
│       ├── activation_view.slint # First-run setup wizard (language + WinRing0 UAC / Linux udev)
│       ├── monitor_view.slint    # Live telemetry dashboard card + connection status
│       └── settings_view.slint   # Scrollable settings cards (mode, interval, smoothing, source, lang, VID/PID)
├── i18n/                       # Embedded JSON localization files (en, ru, zh, de, fr)
├── assets/                     # Fonts (Unbounded, NotoSansSC), icons, WinRing0x64.sys
├── packaging/                  # .deb, .rpm, Arch/AUR PKGBUILD, Linux .desktop/.service/udev rules
└── .github/workflows/          # Release CI triggered on `v*` tags (AppImage, .deb, .rpm, .exe)
```

---

## 2. Hardware Identification & USB HID Protocol

- **Vendor ID (VID):** `0x1A86` (QinHeng Electronics / WCH)
- **Product ID (PID):** `0xE317`
- **Device Class:** USB HID (Human Interface Device)
- **Report Length:** 64 bytes (`hidapi` expects 65 bytes with leading Report ID `0x00`).
- **I/O Mode:** Synchronous I/O (`DeviceManager` in `src/hid/device.rs`).

### Display Characteristics
The ID-COOLING FX pump cap houses a microcontroller driving a **2-digit 7-segment LED display** with a fixed static Celsius (°C) indicator.
- The hardware controller **only physically renders command `0x01`** (`Command::Temperature`).
- Opcodes `0x02` and `0x03` were legacy vendor placeholders and do not render distinct metrics. All telemetry modes (`DisplayMode::Temp`, `DisplayMode::Load`) route values through `CMD_TEMPERATURE` (`0x01`).

### Frame Format (64 Bytes)

| Byte(s) | Field Name | Value / Description |
| :--- | :--- | :--- |
| `0` | Header 1 | `0x55` |
| `1` | Header 2 | `0xBB` |
| `2` | Data Length | `0x02` |
| `3` | Command (`cmd`) | `0x01` (`Temperature`) or `0x04` (`Show`) |
| `4` | Value High (`valHi`) | `(value >> 8) & 0xFF` |
| `5` | Value Low (`valLo`) | `value & 0xFF` |
| `6` | Checksum (`cksum`) | `(byte[0] + byte[1] + byte[2] + byte[3] + byte[4] + byte[5]) & 0xFF` |
| `7..63` | Padding | 57 zero bytes (`0x00`) |

---

## 3. Data & Control Flow

1. **Background Worker (`MonitorService` in `src/service/mod.rs`):**
   - Spawns a dedicated thread (high priority on Windows).
   - Opens the HID device via `DeviceManager`, sends `CMD_SHOW(1)` on connect, and polls `TelemetryProvider::update()`.
   - In `DisplayMode::Temp`, passes raw temperature through `TempSmoother` (EMA + hysteresis deadband).
   - Optionally interpolates transitions in 50 ms steps (`render_animated_metric`) and publishes state to `MonitorState`.
   - On shutdown, sends `CMD_SHOW(0)` unless `leave_screen_on()` was called (e.g. when handing off to `--daemon`).
2. **Daemon Handoff (`src/app/mod.rs` + `src/service/lifecycle.rs`):**
   - Closing the GUI (without tray) or exiting TUI with `Q`/`Esc`/`SIGHUP` stops the local `MonitorService` with `leave_screen_on()` and spawns a detached `--daemon` process (~2 MB RAM).
   - `--stop` stops the daemon via PID file and opens the HID device directly to send `CMD_SHOW(0)`.

---

## 4. Telemetry Architecture

- **Linux (`src/telemetry/linux.rs`):**
  - Discovers `/sys/class/hwmon/hwmon*/temp*_input` matching known CPU drivers (`coretemp`, `k10temp`, `zenpower`, `cpu_thermal`, `soc_thermal`), caches paths in `cached_paths`, and falls back to `/sys/class/thermal`.
  - Computes CPU load from `/proc/stat` deltas.
  - Unprivileged USB HID access is enabled via `packaging/linux/99-idcooling.rules`.
- **Windows (`src/telemetry/windows.rs` & `driver.rs`):**
  - Dynamically loads embedded `assets/driver/WinRing0x64.sys` via Windows SCM (`WinRing0_1_2_0`) to read MSRs (TjMax `0x1A2`, thermal status `0x19C` / `0x1B1`), unloading on exit.
  - Falls back to `sysinfo` ACPI thermal zones if Ring 0 is unavailable.
- **Shared Aggregation:** Both platforms use `telemetry::select_temperature(TempSource, ...)` in `src/telemetry/mod.rs`.

---

## 5. UI Architecture & Memory Optimization Rules

1. **Deferred Window Surface Initialization:**
   - When launched with `--minimized`, **never** invoke `w.show()` before the user explicitly requests the window from the tray.
   - Initializing FemtoVG/EGL loads GPU drivers (~50–80 MB RSS). Keeping the surface uninitialized in tray mode keeps RSS at **~20–25 MB**.
2. **System Tray & GTK on Linux:**
   - `tray-icon` and `muda` are configured with `default-features = false`.
   - On Linux, `tray-icon` uses `libappindicator3`, which requires `gtk::init()` at GUI startup and `gtk::events_pending()` / `gtk::main_iteration_do(false)` inside the 250 ms UI timer (`src/gui/mod.rs`). Windows and `rustcooling-cli` have zero GTK dependency.
3. **UI Timer Frequency:**
   - The Slint UI sync timer runs at **250 ms** with property deduplication (`Cell`/`RefCell`) to keep idle CPU usage near 0%.
4. **Dimensions & Localization:**
   - Window size: **360 × 360 px** (title bar 44 px + content views).
   - Languages: `en`, `ru`, `zh`, `de`, `fr` (loaded from `i18n/*.json`).

---

## 6. Build, Test & Release Conventions

- **Lint & Tests:** Always verify changes with:
  ```bash
  cargo clippy --all-targets -- -D warnings
  cargo test
  ```
- **Version Sync:** `i18n::tests::test_all_translations_load_properly` asserts that `about_title` in every `i18n/*.json` matches `format!("RustCooling v{}", env!("CARGO_PKG_VERSION"))`. Always update `Cargo.toml`, `i18n/*.json`, `ui/app.slint`, and `packaging/*` together.
- **Release Pipeline:** Pushing a git tag `vX.Y.Z` triggers `.github/workflows/release.yml`, producing Windows `.exe`, Linux GUI/TUI `.AppImage`, `.deb`, and `.rpm` artifacts.


---

## Documentation & Release Standards

### `README.md` Structure
All updates to `README.md` must preserve the unified section order:
1. Title, badges (`Version`, `License`, `Rust`, `Slint`), and one-line summary
2. `## Overview`
3. `## Features`
4. `## Installation` (Prebuilt Releases + Building from Source)
5. `## Usage`
6. `## Project Structure`
7. `## License`

Every documented feature, udev rule, RAM figure, and file path must match the actual codebase.

### Version Sync Checklist
When bumping version `X.Y.Z`, update all of the following atomically:
- `Cargo.toml` (`version = "X.Y.Z"`) and `Cargo.lock`
- `i18n/{de,en,fr,ru,zh}.json` (`about_title`)
- `ui/app.slint` (`tr_about_title`)
- `packaging/arch/PKGBUILD`, `packaging/aur/PKGBUILD`, `packaging/deb/build_deb.sh`, `packaging/rpm/build_rpm.sh`
- `README.md`, `CHANGELOG.md`, `RELEASE_NOTES.md`

### Release Format & Workflow
- **Tag:** `vX.Y.Z`
- **Release Title:** `RustCooling vX.Y.Z`
- **Release Notes File:** `RELEASE_NOTES.md` (with `Highlights`, `Bug Fixes`, `Documentation & Cleanup`, `Full Changelog`).
- **Verification before release:** `cargo clippy --all-targets -- -D warnings && cargo test`.
