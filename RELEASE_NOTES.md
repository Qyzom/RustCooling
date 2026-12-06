## RustCooling v1.0.2

### Highlights
- Standardized documentation, `AGENTS.md` release rules, and `CHANGELOG.md`.
- Fixed Linux packaging (`rustcooling.service`, `.deb` runtime dependencies, AUR `PKGBUILD` & `.SRCINFO`, `uninstall.sh`).

### Bug Fixes
- Allow Dock/WM Quit requests to close cleanly and ensure tray `Exit` terminates the process reliably on Wayland.
- Preserve `AutostartMode::Daemon` when saving settings in the GUI instead of overwriting it with `Gui`.
- Check actual udev hardware access on Linux during "Reset to Defaults" in the GUI.
- Localize the `"Continue (Sensors fallback)"` button in all 5 `i18n/*.json` bundles.
- Avoid potential panic on non-UTF-8 Windows executable paths in `request_elevation_install()`.
- Recover gracefully from poisoned `RwLock` in `I18n` and remove unused Windows imports in `single_instance.rs`.

### Documentation & Cleanup
- Remove no-op `drag_move` / `drag_end` callbacks and redundant `load_percent` assignment in `WindowsTelemetry::update()`.
- Align daemon RAM metrics and udev rule documentation in `README.md`.

**Full Changelog**: https://github.com/Qyzom/RustCooling/compare/v1.0.1...v1.0.2
