//! La configuración propia (`config/coord.php`).
use std::path::PathBuf;

use laravel::config::Section;
use laravel::time::tz::TimeZone;

#[derive(Clone, Section)]
pub struct Coord {
    /// Zona horaria de la persona: decide las horas de los reportes.
    #[env("COORD_TZ", default = "UTC")]
    pub timezone: String,
    #[env("COORD_ADMIN_USER", default = "admin")]
    pub admin_user: String,
    /// Una sola cuenta humana: sin contraseña nadie entra, y cambiarla cierra las sesiones abiertas.
    #[env("COORD_ADMIN_PASSWORD")]
    pub admin_password: Option<String>,
    /// Claves de los avisos push: `{ publicKey, privateKey }`.
    #[env("COORD_VAPID_PATH", default = "storage/app/vapid.json")]
    pub vapid_path: PathBuf,
    // Sin latido durante este tiempo, una reserva se da por muerta y su RAM vuelve a estar libre.
    #[section(default = 90)]
    pub lease_seconds: i64,
    #[section(default = 45)]
    pub queue_seconds: i64,
    /// Con menos RAM libre que esto, la PC está a punto de colgarse.
    #[section(default = 1024)]
    pub critical_free_mb: i64,
}

impl Coord {
    /// La zona horaria; UTC si está vacía o no existe.
    pub fn tz(&self) -> TimeZone {
        TimeZone::get(&self.timezone).unwrap_or(TimeZone::UTC)
    }

    /// El nombre para el JSON del tablero.
    pub fn tz_name(&self) -> &str {
        if self.timezone.is_empty() {
            "UTC"
        } else {
            &self.timezone
        }
    }
}
