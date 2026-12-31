//! La persona (la web), con sesión por cookie y CSRF.
use laravel::prelude::*;

use crate::http::handlers::human::{board, card, chat, decision, host, lease, login, push, session, settings};
use crate::http::middleware::person::person;

pub fn routes(route: &mut Router) {
    route.prefix("/api/ui").group(|route| {
        route.get("/session", session::show);
        route.post("/login", session::store);
        route.post("/logout", session::destroy);

        route.middleware(person).group(|route| {
            route.get("/board", board::show);
            route.post("/cards/read", card::read);

            route.get("/chats/archived", chat::archived);
            route.get("/chats/{id}/events", chat::events);
            route.post("/chats/{id}/messages", chat::send);
            route.post("/chats/{id}/read", chat::read);
            route.get("/search", chat::search);

            route.post("/decisions/{id}/answer", decision::answer);
            route.delete("/decisions/{id}", decision::destroy);

            route.get("/logins/{user_code}", login::show);
            route.post("/logins/{user_code}", login::update);

            route.put("/settings", settings::update);
            route.put("/project-order", settings::project_order);
            route.get("/hosts/{id}", host::show);
            route.patch("/hosts/{id}", host::update);
            route.delete("/credentials/{id}", host::destroy_credential);
            route.delete("/stations/{id}", host::destroy_station);
            route.delete("/leases/{id}", lease::destroy);
            route.post("/leases/{id}/next", lease::advance);
            route.delete("/leases/{id}/next", lease::give_back);

            route.post("/push", push::store);
            route.delete("/push", push::destroy);
            route.post("/push/test", push::test);
        });
    });
}
