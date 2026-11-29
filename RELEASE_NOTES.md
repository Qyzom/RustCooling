### What's New in 1.0.1
- **Modular Architecture:** Split monolithic `src/main.rs` and `ui/app.slint` into clean domain modules (`app/`, `gui/`, `platform/`, `ui/components/`, `ui/views/`) and eliminated code duplication between `RustCooling` and `rustcooling-cli`.
- **True Deferred OpenGL Init (`--minimized`):** Removed premature `w.show()` on minimized startup so FemtoVG/EGL GPU shaders are not loaded until the window is explicitly opened from the tray.
- **250 ms UI Timer:** Aligned periodic GUI telemetry & tray event polling to 250 ms as designed.
- **Bug Fixes & Type Safety:** Fixed `rustcooling-cli --stop` not powering off the LCD screen, made Linux TUI `SIGHUP`/`SIGTERM` daemon handoff async-signal-safe, replaced `Vec::remove(0)` with `VecDeque` in TUI sparklines, and introduced strongly-typed enums (`DisplayMode`, `TempSource`, `AutostartMode`) in `AppConfig`.
- **Documentation:** Updated `AGENTS.md` with a complete codebase & architecture map.

[Full Changelog](https://github.com/Qyzom/RustCooling/commits/main)

### Release Assets
- **`RustCooling-1.0.1.exe`** — Standalone GUI executable for Windows 10/11 x64.
- **`RustCooling-GUI-1.0.1.AppImage`** — Standalone GUI AppImage for Linux x86_64.
- **`RustCooling-TUI-1.0.1.AppImage`** — Standalone terminal TUI & CLI AppImage for Linux x86_64.
- **`RustCooling-GUI-1.0.1.deb`** — Native Debian / Ubuntu GUI package.
- **`RustCooling-TUI-1.0.1.deb`** — Native Debian / Ubuntu TUI/CLI package.
- **`RustCooling-GUI-1.0.1.rpm`** — Native Fedora / RHEL GUI package.
- **`RustCooling-TUI-1.0.1.rpm`** — Native Fedora / RHEL TUI/CLI package.
