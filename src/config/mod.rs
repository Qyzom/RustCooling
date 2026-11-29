use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::path::PathBuf;
use std::str::FromStr;

/// Active telemetry metric shown on the cooler LCD display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayMode {
    #[default]
    Temp,
    Load,
}

impl DisplayMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Temp => "temp",
            Self::Load => "load",
        }
    }
}

impl fmt::Display for DisplayMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for DisplayMode {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "load" => Ok(Self::Load),
            "temp" => Ok(Self::Temp),
            _ => Err(()),
        }
    }
}

/// CPU temperature sensor aggregation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TempSource {
    #[default]
    Package,
    Core0,
    Avg,
    Max,
}

impl TempSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Package => "package",
            Self::Core0 => "core0",
            Self::Avg => "avg",
            Self::Max => "max",
        }
    }
}

impl fmt::Display for TempSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for TempSource {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "package" => Ok(Self::Package),
            "core0" => Ok(Self::Core0),
            "avg" => Ok(Self::Avg),
            "max" => Ok(Self::Max),
            _ => Err(()),
        }
    }
}

/// Autostart launch mode on system login.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AutostartMode {
    #[default]
    None,
    Daemon,
    Gui,
}

impl AutostartMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Daemon => "daemon",
            Self::Gui => "gui",
        }
    }
}

impl fmt::Display for AutostartMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AutostartMode {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "none" => Ok(Self::None),
            "daemon" => Ok(Self::Daemon),
            "gui" => Ok(Self::Gui),
            _ => Err(()),
        }
    }
}

/// Persistent application configuration stored in the standard XDG / OS config directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Whether the application launches automatically on system login.
    #[serde(default)]
    pub auto_start: bool,
    /// Refresh interval for screen updates in milliseconds (100–3000 ms).
    #[serde(default = "default_interval")]
    pub update_interval_ms: u64,
    /// Active telemetry metric shown on pump screen.
    #[serde(default)]
    pub display_mode: DisplayMode,
    /// CPU temperature source sensor.
    #[serde(default)]
    pub temp_source: TempSource,
    /// Whether transition animation is enabled (roller effect with 50 ms tick).
    #[serde(default)]
    pub animation_enabled: bool,
    /// UI language code: "en", "ru", "zh", "de", "fr".
    #[serde(default = "default_language")]
    pub language: String,
    /// USB Vendor ID of the target display controller (default: 0x1A86).
    #[serde(default = "default_vid")]
    pub custom_vid: u16,
    /// USB Product ID of the target display controller (default: 0xE317).
    #[serde(default = "default_pid")]
    pub custom_pid: u16,
    /// Temperature smoothing threshold in degrees C (0 = Off, 1-5 = hysteresis / deadband).
    #[serde(default = "default_temp_smoothing")]
    pub temp_smoothing: u32,
    /// Whether the first-run activation / setup wizard was completed.
    #[serde(default)]
    pub first_run_completed: bool,
    /// Autostart mode: "none", "daemon", "gui".
    #[serde(default)]
    pub autostart_mode: AutostartMode,
    /// Whether system tray icon is enabled.
    #[serde(default = "default_true")]
    pub show_tray: bool,
}

fn default_true() -> bool {
    true
}

fn default_temp_smoothing() -> u32 {
    1
}

fn default_interval() -> u64 {
    300
}

fn default_language() -> String {
    "en".to_string()
}

fn default_vid() -> u16 {
    0x1A86
}

fn default_pid() -> u16 {
    0xE317
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            auto_start: false,
            update_interval_ms: default_interval(),
            display_mode: DisplayMode::Temp,
            temp_source: TempSource::Package,
            animation_enabled: false,
            language: default_language(),
            custom_vid: default_vid(),
            custom_pid: default_pid(),
            temp_smoothing: default_temp_smoothing(),
            first_run_completed: false,
            autostart_mode: AutostartMode::None,
            show_tray: true,
        }
    }
}

impl AppConfig {
    pub fn app_flavor() -> &'static str {
        let exe_name = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        if exe_name.contains("cli") || exe_name.contains("tui") {
            "tui"
        } else {
            "gui"
        }
    }

    pub fn config_dir() -> PathBuf {
        Self::config_dir_for(Self::app_flavor())
    }

    pub fn config_dir_for(flavor: &str) -> PathBuf {
        let dir_name = if flavor == "tui" {
            "RustCooling-tui"
        } else {
            "RustCooling-gui"
        };

        #[cfg(windows)]
        {
            if let Ok(exe_path) = std::env::current_exe() {
                if let Some(parent) = exe_path.parent() {
                    return parent.to_path_buf();
                }
            }
            let mut path = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
            path.push(dir_name);
            let _ = fs::create_dir_all(&path);
            path
        }

        #[cfg(not(windows))]
        {
            let mut path = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
            path.push(dir_name);
            let _ = fs::create_dir_all(&path);
            path
        }
    }

    fn config_path() -> PathBuf {
        let mut path = Self::config_dir();
        path.push("config.json");
        path
    }

    pub fn load() -> Self {
        let path = Self::config_path();

        // One-time migration from legacy "RustCooling" or "rust-cooling" directory if needed
        if !path.exists() {
            if let Some(mut old_dir) = dirs::config_dir() {
                old_dir.push("RustCooling");
                let old_file = old_dir.join("config.json");
                if old_file.exists() {
                    let _ = fs::copy(&old_file, &path);
                } else if let Some(mut old_legacy) = dirs::config_dir() {
                    old_legacy.push("rust-cooling");
                    let legacy_file = old_legacy.join("config.json");
                    if legacy_file.exists() {
                        let _ = fs::copy(&legacy_file, &path);
                    }
                }
            }
        }

        if path.exists() {
            if let Ok(data) = fs::read_to_string(&path) {
                if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&data) {
                    cfg.normalize();
                    return cfg;
                }
            }
        }

        let default_cfg = Self::default();
        let _ = default_cfg.save();
        default_cfg
    }

    pub fn normalize(&mut self) {
        self.update_interval_ms = self.update_interval_ms.clamp(100, 3000);
        self.temp_smoothing = self.temp_smoothing.min(5);
        if self.language.is_empty() {
            self.language = "en".to_string();
        }
        if self.autostart_mode == AutostartMode::None && self.auto_start {
            self.autostart_mode = AutostartMode::Gui;
        } else if self.autostart_mode != AutostartMode::None {
            self.auto_start = true;
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let data = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, data).map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.display_mode, DisplayMode::Temp);
        assert_eq!(cfg.temp_source, TempSource::Package);
        assert_eq!(cfg.autostart_mode, AutostartMode::None);
        assert_eq!(cfg.update_interval_ms, 300);
        assert_eq!(cfg.temp_smoothing, 1);
        assert_eq!(cfg.custom_vid, 0x1A86);
        assert_eq!(cfg.custom_pid, 0xE317);
    }

    #[test]
    fn test_config_serde_roundtrip_and_normalize() {
        let json = r#"{
            "display_mode": "load",
            "temp_source": "max",
            "update_interval_ms": 50,
            "temp_smoothing": 99,
            "autostart_mode": "daemon"
        }"#;
        let mut cfg: AppConfig = serde_json::from_str(json).unwrap();
        cfg.normalize();
        assert_eq!(cfg.display_mode, DisplayMode::Load);
        assert_eq!(cfg.temp_source, TempSource::Max);
        assert_eq!(cfg.update_interval_ms, 100);
        assert_eq!(cfg.temp_smoothing, 5);
        assert_eq!(cfg.autostart_mode, AutostartMode::Daemon);
        assert!(cfg.auto_start);
    }

    #[test]
    fn test_config_dir_valid() {
        let dir = AppConfig::config_dir();
        assert!(!dir.as_os_str().is_empty());
    }
}
