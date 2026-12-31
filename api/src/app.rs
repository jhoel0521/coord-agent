use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::{HandleCors, LimitBody, LimitUploads};

use crate::coord::notifier::PushGateway;
use crate::coord::presencia::Presencia;
use crate::http::middleware::clean_agent_text::clean_agent_text;
use crate::http::middleware::errors;
use crate::http::middleware::limit::Intentos;
use crate::http::middleware::php::{symfony_headers, up, web_input, where_number};
use crate::http::middleware::sweep_leases::sweep_leases;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

/// De quién se cree el `X-Forwarded-For`: la propia máquina y las redes locales. Nunca "*": uno
/// inventado evitaría el límite de intentos.
const PROXIES: [&str; 8] = [
    "127.0.0.0/8",
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "169.254.0.0/16",
    "::1/128",
    "fe80::/10",
    "fc00::/7",
];

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .routes(|route| {
                    route.get("/up", up);
                });
        })
        .with_services(|app| {
            app.instance(Intentos::default());
            app.instance(PushGateway::default());
            app.instance(Presencia::default());
        })
        .with_errors(|handler, _| {
            handler.respond(errors::render);
        })
        .with_middleware(|middleware, config| {
            // El navegador ve un solo origen: ninguna otra página debe poder leer la API.
            middleware.remove::<HandleCors>();
            middleware.trust_proxies(PROXIES);
            // 127.0.0.1 y localhost son del chequeo de salud.
            middleware.trust_hosts([host_of(&config.app.url), "127.0.0.1", "localhost"]);
            middleware.prepend(symfony_headers);
            middleware.append(LimitBody::bytes(256 * 1024));
            // `LimitBody` no alcanza a `multipart`.
            middleware.append(LimitUploads::bytes(256 * 1024));
            middleware.append(where_number);
            middleware.api(|api| {
                api.prepend(clean_agent_text);
                api.append(sweep_leases);
            });
            middleware.web(|web| {
                // Antes del CSRF: un JSON roto no debe cortar el pedido al buscar el token.
                web.prepend(web_input);
                web.append(sweep_leases);
            });
        })
}

fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();

    authority.split(':').next().unwrap_or_default()
}

pub fn create() -> Application {
    configure().create()
}
