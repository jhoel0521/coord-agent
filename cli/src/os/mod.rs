//! Lo que cada sistema hace a su manera. Todos ofrecen lo mismo y se elige al compilar.
//!
//! - `guard`: prepara a `coord run` para cerrar la prueba aunque lo maten.
//! - `Interrupt`: los pedidos de interrumpir.
//! - `Tie` y `Tree`: lanzar la prueba, medirla y cerrarla con todo lo que lanzó.
//! - Lo demás son consultas sueltas.

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::*;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

#[cfg(windows)]
pub use system::*;
#[cfg(unix)]
pub use system::{disk_busy_ms, open_browser, process_start_time, proportional, read_temp};
