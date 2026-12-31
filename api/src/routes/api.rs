//! Los agentes (`coord`), sin cookies ni sesión.
use laravel::prelude::*;

use crate::http::handlers::agent::{decision, lease, login, message, monitor, report, station};
use crate::http::middleware::agent::agent;
use crate::http::middleware::limit::limit;

pub fn routes(route: &mut Router) {
    route.prefix("/v1").group(|route| {
        route.post("/login", login::store).middleware(limit("agent-login", 10));
        // Por IP: cada código inventado abriría su propio contador. coord consulta 20 veces por
        // minuto, así entran dos PCs conectándose a la vez desde la misma casa.
        route
            .post("/login/token", login::token)
            .middleware(limit("agent-token", 60));

        route.middleware(agent).group(|route| {
            route.post("/start", station::start);
            route.post("/report", report::store);
            route.get("/status", station::status);

            route.post("/decisions", decision::store);
            route.post("/answers", decision::answers);
            route.post("/decisions/{id}/applied", decision::applied);

            route.post("/inbox/seen", message::seen);
            route.post("/messages", message::store);
            route.post("/tasks/{id}/decline", message::decline);

            route.post("/leases", lease::store);
            route.post("/leases/{id}/beat", lease::beat);
            route.post("/leases/{id}/end", lease::end);
            route.post("/leases/{id}/next", lease::next);

            route.post("/monitor", monitor::store);
            route.post("/monitor/remove", monitor::remove);
        });
    });
}
