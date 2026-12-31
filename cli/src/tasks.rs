//! Los programas que más usan, para el monitor. Solo salen nombres y usos.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::{machine, os};

/// Cuántos se mandan de los que más RAM usan, y otros tantos de los que más CPU.
const TOP: usize = 20;
const NAME_MAX: usize = 120;
/// Se muestran con este nombre, porque el ejecutable puede llamarse como su versión.
const AGENTS: [&str; 5] = ["claude", "codex", "opencode", "cursor", "gemini"];

#[derive(Serialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Tests,
    Agents,
    System,
    Apps,
}

/// Una línea del contrato.
#[derive(Serialize, PartialEq, Debug)]
pub struct Task {
    pub name: String,
    pub group: Group,
    pub count: usize,
    pub ram_mb: u64,
    pub cpu_pct: f64,
}

struct Process {
    pid: u32,
    /// El nombre del ejecutable, si se puede leer, y el del proceso.
    exe: Option<String>,
    name: String,
    in_test: bool,
    mine: bool,
    ram: u64,
    cpu_pct: f32,
}

/// Lee los procesos. La CPU sale de la diferencia con la lectura anterior de `system`.
pub fn refresh(system: &mut System) {
    let kind = ProcessRefreshKind::nothing()
        .with_memory()
        .with_cpu()
        .with_exe(UpdateKind::OnlyIfNotSet)
        .with_cmd(UpdateKind::OnlyIfNotSet)
        .with_user(UpdateKind::OnlyIfNotSet)
        .without_tasks();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
}

/// Hay que llamar dos veces antes a `refresh`.
pub fn list(system: &System) -> Vec<Task> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
    let user = system.process(sysinfo::Pid::from_u32(std::process::id())).and_then(|p| p.user_id());
    let runs: Vec<u32> = system
        .processes()
        .iter()
        .filter(|(_, p)| {
            let args: Vec<_> = p.cmd().iter().take(2).map(|a| a.to_string_lossy()).collect();
            is_test(&args, p.exe())
        })
        .map(|(pid, _)| pid.as_u32())
        .collect();
    let all = system
        .processes()
        .iter()
        .filter(|(_, p)| p.thread_kind().is_none())
        .map(|(pid, p)| Process {
            pid: pid.as_u32(),
            exe: p.exe().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()),
            name: p.name().to_string_lossy().into_owned(),
            in_test: runs.iter().any(|run| machine::descends(system, pid.as_u32(), *run)),
            mine: p.user_id().is_some() && p.user_id() == user,
            ram: p.memory(),
            cpu_pct: p.cpu_usage() / threads,
        })
        .collect();
    summarize(all, os::proportional)
}

/// ¿Es `coord run`?
fn is_test(args: &[impl AsRef<str>], exe: Option<&Path>) -> bool {
    let is_coord = |path: &Path| {
        path.file_name().is_some_and(|n| clean(&n.to_string_lossy()).trim_end_matches(".exe") == "coord")
    };
    args.get(1).is_some_and(|a| a.as_ref() == "run")
        && (exe.is_some_and(is_coord) || is_coord(Path::new(args[0].as_ref())))
}

/// Un nombre sin rutas ni nada que no se vea: `kworker/0:1` queda `kworker`.
fn clean(name: &str) -> String {
    let name = name.strip_suffix(" (deleted)").unwrap_or(name);
    let name = name.split(['/', '\\']).next().unwrap_or_default();
    name.chars().filter(|c| !c.is_control()).take(NAME_MAX).collect::<String>().trim().to_string()
}

fn classify(p: &Process) -> (Group, String) {
    let name = clean(&p.name);
    let shown = p.exe.as_deref().map(clean).filter(|n| !n.is_empty()).unwrap_or_else(|| name.clone());
    if p.in_test {
        return (Group::Tests, shown);
    }
    let agent = AGENTS.iter().find(|a| name.eq_ignore_ascii_case(a) || shown.eq_ignore_ascii_case(a));
    match agent {
        Some(agent) => (Group::Agents, agent.to_string()),
        None if p.mine => (Group::Apps, shown),
        None => (Group::System, shown),
    }
}

/// Suma por grupo y nombre, elige los que más usan y recién ahí mide su RAM con detalle, que cuesta.
fn summarize(all: Vec<Process>, proportional: impl Fn(u32) -> Option<u64>) -> Vec<Task> {
    #[derive(Default)]
    struct Line {
        processes: Vec<(u32, u64)>,
        ram: u64,
        cpu_pct: f32,
    }
    let mut lines: BTreeMap<(Group, String), Line> = BTreeMap::new();
    for process in all {
        let key = classify(&process);
        if key.1.is_empty() {
            continue;
        }
        let line = lines.entry(key).or_default();
        line.processes.push((process.pid, process.ram));
        line.ram += process.ram;
        line.cpu_pct += process.cpu_pct;
    }
    let mut lines: Vec<_> = lines.into_iter().collect();
    lines.sort_by(|a, b| b.1.ram.cmp(&a.1.ram));
    let rest = lines.split_off(TOP.min(lines.len()));
    let mut by_cpu: Vec<_> = lines.iter().map(|(_, l)| l.cpu_pct).collect();
    by_cpu.extend(rest.iter().map(|(_, l)| l.cpu_pct));
    by_cpu.sort_by(|a, b| b.total_cmp(a));
    let least = by_cpu.get(TOP - 1).copied().unwrap_or(0.0);
    let in_top = lines.iter().filter(|(_, l)| l.cpu_pct >= least).count();
    let mut rest: Vec<_> = rest.into_iter().filter(|(_, l)| l.cpu_pct >= least).collect();
    rest.sort_by(|a, b| b.1.cpu_pct.total_cmp(&a.1.cpu_pct));
    rest.truncate(TOP.saturating_sub(in_top));
    lines.extend(rest);
    lines
        .into_iter()
        .map(|((group, name), line)| Task {
            name,
            group,
            count: line.processes.len(),
            ram_mb: line.processes.iter().map(|(pid, ram)| proportional(*pid).unwrap_or(*ram)).sum::<u64>()
                / 1_048_576,
            cpu_pct: (f64::from(line.cpu_pct.clamp(0.0, 100.0)) * 10.0).round() / 10.0,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1_048_576;

    fn process(pid: u32, exe: &str, name: &str, ram_mb: u64, cpu_pct: f32) -> Process {
        let exe = (!exe.is_empty()).then(|| exe.to_string());
        Process { pid, exe, name: name.into(), in_test: false, mine: true, ram: ram_mb * MB, cpu_pct }
    }

    fn find<'a>(tasks: &'a [Task], group: Group, name: &str) -> &'a Task {
        tasks.iter().find(|t| t.group == group && t.name == name).unwrap_or_else(|| panic!("{tasks:?}"))
    }

    #[test]
    fn names_never_carry_a_path() {
        assert_eq!(clean("kworker/0:1"), "kworker");
        assert_eq!(clean("node (deleted)"), "node");
        assert_eq!(clean("a\u{7}b\n"), "ab");
        assert_eq!(clean(&"x".repeat(300)).len(), 120);
        assert_eq!(clean("/0"), "");
    }

    #[test]
    fn adds_up_by_group_and_name() {
        let mut test = process(6, "node", "node", 100, 50.0);
        test.in_test = true;
        let mut root = process(7, "", "kworker/0:1", 0, 0.0);
        root.mine = false;
        let mut agent_in_test = process(9, "claude", "claude", 10, 0.0);
        agent_in_test.in_test = true;
        let mut all: Vec<_> = (1..=5).map(|pid| process(pid, "node", "node", 10, 30.0)).collect();
        all.extend([test, root, process(8, "2.1.0", "claude", 300, 1.0), agent_in_test]);
        all.push(process(10, "", "/", 5, 5.0));
        let tasks = summarize(all, |_| None);
        let apps = find(&tasks, Group::Apps, "node");
        // La suma pasa de 100 por el redondeo entre lecturas: se topa.
        assert_eq!((apps.count, apps.ram_mb, apps.cpu_pct), (5, 50, 100.0));
        assert_eq!(find(&tasks, Group::Tests, "node").ram_mb, 100);
        assert_eq!(find(&tasks, Group::System, "kworker").count, 1);
        assert_eq!(find(&tasks, Group::Agents, "claude").ram_mb, 300);
        assert_eq!(find(&tasks, Group::Tests, "claude").count, 1);
        assert_eq!(tasks.len(), 5);
    }

    #[test]
    fn keeps_the_twenty_of_each_after_adding() {
        // Muchos chicos que juntos usan más que cualquiera.
        let mut all: Vec<_> = (0..50).map(|n| process(n, "chico", "chico", 10, 0.0)).collect();
        all.extend((100..130).map(|n| process(n, &format!("ram{n}"), "x", 100 + u64::from(n), 0.0)));
        all.extend((200..230).map(|n| process(n, &format!("cpu{n}"), "x", 1, n as f32 / 10.0)));
        let tasks = summarize(all, |_| None);
        assert_eq!((tasks.len(), tasks[0].name.as_str(), tasks[0].count), (40, "chico", 50));
        assert!(tasks.iter().any(|t| t.name == "cpu229") && !tasks.iter().any(|t| t.name == "cpu209"));
    }

    #[test]
    fn recognizes_coord_run() {
        assert!(is_test(&["/casa/.coord/bin/coord", "run"], None));
        assert!(is_test(&["otro", "run"], Some(Path::new("/casa/coord"))));
        assert!(!is_test(&["coord", "monitor"], None) && !is_test(&["pnpm", "run"], None));
        assert!(!is_test(&[""; 0], None));
    }

    #[test]
    fn json_is_the_contract() {
        let task = Task { name: "node".into(), group: Group::Tests, count: 1, ram_mb: 2, cpu_pct: 3.5 };
        let json = serde_json::to_string(&task).unwrap();
        assert_eq!(json, r#"{"name":"node","group":"tests","count":1,"ram_mb":2,"cpu_pct":3.5}"#);
    }
}
