//! `coord wait`: termina cuando la persona responde o escribe, y así Claude Code retoma la sesión.
//!
//! No anota nada en la sesión. Si anotara una respuesta cambiada mientras el agente aplica la
//! anterior, `coord applied` daría por hecha la nueva.

use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use serde_json::{Value, json};

use crate::http::{self, Failure};
use crate::identity::Context;
use crate::lock::Lock;
use crate::run::shortened;
use crate::{board, config};

const NOT_HERE: &str = "«coord wait» solo sirve en Claude Code, que retoma el trabajo cuando termina. Aquí las respuestas llegan con su próximo reporte o con: coord answers";
pub const HINT: &str = "Deje corriendo en segundo plano: coord wait. Termina cuando la persona le responda o le escriba.\n";

pub fn wait() -> i32 {
    let (code, text) = Context::real()
        .and_then(|ctx| listen(&ctx))
        .unwrap_or_else(|error| (1, format!("{error:#}")));
    match code {
        _ if text.is_empty() => {}
        1 => eprintln!("{text}"),
        _ => println!("{text}"),
    }
    code
}

/// ¿Esta sesión ya tiene una espera viva? El sistema suelta el archivo si muere.
pub fn is_live(ctx: &Context, id: &str) -> bool {
    lock(ctx, id).is_ok_and(|lock| !lock.try_shared())
}

fn lock(ctx: &Context, id: &str) -> Result<Lock> {
    Ok(Lock::open(&ctx.home.join("sessions"), &config::wait_file(id)?)?)
}

/// El código con el que termina y lo que dice.
fn listen(ctx: &Context) -> Result<(i32, String)> {
    let said = |code: i32, text: &str| Ok((code, text.to_string()));
    let Some((pid, started)) = ctx.process() else {
        return said(1, NOT_HERE);
    };
    let who = ctx.current()?;
    let mut lock = lock(ctx, &who.session)?;
    // Otra orden puede tenerlo un instante, mientras mira si hay una espera.
    if !(0..20).any(|_| lock.try_exclusive() || { thread::sleep(Duration::from_millis(50)); false }) {
        return said(0, "Ya hay otra espera de esta sesión: no hace falta esta.");
    }

    let every = shortened("COORD_WAIT_MS", 5000);
    let limit = every * 12 * 60 * 12;
    let body = json!({ "who": who, "listening": true });
    let ask = || ctx.call("/api/v1/answers", Some(&body)).and_then(http::accepted);
    let start = Instant::now();
    let mut pending = None;
    // Un tablero con mensajes manda `inbox`: ahí se escucha aunque no haya preguntas.
    let mut messages = false;
    loop {
        if (ctx.start_time)(pid) != Some(started) {
            return said(0, "");
        }
        if start.elapsed() >= limit {
            return said(75, match pending {
                _ if messages => "Pasaron 12 horas sin novedades. Vuelva a dejar en segundo plano: coord wait",
                Some(0) => "Pasaron 12 horas y no quedan preguntas sin aplicar.",
                _ => "Pasaron 12 horas y quedan preguntas sin aplicar. Vuelva a dejar en segundo plano: coord wait",
            });
        }
        match ask() {
            Ok(reply) => {
                let Some(now) = reply["pending"].as_u64() else {
                    return said(1, "El tablero es de una versión anterior y no puede avisar al momento. Pídale a la persona que lo actualice.");
                };
                messages = reply["inbox"].is_array();
                if !messages && pending.is_none() && now == 0 {
                    return said(0, "No hay preguntas sin aplicar: no hay nada que esperar.");
                }
                pending = Some(now);
                if has_message(&reply) || is_new(ctx, &who.session, &reply)? {
                    // Quizá otra orden la está mostrando justo ahora: se le da tiempo a anotarla.
                    thread::sleep(every / 10);
                    if let Ok(reply) = ask() {
                        if is_new(ctx, &who.session, &reply)? {
                            return said(0, "Hay una respuesta nueva. Corra: coord answers");
                        }
                        if has_message(&reply) {
                            return said(0, "La persona le escribió. Corra: coord answers");
                        }
                    }
                }
            }
            Err(Failure::Offline | Failure::Rejected { status: 429, .. }) => {}
            Err(Failure::Rejected { status, message }) => {
                return Ok((1, match status {
                    401 if !message.contains("coord login") => {
                        format!("{message}\nCorra: coord login <dirección del tablero>")
                    }
                    404 | 409 => {
                        format!("{message}\nCorra: coord start --section <sección> --goal \"<objetivo>\"")
                    }
                    _ => message,
                }));
            }
        }
        thread::sleep(every);
    }
}

/// ¿Trae un mensaje o una tarea que ninguna orden mostró?
fn has_message(reply: &Value) -> bool {
    reply["inbox"].as_array().is_some_and(|inbox| !inbox.is_empty())
}

/// ¿Trae una respuesta que la sesión no mostró, o que cambió después?
fn is_new(ctx: &Context, id: &str, reply: &Value) -> Result<bool> {
    let shown = config::load_session_in(&ctx.home, id)?.context(board::NO_SESSION)?.answers;
    Ok(reply["answers"].as_array().into_iter().flatten().any(|answer| {
        let at = answer["answered_at"].as_str();
        at.is_some() && shown.get(&answer["id"].to_string()).map(String::as_str) != at
    }))
}
