<div align="center">

<img src="assets/icons/logo_256.png" alt="RustCooling Logo" width="96" />

# RustCooling

[![Version](https://img.shields.io/badge/Version-v1.0.2-blue.svg)](https://github.com/Qyzom/RustCooling/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021_Edition-orange.svg)](https://www.rust-lang.org/)
[![Slint](https://img.shields.io/badge/UI-Slint-blueviolet.svg)](https://slint.dev/)

Ultra-lightweight LCD display driver & controller for **ID-COOLING FX & FROZN** Temp Display coolers (`VID: 0x1A86, PID: 0xE317`).

<br/>

<img src="images/1.png" alt="RustCooling Main Screen" width="280"/>

</div>

---

## Overview

**RustCooling** is a cross-platform (Linux & Windows) native Rust replacement for the vendor's Electron/WPF utility. It provides a Slint GUI (`RustCooling`), an interactive Ratatui TUI and headless daemon (`rustcooling-cli`), and system tray integration with minimal memory footprint (~2–4 MB RSS in daemon mode).

---

## Features

- **Real-Time HID LCD Telemetry:** Streams CPU temperature (`°C`), CPU load (`%`), and idle/bar animations over USB HID (`0x1A86:0xE317`).
- **Three Modes in Two Binaries:**
  - `RustCooling`: Slint desktop GUI + `tray-icon` / `ksni` system tray.
  - `rustcooling-cli --tui`: Interactive terminal UI (`ratatui`).
  - `rustcooling-cli --daemon` / `RustCooling --daemon`: Headless background service (~2–4 MB RSS).
- **Hardware Telemetry Backends:** Linux `hwmon`/`sysfs` + `sysinfo`; Windows `LibreHardwareMonitor` Ring-0 driver with `sysinfo` fallback.
- **5-Language Localization (`i18n`):** English, Russian, German, French, and Chinese.
- **Temperature Smoothing & Custom VID/PID:** Configurable hysteresis, polling interval (`100–3000 ms`), and custom USB VID/PID.

---

## Installation

### Prebuilt Releases

Download AppImage, `.deb`, `.rpm`, or Windows `.exe` from [**Releases**](https://github.com/Qyzom/RustCooling/releases/latest).

On Linux, install the udev rules (`packaging/linux/99-idcooling.rules`) if not using `.deb`/`.rpm`:
```udev
SUBSYSTEM=="usb", ATTRS{idVendor}=="1a86", ATTRS{idProduct}=="e317", MODE="0666"
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1a86", ATTRS{idProduct}=="e317", MODE="0666"
```

### Building from Source

```bash
cargo build --release --locked
```

---

## Usage

```bash
# Launch GUI
./target/release/RustCooling

# Launch interactive TUI
./target/release/rustcooling-cli --tui

# Run headless daemon
./target/release/rustcooling-cli --daemon
```

---

## Project Structure

```text
RustCooling/
├── .github/workflows/release.yml      # Multi-platform CI & release pipeline
├── assets/                            # Fonts, icons, desktop assets
├── i18n/                              # 5-language JSON bundles (en, ru, de, fr, zh)
├── packaging/                         # Arch, AUR, DEB, RPM, systemd & udev rules
├── src/
│   ├── app/                           # Shared daemon & CLI orchestration
│   ├── config/                        # TOML/JSON config & smoothing
│   ├── gui/                           # Slint GUI & tray callbacks
│   ├── hid/                           # hidapi device transport
│   ├── i18n/                          # Localization loader
│   ├── platform/                      # Linux udev & Windows elevation helpers
│   ├── protocol/                      # USB HID packet encoder
│   ├── service/                       # Autostart & single-instance lock
│   ├── telemetry/                     # Linux hwmon & Windows Ring-0/sysinfo
│   ├── tui/                           # Ratatui terminal UI
│   ├── cli_main.rs                    # rustcooling-cli entry point
│   └── main.rs                        # RustCooling GUI entry point
├── ui/                                # Slint UI components & views
├── CHANGELOG.md
├── RELEASE_NOTES.md
├── AGENTS.md
├── README.md
└── LICENSE
```

---

## License

MIT License — see [LICENSE](LICENSE) for details.
