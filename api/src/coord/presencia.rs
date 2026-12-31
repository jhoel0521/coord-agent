//! Señales que duran unos segundos y viven en memoria: tras un reinicio se completan solas con el
//! pedido siguiente.
use std::collections::HashMap;
use std::sync::Mutex;

use laravel::time::Timestamp;

pub struct Presencia {
    /// Las PCs que alguien está mirando.
    pub hosts: Senales,
    /// Los puestos que esperan una respuesta con `coord wait`.
    pub stations: Senales,
    /// Los chats que la persona tiene a la vista.
    pub chats: Senales,
}

impl Default for Presencia {
    fn default() -> Self {
        Self {
            hosts: Senales::new(30),
            stations: Senales::new(15),
            chats: Senales::new(15),
        }
    }
}

/// La última señal de cada id.
pub struct Senales {
    seconds: i64,
    last: Mutex<HashMap<i64, Timestamp>>,
}

impl Senales {
    fn new(seconds: i64) -> Self {
        Self {
            seconds,
            last: Mutex::default(),
        }
    }

    pub fn mark(&self, id: i64) {
        let mut last = self.last.lock().expect("el candado de señales");
        last.retain(|_, at| self.recent(*at));
        last.insert(id, laravel::now().timestamp());
    }

    pub fn active(&self, id: i64) -> bool {
        let last = self.last.lock().expect("el candado de señales");

        last.get(&id).is_some_and(|at| self.recent(*at))
    }

    fn recent(&self, at: Timestamp) -> bool {
        laravel::now().timestamp().duration_since(at).as_secs() < self.seconds
    }
}
