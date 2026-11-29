#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
pub mod driver;

use crate::config::TempSource;

#[derive(Debug, Clone, Default)]
pub struct CpuMetrics {
    pub temperature: Option<f32>,
    pub load_percent: Option<f32>,
}

pub trait TelemetryProvider: Send + Sync {
    fn update(&mut self);
    fn get_metrics(&self) -> CpuMetrics;
    fn set_temp_source(&mut self, _source: TempSource) {}
}

/// Selects and aggregates CPU temperature according to the configured `TempSource`.
pub fn select_temperature(
    source: TempSource,
    package: Option<f32>,
    core0: Option<f32>,
    cores: &[f32],
) -> Option<f32> {
    match source {
        TempSource::Core0 => core0.or_else(|| cores.first().copied()).or(package),
        TempSource::Avg => {
            if !cores.is_empty() {
                let sum: f32 = cores.iter().sum();
                Some((sum / cores.len() as f32).round())
            } else {
                package
            }
        }
        TempSource::Max => {
            if !cores.is_empty() {
                let max_val = cores.iter().copied().fold(f32::MIN, f32::max);
                Some(max_val.round())
            } else {
                package
            }
        }
        TempSource::Package => package.or_else(|| {
            if !cores.is_empty() {
                let max_val = cores.iter().copied().fold(f32::MIN, f32::max);
                Some(max_val.round())
            } else {
                None
            }
        }),
    }
}

pub fn create_telemetry_provider() -> Box<dyn TelemetryProvider> {
    #[cfg(target_os = "linux")]
    {
        Box::new(linux::LinuxTelemetry::new())
    }
    #[cfg(windows)]
    {
        Box::new(windows::WindowsTelemetry::new())
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        struct Dummy;
        impl TelemetryProvider for Dummy {
            fn update(&mut self) {}
            fn get_metrics(&self) -> CpuMetrics {
                CpuMetrics::default()
            }
        }
        Box::new(Dummy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_select_temperature_modes() {
        let cores = [40.0, 50.0, 60.0];
        assert_eq!(
            select_temperature(TempSource::Package, Some(55.0), Some(40.0), &cores),
            Some(55.0)
        );
        assert_eq!(
            select_temperature(TempSource::Core0, Some(55.0), Some(40.0), &cores),
            Some(40.0)
        );
        assert_eq!(
            select_temperature(TempSource::Avg, Some(55.0), Some(40.0), &cores),
            Some(50.0)
        );
        assert_eq!(
            select_temperature(TempSource::Max, Some(55.0), Some(40.0), &cores),
            Some(60.0)
        );
        // Fallback when package is missing
        assert_eq!(
            select_temperature(TempSource::Package, None, None, &cores),
            Some(60.0)
        );
    }
}
