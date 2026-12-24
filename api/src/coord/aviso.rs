//! El único modo de cortar un pedido con un texto propio. Todo otro error sale con el texto en
//! español de su estado, así que `laravel::abort!("…")` no sirve para dar mensajes.

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Aviso(pub String);

/// `return Err(aviso(409, "Los datos cambiaron."))`
#[track_caller]
pub fn aviso(estado: u16, mensaje: impl Into<String>) -> laravel::Error {
    laravel::Error::new(estado, Aviso(mensaje.into()))
}

/// `abortar_si(x.is_none(), 404, "No está.")?`
#[track_caller]
pub fn abortar_si(falla: bool, estado: u16, mensaje: impl Into<String>) -> laravel::Result<()> {
    if falla { Err(aviso(estado, mensaje)) } else { Ok(()) }
}
