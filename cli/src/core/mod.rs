//! Las reglas de `coord run`. Reciben hechos y dicen qué hacer: no miden, no esperan ni llaman a nada.

pub mod pace;
pub mod space;
pub mod stop;
pub mod summary;
pub mod wait;
pub mod watch;

/// Lo que contestó el tablero a un latido.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    State(State),
    /// Dijo que no, con su motivo.
    Rejected { status: u16, message: String },
    /// Sin red, o algo que no se entiende.
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub status: String,
    pub reason: Option<String>,
    pub position: Option<u64>,
    /// Cuántas pruebas esperan detrás de esta.
    pub waiting: Option<u64>,
    pub kill: bool,
}

/// Como lo escribe la persona: `2,5 GB`.
pub fn gb(mb: u64) -> String {
    format!("{:.1} GB", mb as f64 / 1024.0).replace('.', ",")
}

/// Con uno de estos códigos, el tablero no va a volver a aceptar esta reserva.
fn is_final(status: u16) -> bool {
    matches!(status, 401 | 404 | 409)
}
