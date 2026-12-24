//! Comandos propios.
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::console::{Console, command};

use crate::config::coord::Coord;
use crate::coord::push::Vapid;

/// Crea la clave de la aplicación y la de avisos en una instalación nueva.
#[command("coord:keys")]
pub async fn keys(console: &mut Console) -> laravel::Result<()> {
    let vapid = laravel::config().section::<Coord>().vapid_path.clone();
    // `app_key` va junto a las claves de avisos: la carpeta de datos, donde `start.sh` la busca.
    let folder = vapid
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder)?;

    // Las claves se crean una sola vez: si cambian, se cierran las sesiones y se pierden los avisos.
    let app_key = folder.join("app_key");
    if missing(&app_key)? {
        let key = format!("base64:{}", STANDARD.encode(rand::random::<[u8; 32]>()));
        let temporary = temporary(&app_key);
        write_secret(&temporary, &key)?;
        if publish(&temporary, &app_key)? {
            console.info("Se creó la clave de la aplicación.");
        }
    }
    if missing(&vapid)? {
        let temporary = temporary(&vapid);
        Vapid::generate().save(&temporary)?;
        if publish(&temporary, &vapid)? {
            console.info("Se creó la clave de avisos.");
        }
    }

    Ok(())
}

/// Como `[ ! -s archivo ]`: no está o está vacío. Si no se puede leer, se corta: reemplazarla sería perderla.
fn missing(path: &Path) -> std::io::Result<bool> {
    match std::fs::read(path) {
        Ok(data) => Ok(data.is_empty()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error),
    }
}

/// Un nombre propio de este arranque, junto al definitivo.
fn temporary(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{:08x}.tmp", rand::random::<u32>()));

    PathBuf::from(name)
}

fn write_secret(path: &Path, text: &str) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut output = options.open(path)?;
    output.write_all(text.as_bytes())?;
    output.sync_all()
}

/// Pone la clave en su sitio de una sola vez y sin pisar la de otro arranque (`false` si ya estaba).
fn publish(temporary: &Path, path: &Path) -> std::io::Result<bool> {
    let mut linked = std::fs::hard_link(temporary, path);
    let taken = |r: &std::io::Result<()>| matches!(r, Err(e) if e.kind() == ErrorKind::AlreadyExists);
    // Un archivo vacío que quedó de un corte sí se reemplaza.
    if taken(&linked) && missing(path)? {
        std::fs::remove_file(path)?;
        linked = std::fs::hard_link(temporary, path);
    }
    let already = taken(&linked);
    std::fs::remove_file(temporary)?;
    if already { Ok(false) } else { linked.map(|()| true) }
}
