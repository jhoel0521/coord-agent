//! Reglas de Coord y lo que comparten los manejadores.
pub mod aviso;
pub mod clock;
pub mod events;
pub mod fecha;
pub mod leases;
pub mod notifier;
pub mod presencia;
pub mod push;
pub mod reglas;
pub mod settings;
pub mod stations;

use serde::Serialize;
use serde_json::{Map, Value};

/// Las claves pedidas de un modelo, como `only()` en PHP. Las fechas salen ya con su formato.
pub fn solo(modelo: &impl Serialize, claves: &[&str]) -> Value {
    let mut todo = serde_json::to_value(modelo).expect("un modelo se puede escribir como JSON");
    let elegidas: Map<String, Value> = claves
        .iter()
        .map(|clave| ((*clave).to_owned(), todo[*clave].take()))
        .collect();

    Value::Object(elegidas)
}
