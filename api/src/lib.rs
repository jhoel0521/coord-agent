//! API de Coord: recibe reportes de agentes, reparte la RAM de cada PC y atiende a la persona.
mod app;
pub mod config;
mod console;
pub mod coord;
pub mod http;
pub mod models;
pub mod routes;
pub mod testing;

pub use app::{configure, create};
