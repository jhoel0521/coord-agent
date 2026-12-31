//! Lo que se le dice al agente al terminar una prueba.

use super::gb;

/// `None` si no se alcanzó a medir.
pub fn text(reserved_mb: u64, peak_mb: u64, suggested_mb: Option<u64>) -> Option<String> {
    if peak_mb == 0 {
        return None;
    }
    let (used, reserved) = (gb(peak_mb), gb(reserved_mb));
    Some(match suggested_mb {
        Some(next) if peak_mb > reserved_mb && next > reserved_mb => format!(
            "usó {used} (sin contar Docker) y había pedido {reserved}; la próxima vez pida {}",
            gb(next)
        ),
        Some(next) if next < reserved_mb => format!(
            "usó {used} de los {reserved} que pidió (sin contar Docker); la próxima vez puede pedir {}",
            gb(next)
        ),
        _ => format!("usó {used} (sin contar Docker)"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_how_much_to_ask_next_time() {
        let said = |reserved, peak, next| text(reserved, peak, next).unwrap();
        assert_eq!(
            said(5120, 2048, Some(3072)),
            "usó 2,0 GB de los 5,0 GB que pidió (sin contar Docker); la próxima vez puede pedir 3,0 GB"
        );
        assert_eq!(
            said(4096, 6144, Some(9216)),
            "usó 6,0 GB (sin contar Docker) y había pedido 4,0 GB; la próxima vez pida 9,0 GB"
        );
        // Pidió bien, no hay historia o no hay tablero.
        for next in [Some(3072), Some(4096), None] {
            assert_eq!(said(3072, 2048, next), "usó 2,0 GB (sin contar Docker)");
        }
        assert_eq!(text(4096, 0, Some(512)), None);
    }
}
