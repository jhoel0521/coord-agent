//! Medidas de la PC.

use std::collections::VecDeque;
use std::sync::Mutex;

use serde::Serialize;
#[cfg(any(windows, test))]
use serde_json::Value;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

use crate::os;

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
    let mut sampler = Sampler::new();
    let own = std::process::id();
    let used_mb = used_mb(&mut sampler.0, |system, pid| descends(system, pid, own));
    Machine { host: sampler.host(), used_mb }
}

/// Mide la PC varias veces sin volver a empezar.
pub struct Sampler(pub System);

impl Sampler {
    pub fn new() -> Self {
        // En estos tres sistemas nunca devuelve error.
        let mut system = System::new().expect("No se puede medir esta PC");
        // El uso de CPU se calcula entre dos lecturas.
        system.refresh_cpu_usage();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        Sampler(system)
    }

    pub fn host(&mut self) -> Host {
        let system = &mut self.0;
        system.refresh_memory();
        system.refresh_cpu_usage();
        let cpu_pct = system.global_cpu_usage();
        static SENSOR: Mutex<Sensor> = Mutex::new(Sensor::new());
        let temp_c = SENSOR.lock().ok().and_then(|mut s| s.accept(os::read_temp(), cpu_pct));
        Host {
            os: std::env::consts::OS.into(),
            ram_total_mb: system.total_memory() / 1_048_576,
            ram_free_mb: simulated_free_mb().unwrap_or(system.available_memory() / 1_048_576),
            cpu_threads: std::thread::available_parallelism().map_or(1, |n| n.get() as u32),
            cpu_pct,
            temp_c,
        }
    }
}

/// Solo para las pruebas: nunca se llena la memoria de la PC para probar el corte.
/// El binario publicado no lo lee.
fn simulated_free_mb() -> Option<u64> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let file = std::env::var_os("COORD_SIM_RAM_FILE")?;
    std::fs::read_to_string(file).ok()?.trim().parse().ok()
}

fn refresh_processes(system: &mut System) {
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_memory().without_tasks(),
    );
}

/// ¿`pid` es `root` o desciende de él?
pub fn descends(system: &System, pid: u32, root: u32) -> bool {
    let mut current = sysinfo::Pid::from_u32(pid);
    // El tope evita ciclos por números de proceso reutilizados.
    for _ in 0..64 {
        if current.as_u32() == root {
            return true;
        }
        match system.process(current).and_then(|p| p.parent()) {
            Some(parent) => current = parent,
            None => return false,
        }
    }
    false
}

/// Los procesos que cumplen `mine` y no terminaron.
#[cfg(unix)]
pub fn living(system: &mut System, mine: impl Fn(&System, u32) -> bool) -> Vec<u32> {
    refresh_processes(system);
    system
        .processes()
        .iter()
        .filter(|(_, p)| p.status() != sysinfo::ProcessStatus::Zombie)
        .map(|(pid, _)| pid.as_u32())
        .filter(|pid| mine(system, *pid))
        .collect()
}

/// Cuándo empezó un proceso, por el reloj de la PC.
#[cfg(not(target_os = "linux"))]
pub fn start_time(pid: u32) -> Option<u64> {
    let mut system = System::new().ok()?;
    let pid = sysinfo::Pid::from_u32(pid);
    system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    Some(system.process(pid)?.start_time())
}

/// Suma la RAM de los procesos que cumplen `mine`.
pub fn used_mb(system: &mut System, mine: impl Fn(&System, u32) -> bool) -> u64 {
    refresh_processes(system);
    let bytes: u64 = system
        .processes()
        .iter()
        .filter(|(pid, _)| mine(system, pid.as_u32()))
        .map(|(pid, process)| os::proportional(pid.as_u32()).unwrap_or_else(|| process.memory()))
        .sum();
    bytes / 1_048_576
}

/// Descarta las lecturas imposibles y las que no cambian aunque la CPU sí.
struct Sensor {
    last: VecDeque<(f32, f32)>,
    stuck: Option<f32>,
}

impl Sensor {
    const fn new() -> Self {
        Sensor { last: VecDeque::new(), stuck: None }
    }

    fn accept(&mut self, temp: Option<f32>, cpu_pct: f32) -> Option<f32> {
        let temp = temp.filter(|t| (25.0..=115.0).contains(t))?;
        if self.stuck == Some(temp) {
            return None;
        }
        self.stuck = None;
        self.last.push_back((temp, cpu_pct));
        if self.last.len() > 5 {
            self.last.pop_front();
        }
        let same = self.last.iter().all(|(t, _)| *t == temp);
        let low = self.last.iter().map(|(_, c)| *c).fold(f32::MAX, f32::min);
        let high = self.last.iter().map(|(_, c)| *c).fold(f32::MIN, f32::max);
        if self.last.len() == 5 && same && high - low >= 30.0 {
            self.stuck = Some(temp);
            return None;
        }
        Some(temp)
    }
}

/// La mayor de la CPU. Algunos Ryzen suman de 10 a 27 °C a `Tctl`; si hay `Tdie`, esa es la real.
#[cfg(any(target_os = "linux", test))]
pub fn cpu_temp<'a>(sensors: impl Iterator<Item = (&'a str, f32)>) -> Option<f32> {
    let cpu: Vec<_> = sensors.filter(|(label, t)| is_cpu_sensor(label) && t.is_finite()).collect();
    let has = |label: &str, name: &str| label.to_ascii_lowercase().contains(name);
    let real = cpu.iter().any(|(label, _)| has(label, "tdie"));
    cpu.iter().filter(|(label, _)| !(real && has(label, "tctl"))).map(|(_, t)| *t).reduce(f32::max)
}

#[cfg(any(target_os = "linux", test))]
fn is_cpu_sensor(label: &str) -> bool {
    let label = label.to_ascii_lowercase();
    ["coretemp", "k10temp", "zenpower", "cpu", "tctl", "package"].iter().any(|n| label.contains(n))
}

/// La temperatura de la CPU en el `data.json` de LibreHardwareMonitor: la mayor de sus sensores.
#[cfg(any(windows, test))]
pub fn libre_hardware_temp(tree: &Value) -> Option<f32> {
    fn walk(node: &Value, in_cpu: bool, in_temps: bool, found: &mut Vec<f32>) {
        let text = node["Text"].as_str().unwrap_or_default();
        let in_cpu = in_cpu || node["ImageURL"].as_str().is_some_and(|url| url.ends_with("cpu.png"));
        let value = node["Value"].as_str().unwrap_or_default();
        // «Distance to TjMax» dice cuánto falta para el límite, no la temperatura.
        if in_cpu && in_temps && value.contains("°C") && !text.contains("Distance") {
            let number = value.split('°').next().unwrap_or_default().trim().replace(',', ".");
            found.extend(number.parse::<f32>().ok().filter(|t| t.is_finite()));
        }
        let in_temps = in_temps || text == "Temperatures";
        for child in node["Children"].as_array().into_iter().flatten() {
            walk(child, in_cpu, in_temps, found);
        }
    }
    let mut found = Vec::new();
    walk(tree, false, false, &mut found);
    found.into_iter().reduce(f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn impossible_temperature_is_discarded() {
        let mut sensor = Sensor::new();
        for temp in [-1.0, 0.0, 20.0, 24.9, 115.1, 255.0, f32::NAN] {
            assert_eq!(sensor.accept(Some(temp), 50.0), None, "{temp}");
        }
        assert_eq!(sensor.accept(Some(25.0), 50.0), Some(25.0));
        assert_eq!(sensor.accept(None, 50.0), None);
    }

    #[test]
    fn fixed_temperature_is_discarded_until_it_moves() {
        let mut sensor = Sensor::new();
        for cpu in [5.0, 10.0, 20.0, 30.0] {
            assert_eq!(sensor.accept(Some(28.0), cpu), Some(28.0));
        }
        assert_eq!(sensor.accept(Some(28.0), 40.0), None);
        assert_eq!(sensor.accept(Some(28.0), 40.0), None);
        assert_eq!(sensor.accept(Some(40.0), 90.0), Some(40.0));
    }

    #[test]
    fn steady_temperature_with_steady_cpu_is_kept() {
        let mut sensor = Sensor::new();
        for cpu in [5.0, 10.0, 34.0, 8.0, 12.0, 20.0, 6.0] {
            assert_eq!(sensor.accept(Some(45.0), cpu), Some(45.0));
        }
    }

    #[test]
    fn reads_libre_hardware_monitor() {
        let sensor = |text: &str, value: &str| json!({"Text": text, "Value": value, "Children": []});
        let hardware = |image: &str, sensors: Vec<Value>| {
            json!({"Text": "x", "ImageURL": image, "Children": [
                {"Text": "Temperatures", "Value": "", "Children": sensors},
                {"Text": "Load", "Value": "", "Children": [sensor("CPU Total", "99,0 %")]},
            ]})
        };
        let tree = |parts: Vec<Value>| json!({"Text": "Sensor", "Children": [{"Text": "PC-1", "Children": parts}]});
        let cpu = hardware(
            "images_icon/cpu.png",
            vec![
                sensor("CPU Core #1", "51,5 °C"),
                sensor("CPU Package", "63.0 °C"),
                sensor("CPU Core #1 Distance to TjMax", "90,0 °C"),
            ],
        );
        let gpu = hardware("images_icon/nvidia.png", vec![sensor("GPU Core", "80,0 °C")]);
        assert_eq!(libre_hardware_temp(&tree(vec![gpu.clone(), cpu])), Some(63.0));
        assert_eq!(libre_hardware_temp(&tree(vec![gpu])), None);
        assert_eq!(libre_hardware_temp(&json!({})), None);
    }

    #[test]
    fn reads_the_real_cpu_temperature() {
        let temp = |sensors: &[(&'static str, f32)]| cpu_temp(sensors.iter().copied());
        assert_eq!(temp(&[("k10temp Tctl", 90.0), ("k10temp Tdie", 63.0), ("nvme Composite", 70.0)]), Some(63.0));
        assert_eq!(temp(&[("k10temp Tctl", 46.5), ("amdgpu edge", 80.0)]), Some(46.5));
        assert_eq!(temp(&[("coretemp Package id 0", 61.0), ("coretemp Core 0", 58.0)]), Some(61.0));
        assert_eq!(temp(&[("acpitz temp1", 20.0), ("spd5118 temp1", 40.0)]), None);
    }

    #[test]
    fn only_cpu_sensors_count() {
        assert!(is_cpu_sensor("coretemp Package id 0") && is_cpu_sensor("k10temp Tctl"));
        assert!(!is_cpu_sensor("nvme Composite") && !is_cpu_sensor("amdgpu edge"));
    }
}
