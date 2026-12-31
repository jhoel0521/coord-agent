// Temporal: hay firmas que todavía nadie usa. Se quita al cerrar los grupos 6 y 7.
#![allow(dead_code)]

mod board;
mod config;
mod core;
mod http;
mod identity;
mod lock;
mod login;
mod machine;
mod monitor;
mod os;
mod run;
mod skill;
mod tasks;
mod wait;

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use clap::error::{ContextKind, ErrorKind};
use clap::{ArgAction, Args, Command, CommandFactory, FromArgMatches, Parser, Subcommand};

/// Conecta a su agente con el tablero y corre pruebas sin colgar la PC.
#[derive(Parser)]
#[command(name = "coord", bin_name = "coord", version, disable_version_flag = true)]
#[command(disable_help_flag = true, disable_help_subcommand = true)]
struct Cli {
    /// Muestra esta ayuda
    #[arg(short, long, global = true, action = ArgAction::Help)]
    help: Option<bool>,
    /// Muestra la versión
    #[arg(short = 'V', long, action = ArgAction::Version)]
    version: Option<bool>,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Conecta esta PC y esta herramienta con el tablero
    #[command(override_usage = "coord login <DIRECCIÓN> [--tool <HERRAMIENTA>]")]
    Login {
        /// Dirección del tablero, con https://
        #[arg(value_name = "DIRECCIÓN")]
        url: String,
        /// Herramienta que se conecta, si no se detecta sola
        #[arg(long, value_name = "HERRAMIENTA")]
        tool: Option<String>,
    },
    /// Toma el puesto de esta sesión con su objetivo
    #[command(override_usage = "coord start --section <SECCIÓN> [--goal <OBJETIVO>] [opciones]")]
    Start(StartArgs),
    /// Manda el reporte completo
    #[command(override_usage = "coord report [ARCHIVO]")]
    Report {
        /// Archivo JSON; sin él, lee la entrada estándar
        #[arg(value_name = "ARCHIVO")]
        file: Option<PathBuf>,
    },
    /// Deja una decisión para la persona
    #[command(override_usage = "coord ask [ARCHIVO]")]
    Ask {
        /// Archivo JSON; sin él, lee la entrada estándar
        #[arg(value_name = "ARCHIVO")]
        file: Option<PathBuf>,
    },
    /// Muestra las respuestas y los mensajes de la persona
    #[command(override_usage = "coord answers")]
    Answers,
    /// Registra qué se hizo con una respuesta
    #[command(override_usage = "coord applied <ID> <RESULTADO>")]
    Applied {
        /// Número de la decisión
        #[arg(value_name = "ID")]
        id: String,
        /// Qué quedó hecho, por ejemplo "Queda así: …"
        #[arg(value_name = "RESULTADO")]
        result: String,
    },
    /// Le escribe a la persona en su chat
    #[command(override_usage = "coord say [--to <NÚMERO>] [TEXTO]")]
    Say {
        /// Número del mensaje o la tarea que contesta
        #[arg(long, value_name = "NÚMERO")]
        to: Option<u64>,
        /// Lo que quiere decir; sin él, lee la entrada estándar
        #[arg(value_name = "TEXTO")]
        text: Option<String>,
    },
    /// Rechaza una tarea que le asignó la persona
    #[command(override_usage = "coord decline <NÚMERO> <MOTIVO>")]
    Decline {
        /// Número de la tarea
        #[arg(value_name = "NÚMERO")]
        number: u64,
        /// Por qué no puede hacerla
        #[arg(value_name = "MOTIVO")]
        reason: String,
    },
    /// Reserva RAM y CPU, corre el comando y libera la reserva
    #[command(override_usage = "coord run --ram <RAM> [opciones] -- <COMANDO>...")]
    Run(RunArgs),
    /// Espera en segundo plano y termina cuando la persona responde o escribe (Claude Code)
    #[command(override_usage = "coord wait")]
    Wait,
    /// Pone primera una prueba suya que espera; solo si la persona se lo pide
    #[command(override_usage = "coord next <NÚMERO>")]
    Next {
        /// Número de la prueba, el que muestra «coord status»
        #[arg(value_name = "NÚMERO")]
        number: u64,
    },
    /// Muestra la conexión, el próximo reporte, los puestos, la RAM y la cola
    #[command(override_usage = "coord status")]
    Status,
    /// Hace que esta PC informe sola su estado al tablero
    #[command(override_usage = "coord monitor <COMANDO>")]
    Monitor {
        #[command(subcommand)]
        action: MonitorCmd,
    },
    /// Maneja la skill de los agentes
    #[command(override_usage = "coord skill install")]
    Skill {
        #[command(subcommand)]
        action: SkillCmd,
    },
}

#[derive(Subcommand)]
enum MonitorCmd {
    /// Lo activa y lo deja arrancando con su sesión
    #[command(override_usage = "coord monitor install")]
    Install,
    /// Lo quita de esta PC
    #[command(override_usage = "coord monitor remove")]
    Remove,
    /// Dice si está activo y cuándo informó
    #[command(override_usage = "coord monitor status")]
    Status,
    /// Lo que corre el servicio
    #[command(hide = true)]
    Run,
}

#[derive(Subcommand)]
enum SkillCmd {
    /// Copia la skill a las carpetas de los agentes
    #[command(override_usage = "coord skill install")]
    Install,
}

#[derive(Args, Debug)]
pub struct StartArgs {
    /// Parte del proyecto que atiende, por ejemplo backend
    #[arg(long, value_name = "SECCIÓN")]
    pub section: String,
    /// Objetivo del puesto; sin él, se conserva el que ya tenía
    #[arg(long, value_name = "OBJETIVO")]
    pub goal: Option<String>,
    /// Nombre del proyecto, si no sirve el detectado
    #[arg(long, value_name = "PROYECTO")]
    pub project: Option<String>,
    /// Modelo que usa el agente
    #[arg(long, value_name = "MODELO")]
    pub model: Option<String>,
}

#[derive(Args, Debug)]
pub struct RunArgs {
    /// RAM que se reserva, en MB: 4G, 4096M o 4096
    #[arg(long = "ram", value_name = "RAM", value_parser = parse_ram)]
    pub ram_mb: u64,
    /// Hilos de CPU que se reservan [si no se indica: 1]
    #[arg(long, value_name = "HILOS", default_value_t = 1, hide_default_value = true,
          value_parser = clap::value_parser!(u32).range(1..))]
    pub cpu: u32,
    /// Nombre del subagente que corre la prueba
    #[arg(long, value_name = "NOMBRE")]
    pub sub: Option<String>,
    /// Texto que se ve en el tablero
    #[arg(long, value_name = "TEXTO")]
    pub label: Option<String>,
    /// Cuánto esperar cupo: 90s, 30m o 2h [si no se indica: 2h]
    #[arg(long, value_name = "TIEMPO", default_value = "2h", hide_default_value = true,
          value_parser = parse_wait)]
    pub wait: Duration,
    /// Comando que se corre, después de --
    #[arg(value_name = "COMANDO", last = true, required = true)]
    pub command: Vec<OsString>,
}

/// Devuelve MB.
fn parse_ram(text: &str) -> Result<u64, String> {
    let (number, factor) = match text.as_bytes().last() {
        Some(b'G' | b'g') => (&text[..text.len() - 1], 1024),
        Some(b'M' | b'm') => (&text[..text.len() - 1], 1),
        _ => (text, 1),
    };
    number
        .parse::<u64>()
        .ok()
        .and_then(|n| n.checked_mul(factor))
        .filter(|mb| *mb > 0)
        .ok_or_else(|| "escriba la RAM así: 4G, 4096M o 4096".to_string())
}

fn parse_wait(text: &str) -> Result<Duration, String> {
    let factor = match text.as_bytes().last() {
        Some(b's') => Some(1),
        Some(b'm') => Some(60),
        Some(b'h') => Some(3600),
        _ => None,
    };
    factor
        .and_then(|f| text[..text.len() - 1].parse::<u64>().ok()?.checked_mul(f))
        .map(Duration::from_secs)
        .ok_or_else(|| "escriba el tiempo así: 90s, 30m o 2h".to_string())
}

/// Cambia al español los títulos que clap pone en inglés.
fn spanish(command: Command) -> Command {
    let mut command = command
        .help_template("{about}\n\nUso: {usage}\n\n{all-args}")
        .subcommand_help_heading("Comandos")
        .subcommand_value_name("COMANDO")
        .mut_args(|arg| {
            let heading = if arg.is_positional() { "Datos" } else { "Opciones" };
            arg.help_heading(heading)
        });
    let names: Vec<String> = command
        .get_subcommands()
        .map(|sub| sub.get_name().to_string())
        .collect();
    for name in names {
        command = command.mut_subcommand(name, spanish);
    }
    command
}

fn parse<I, T>(args: I) -> Result<Cli, clap::Error>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let matches = spanish(Cli::command()).try_get_matches_from(args)?;
    Cli::from_arg_matches(&matches)
}

/// Los errores de clap vienen en inglés.
fn explain(error: &clap::Error) -> String {
    let get = |kind| error.get(kind).map(ToString::to_string).unwrap_or_default();
    let arg = get(ContextKind::InvalidArg);
    let problem = match error.kind() {
        ErrorKind::MissingRequiredArgument => format!("Falta indicar: {arg}"),
        ErrorKind::ValueValidation => match std::error::Error::source(error) {
            Some(reason) => format!("El valor de {arg} no sirve: {reason}"),
            None => format!("El valor de {arg} no sirve"),
        },
        ErrorKind::UnknownArgument => format!("No se reconoce «{arg}»"),
        ErrorKind::InvalidSubcommand => {
            format!("No existe el comando «{}»", get(ContextKind::InvalidSubcommand))
        }
        _ => format!("No se entendió el comando {arg}").trim_end().to_string(),
    };
    format!("{problem}\nPara ver cómo se usa, agregue --help al comando.")
}

fn main() {
    let cli = parse(std::env::args_os()).unwrap_or_else(|e| {
        if matches!(
            e.kind(),
            ErrorKind::DisplayHelp
                | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
                | ErrorKind::DisplayVersion
        ) {
            e.exit();
        }
        eprintln!("{}", explain(&e));
        std::process::exit(2);
    });
    let code = match cli.command {
        Cmd::Login { url, tool } => login::run(&url, tool.as_deref()),
        Cmd::Start(args) => board::start(args),
        Cmd::Report { file } => board::report(file.as_deref()),
        Cmd::Ask { file } => board::ask(file.as_deref()),
        Cmd::Answers => board::answers(),
        Cmd::Applied { id, result } => board::applied(&id, &result),
        Cmd::Say { to, text } => board::say(to, text),
        Cmd::Decline { number, reason } => board::decline(number, &reason),
        Cmd::Run(args) => run::run(args),
        Cmd::Wait => wait::wait(),
        Cmd::Next { number } => board::next(number),
        Cmd::Status => board::status(),
        Cmd::Monitor { action } => match action {
            MonitorCmd::Install => monitor::install(),
            MonitorCmd::Remove => monitor::remove(),
            MonitorCmd::Status => monitor::status(),
            MonitorCmd::Run => monitor::run(),
        },
        Cmd::Skill { action: SkillCmd::Install } => skill::install(),
    };
    // exit y no ExitCode, que recorta los códigos de Windows.
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_args(args: &[&str]) -> Result<RunArgs, clap::Error> {
        match parse(["coord", "run"].iter().chain(args))?.command {
            Cmd::Run(run) => Ok(run),
            _ => panic!("no es run"),
        }
    }

    #[test]
    fn command_definition_is_valid() {
        spanish(Cli::command()).debug_assert();
    }

    #[test]
    fn ram_formats() {
        for (text, mb) in [("4G", 4096), ("4096M", 4096), ("4096", 4096)] {
            assert_eq!(run_args(&["--ram", text, "--", "x"]).unwrap().ram_mb, mb);
        }
        for text in ["0", "0G", "", "G", "4T", "-1", "1.5G", "4é", "99999999999999999G"] {
            assert!(parse_ram(text).is_err(), "{text}");
        }
    }

    #[test]
    fn run_defaults_and_options() {
        let run = run_args(&["--ram", "1G", "--", "x"]).unwrap();
        assert_eq!((run.cpu, run.wait), (1, Duration::from_secs(7200)));
        let run = run_args(&[
            "--ram", "1G", "--cpu", "4", "--sub", "e2e", "--label", "pruebas", "--wait", "3h", "--", "x",
        ])
        .unwrap();
        assert_eq!((run.cpu, run.wait), (4, Duration::from_secs(10800)));
        assert_eq!(run.sub.as_deref(), Some("e2e"));
        assert_eq!(run.label.as_deref(), Some("pruebas"));
        assert!(run_args(&["--ram", "1G", "--wait", "30", "--", "x"]).is_err());
        assert!(run_args(&["--ram", "1G", "--cpu", "0", "--", "x"]).is_err());
    }

    #[test]
    fn everything_after_double_dash_is_the_command() {
        let run = run_args(&["--ram", "1G", "--", "pnpm", "--ram", "-h", "--", "--cpu"]).unwrap();
        assert_eq!(run.command, ["pnpm", "--ram", "-h", "--", "--cpu"]);
        assert!(run_args(&["--ram", "1G"]).is_err());
        assert!(run_args(&["--ram", "1G", "pnpm"]).is_err());
    }

    #[test]
    fn errors_are_in_spanish() {
        let explain_for = |args: &[&str]| explain(&parse(args).err().unwrap());
        let ram = explain_for(&["coord", "run", "--ram", "0", "--", "x"]);
        assert!(ram.contains("--ram") && ram.contains("escriba la RAM así"), "{ram}");
        assert!(explain_for(&["coord", "start"]).starts_with("Falta indicar: --section"));
        assert!(explain_for(&["coord", "nada"]).starts_with("No existe el comando «nada»"));
        assert!(explain_for(&["coord", "status", "--x"]).starts_with("No se reconoce «--x»"));
    }

    #[test]
    fn start_accepts_goal() {
        let cli = parse(["coord", "start", "--section", "backend", "--goal", "cerrar pendientes"]);
        let Cmd::Start(start) = cli.unwrap().command else {
            panic!("no es start")
        };
        assert_eq!(start.goal.as_deref(), Some("cerrar pendientes"));
    }
}
