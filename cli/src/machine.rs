//! Medidas de la PC. El grupo 7 completa `used_mb` y la temperatura.

use serde::Serialize;
use sysinfo::System;

/// El `host` del contrato: se serializa tal cual.
#[derive(Serialize, Clone, Debug)]
pub struct Host {
    pub os: String,
    pub ram_total_mb: u64,
    pub ram_free_mb: u64,
    pub cpu_threads: u32,
    pub cpu_pct: f32,
    pub temp_c: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct Machine {
    pub host: Host,
    /// RAM de `coord run` y sus descendientes.
    pub used_mb: u64,
}

pub fn sample() -> Machine {
    // En Windows y Linux nunca devuelve error.
    let mut system = System::new().expect("No se puede medir esta PC");
    system.refresh_memory();
    // El uso de CPU se calcula entre dos lecturas.
    system.refresh_cpu_usage();
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    system.refresh_cpu_usage();
    Machine {
        host: Host {
            os: std::env::consts::OS.into(),
            ram_total_mb: system.total_memory() / 1_048_576,
            ram_free_mb: system.available_memory() / 1_048_576,
            cpu_threads: std::thread::available_parallelism().map_or(1, |n| n.get() as u32),
            cpu_pct: system.global_cpu_usage(),
            temp_c: None,
        },
        used_mb: 0,
    }
}
