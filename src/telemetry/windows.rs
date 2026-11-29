use super::driver::{read_physical_temperatures, DriverHandle};
use super::{select_temperature, CpuMetrics, TelemetryProvider};
use crate::config::TempSource;
use sysinfo::{Components, CpuRefreshKind, RefreshKind, System};

pub struct WindowsTelemetry {
    system: System,
    components: Components,
    driver_handle: Option<DriverHandle>,
    metrics: CpuMetrics,
    temp_source: TempSource,
}

impl WindowsTelemetry {
    pub fn new() -> Self {
        let mut sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing().with_cpu_usage()),
        );
        sys.refresh_cpu_usage();
        let comps = Components::new();
        let drv = DriverHandle::open();

        Self {
            system: sys,
            components: comps,
            driver_handle: drv,
            metrics: CpuMetrics::default(),
            temp_source: TempSource::Package,
        }
    }
}

impl Default for WindowsTelemetry {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetryProvider for WindowsTelemetry {
    fn set_temp_source(&mut self, source: TempSource) {
        self.temp_source = source;
    }

    fn update(&mut self) {
        // 1. Refresh OS CPU usage (works without admin rights via sysinfo)
        self.system
            .refresh_cpu_specifics(CpuRefreshKind::nothing().with_cpu_usage());
        let load = self.system.global_cpu_usage().clamp(0.0, 100.0);
        self.metrics.load_percent = Some(load);

        // 2. Read physical hardware digital thermal sensors via Ring 0 driver (LibreHardwareMonitor)
        if self.driver_handle.is_none() {
            self.driver_handle = DriverHandle::open();
        }

        let phys_temps = self
            .driver_handle
            .as_ref()
            .and_then(read_physical_temperatures);

        let mut package_temp: Option<f32> = None;
        let mut core0_temp: Option<f32> = None;
        let mut core_temps: Vec<f32> = Vec::new();

        if let Some(p) = phys_temps {
            package_temp = p.package;
            core0_temp = p.core0;
            core_temps = p.core_temps;
        } else {
            // Fallback to sysinfo components if exposed by ACPI (e.g. laptops, AMD systems)
            // Polled lazily ONLY when physical hardware telemetry is unavailable
            if self.components.is_empty() {
                self.components.refresh(true);
            } else {
                self.components.refresh(false);
            }

            for component in self.components.iter() {
                let label = component.label().to_lowercase();
                if let Some(temp) = component.temperature() {
                    if (25.0..=115.0).contains(&temp) {
                        if label.contains("package") || label.contains("tctl") || label.contains("tdie")
                        {
                            if package_temp.is_none() || temp > package_temp.unwrap() {
                                package_temp = Some(temp);
                            }
                        } else if label.contains("core 0")
                            || label.contains("core #0")
                            || label.contains("cpu core #0")
                        {
                            core0_temp = Some(temp);
                            core_temps.push(temp);
                        } else if label.contains("core") || label.contains("cpu") {
                            core_temps.push(temp);
                        }
                    }
                }
            }
        }

        self.metrics.load_percent = Some(load);

        let chosen_temp = select_temperature(
            self.temp_source,
            package_temp,
            core0_temp,
            &core_temps,
        );

        self.metrics.temperature = chosen_temp.map(|t| t.round());
    }

    fn get_metrics(&self) -> CpuMetrics {
        self.metrics.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inspect_windows_metrics() {
        let mut t = WindowsTelemetry::new();
        println!("CPUs count: {}", t.system.cpus().len());
        for (i, cpu) in t.system.cpus().iter().enumerate() {
            println!("CPU {}: usage={:.1}%", i, cpu.cpu_usage());
        }
        for src in &[
            TempSource::Package,
            TempSource::Core0,
            TempSource::Avg,
            TempSource::Max,
        ] {
            t.set_temp_source(*src);
            t.update();
            let m = t.get_metrics();
            println!(
                "Source {:?}: Temp={:?}°C, Load={:?}%",
                src, m.temperature, m.load_percent
            );
        }
    }
}
