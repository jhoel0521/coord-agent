//! Envío de avisos web push (RFC 8030, 8291 y 8292), con las claves VAPID que ya usa producción.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::http::client::{self, Client, reqwest};
use laravel::time::ToSpan;
use p256::ecdsa::SigningKey;
use p256::ecdsa::signature::Signer;
use p256::elliptic_curve::Generate;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::json;
use web_push_native::p256::PublicKey;

/// Cuatro semanas que el servicio guarda un aviso sin entregar.
const TTL: u32 = 2_419_200;
/// Doce horas de validez del token.
const TOKEN_SECONDS: u64 = 43_200;
/// Tope por dispositivo: uno que no contesta no debe demorar a los demás.
const TIMEOUT_SECONDS: i64 = 2;

// El servidor envía a esta dirección: solo los servicios de avisos de los navegadores, por https.
static ENDPOINT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?i-u:https://(?:fcm\.googleapis\.com|(?:[a-z0-9-]+\.)+(?:push\.services\.mozilla\.com|notify\.windows\.com|push\.apple\.com))(?::443)?/)[^\s\\]*$",
    )
    .expect("expresión válida")
});

/// Si la dirección es de un servicio de avisos admitido. Sirve también para validar al suscribir.
pub fn endpoint_allowed(endpoint: &str) -> bool {
    ENDPOINT.is_match(endpoint)
}

#[derive(Debug, thiserror::Error)]
pub enum PushError {
    #[error("No se pudo leer o guardar el archivo de claves de avisos: {0}")]
    Io(#[from] std::io::Error),
    #[error("Las claves de avisos no son válidas.")]
    Keys,
    #[error("La dirección de avisos no es de un servicio admitido.")]
    Endpoint,
    #[error("Las claves del dispositivo no son válidas.")]
    Subscription,
    #[error("No se pudo cifrar el aviso.")]
    Encrypt,
    #[error(transparent)]
    Http(#[from] client::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    /// El dispositivo ya no existe: hay que borrar la suscripción.
    Gone,
    Failed(u16),
}

/// El formato del archivo que ya creó la versión en PHP.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeyFile {
    public_key: String,
    private_key: String,
}

/// Claves del servidor. Sin `Debug`, para que la privada no acabe en un registro.
pub struct Vapid {
    key: SigningKey,
    public: String,
    client: Client,
}

impl Vapid {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, PushError> {
        let file: KeyFile = serde_json::from_slice(&std::fs::read(path)?).map_err(|_| PushError::Keys)?;
        let private = decode(&file.private_key).ok_or(PushError::Keys)?;
        let key = SigningKey::from_slice(&private).map_err(|_| PushError::Keys)?;
        let vapid = Self::new(key);
        if decode(&file.public_key) != decode(&vapid.public) {
            return Err(PushError::Keys);
        }

        Ok(vapid)
    }

    pub fn generate() -> Self {
        Self::new(SigningKey::generate())
    }

    fn new(key: SigningKey) -> Self {
        let public = URL_SAFE_NO_PAD.encode(key.verifying_key().to_sec1_point(false).as_bytes());
        let client = Client::new()
            .timeout(TIMEOUT_SECONDS.seconds())
            .connect_timeout(TIMEOUT_SECONDS.seconds())
            // Una redirección podría llevar el pedido a una dirección interna.
            .configure_transport(|transport| {
                transport
                    .redirect(reqwest::redirect::Policy::none())
                    .retry(reqwest::retry::never())
            });

        Self { key, public, client }
    }

    /// Escribe aparte y renombra, para que un corte no deje una clave a medias.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), PushError> {
        let path = path.as_ref();
        let mut temporary = path.as_os_str().to_owned();
        temporary.push(".tmp");
        let temporary = PathBuf::from(temporary);

        let file = KeyFile {
            public_key: self.public.clone(),
            private_key: URL_SAFE_NO_PAD.encode(self.key.to_bytes()),
        };
        let json = serde_json::to_vec(&file).map_err(|_| PushError::Keys)?;

        // Un resto de un corte anterior podría tener otros permisos.
        let _ = std::fs::remove_file(&temporary);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut output = options.open(&temporary)?;
        output.write_all(&json)?;
        output.sync_all()?;
        drop(output);
        std::fs::rename(&temporary, path)?;

        Ok(())
    }

    /// La clave que el navegador necesita para suscribirse.
    pub fn public_key(&self) -> &str {
        &self.public
    }

    /// Cifra y envía un aviso. Sin respuesta del servicio, devuelve error.
    /// Necesita la aplicación en curso: de ella salen el cliente HTTP y `APP_URL`.
    pub async fn send(&self, endpoint: &str, p256dh: &str, auth: &str, payload: &[u8]) -> Result<Outcome, PushError> {
        if !endpoint_allowed(endpoint) {
            return Err(PushError::Endpoint);
        }

        self.deliver(endpoint, p256dh, auth, payload).await
    }

    /// El envío sin revisar el destino: solo `send` y las pruebas lo llaman.
    async fn deliver(&self, endpoint: &str, p256dh: &str, auth: &str, payload: &[u8]) -> Result<Outcome, PushError> {
        let device = decode(p256dh)
            .and_then(|bytes| PublicKey::from_sec1_bytes(&bytes).ok())
            .ok_or(PushError::Subscription)?;
        let secret: [u8; 16] = decode(auth)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or(PushError::Subscription)?;
        let body = web_push_native::encrypt(payload.to_vec(), &device, &secret).map_err(|_| PushError::Encrypt)?;

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs());
        let token = self.token(audience(endpoint), &laravel::config().app.url, now + TOKEN_SECONDS);

        let response = self
            .client
            .post(endpoint)
            .body(body, "application/octet-stream")
            .header("TTL", TTL.to_string())
            .header("Content-Encoding", "aes128gcm")
            .header("Authorization", format!("vapid t={token}, k={}", self.public))
            // La dirección identifica al dispositivo: que no salga en los errores.
            .redact_url()
            .await?;

        Ok(match response.status().as_u16() {
            200..=299 => Outcome::Sent,
            404 | 410 => Outcome::Gone,
            status => {
                tracing::warn!("El servicio de avisos rechazó el envío: {status}");
                Outcome::Failed(status)
            }
        })
    }

    /// JWT firmado con ES256.
    fn token(&self, audience: &str, subject: &str, expires: u64) -> String {
        let header = URL_SAFE_NO_PAD.encode(json!({ "typ": "JWT", "alg": "ES256" }).to_string());
        let claims = URL_SAFE_NO_PAD.encode(json!({ "aud": audience, "exp": expires, "sub": subject }).to_string());
        let message = format!("{header}.{claims}");
        let signature: p256::ecdsa::Signature = self.key.sign(message.as_bytes());

        format!("{message}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()))
    }
}

/// `esquema://host`, sin puerto: los servicios admitidos solo usan el de siempre.
fn audience(endpoint: &str) -> &str {
    let host = endpoint.find("://").map_or(0, |at| at + 3);
    let end = endpoint[host..]
        .find([':', '/', '?', '#'])
        .map_or(endpoint.len(), |at| host + at);

    &endpoint[..end]
}

/// Acepta base64url o base64, con o sin relleno.
fn decode(text: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD
        .decode(text.trim_end_matches('=').replace('+', "-").replace('/', "_"))
        .ok()
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read};
    use std::net::TcpListener;
    use std::sync::mpsc;

    use laravel::Application;
    use p256::ecdsa::VerifyingKey;
    use p256::ecdsa::signature::Verifier;
    use web_push_native::p256::SecretKey;

    use super::*;

    const AUTH: [u8; 16] = [7; 16];

    /// Un dispositivo de mentira: su clave privada, `p256dh` y `auth`.
    fn device() -> (SecretKey, String, String) {
        let secret = SecretKey::generate();
        let point = SigningKey::from(secret.clone()).verifying_key().to_sec1_point(false);

        (
            secret,
            URL_SAFE_NO_PAD.encode(point.as_bytes()),
            URL_SAFE_NO_PAD.encode(AUTH),
        )
    }

    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("coord-{name}-{}.json", std::process::id()))
    }

    struct Received {
        head: String,
        body: Vec<u8>,
    }

    impl Received {
        fn header(&self, name: &str) -> Option<&str> {
            self.head
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.trim())
        }
    }

    /// Servidor local que contesta siempre `status` y cuenta lo que recibe.
    fn server(status: u16) -> (String, mpsc::Receiver<Received>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/push/1", listener.local_addr().unwrap());
        let location = url.clone();
        let (sender, received) = mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut reader = BufReader::new(stream.unwrap());
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") && reader.read_line(&mut head).unwrap() > 0 {}
                let mut request = Received { head, body: Vec::new() };
                let length = request
                    .header("content-length")
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0);
                request.body = vec![0; length];
                reader.read_exact(&mut request.body).unwrap();
                let _ = sender.send(request);
                let answer = format!(
                    "HTTP/1.1 {status} X\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                reader.get_mut().write_all(answer.as_bytes()).unwrap();
            }
        });

        (url, received)
    }

    /// Verifica la firma y devuelve los datos del token.
    fn claims(token: &str, public: &str) -> serde_json::Value {
        let (message, signature) = token.rsplit_once('.').unwrap();
        let key = VerifyingKey::from_sec1_bytes(&decode(public).unwrap()).unwrap();
        let signature = p256::ecdsa::Signature::from_slice(&decode(signature).unwrap()).unwrap();
        key.verify(message.as_bytes(), &signature).expect("firma del token");
        let (header, claims) = message.split_once('.').unwrap();
        let header: serde_json::Value = serde_json::from_slice(&decode(header).unwrap()).unwrap();
        assert_eq!(header, json!({ "typ": "JWT", "alg": "ES256" }));

        serde_json::from_slice(&decode(claims).unwrap()).unwrap()
    }

    #[laravel::test(app = crate::testing::create)]
    async fn el_aviso_llega_cifrado_y_firmado(_app: Application) {
        let vapid = Vapid::generate();
        let (secret, p256dh, auth) = device();
        let (url, received) = server(201);
        let payload = "{\"title\":\"Decisión pendiente\"}".as_bytes();
        let before = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();

        assert_eq!(
            vapid.deliver(&url, &p256dh, &auth, payload).await.unwrap(),
            Outcome::Sent
        );

        let request = received.recv().unwrap();
        assert!(request.head.starts_with("POST /push/1 "));
        assert_eq!(request.header("ttl"), Some("2419200"));
        assert_eq!(request.header("content-encoding"), Some("aes128gcm"));
        assert_eq!(request.header("content-type"), Some("application/octet-stream"));
        assert_eq!(request.header("urgency"), None);
        assert_eq!(
            web_push_native::decrypt(request.body.clone(), &secret, &AUTH).unwrap(),
            payload
        );

        let (token, key) = request
            .header("authorization")
            .and_then(|value| value.strip_prefix("vapid t="))
            .and_then(|value| value.split_once(", k="))
            .unwrap();
        assert_eq!(key, vapid.public_key());
        let claims = claims(token, key);
        assert_eq!(claims["aud"], "http://127.0.0.1");
        assert_eq!(claims["sub"], laravel::config().app.url.as_str());
        let exp = claims["exp"].as_u64().unwrap();
        assert!((before + TOKEN_SECONDS..=before + TOKEN_SECONDS + 60).contains(&exp));
    }

    #[laravel::test(app = crate::testing::create)]
    async fn el_codigo_de_respuesta_decide_el_resultado(_app: Application) {
        let vapid = Vapid::generate();
        let (_, p256dh, auth) = device();

        for (status, outcome) in [
            (201, Outcome::Sent),
            (404, Outcome::Gone),
            (410, Outcome::Gone),
            (500, Outcome::Failed(500)),
            // La redirección no se sigue.
            (302, Outcome::Failed(302)),
        ] {
            let (url, received) = server(status);
            assert_eq!(vapid.deliver(&url, &p256dh, &auth, b"x").await.unwrap(), outcome);
            assert_eq!(received.try_iter().count(), 1, "{status}");
        }

        // Nadie contesta: es un error, y no muestra la dirección.
        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let error = vapid
            .deliver(&format!("http://{free}/secreto"), &p256dh, &auth, b"x")
            .await
            .unwrap_err();
        assert!(matches!(error, PushError::Http(_)));
        assert!(!format!("{error} {error:?}").contains("secreto"));

        for (p256dh, auth) in [("p", auth.as_str()), (p256dh.as_str(), "a"), ("", "")] {
            let result = vapid.deliver("http://127.0.0.1:1/", p256dh, auth, b"x").await;
            assert!(matches!(result, Err(PushError::Subscription)));
        }
    }

    #[laravel::test(app = crate::testing::create)]
    async fn solo_envia_a_los_servicios_de_los_navegadores(_app: Application) {
        let http = client::fake();
        let vapid = Vapid::generate();
        let (_, p256dh, auth) = device();

        for bad in [
            "https://tablero.example/x",
            "http://fcm.googleapis.com/x",
            "https://localhost/x",
            "https://127.0.0.1/x",
            "https://10.0.0.1/x",
            "https://169.254.169.254/x",
            "https://[::1]/x",
            "https://fcm.googleapis.com.tablero.example/x",
            "https://tablero.example/fcm.googleapis.com",
            "https://fcm.googleapis.com@tablero.example/x",
            "https://tablero.example\\@fcm.googleapis.com/x",
            "https://fcm.googleapis.com:8443/x",
            "https://push.apple.com.tablero.example/x",
            "https://malpush.apple.com/x",
            "https://fcm.googleapis.com/x\n",
        ] {
            let result = vapid.send(bad, &p256dh, &auth, b"x").await;
            assert!(matches!(result, Err(PushError::Endpoint)), "{bad:?}");
        }
        http.assert_sent_count(0);

        let good = [
            "https://fcm.googleapis.com/x",
            "https://updates.push.services.mozilla.com/wpush/v2/x",
            "https://db5p.notify.windows.com/w/?token=x",
            "https://web.push.apple.com/x",
            "https://fcm.googleapis.com:443/y",
        ];
        for endpoint in good {
            assert_eq!(
                vapid.send(endpoint, &p256dh, &auth, b"x").await.unwrap(),
                Outcome::Sent,
                "{endpoint}"
            );
        }
        http.assert_sent_count(good.len());
        assert_eq!(audience(good[4]), "https://fcm.googleapis.com");
        assert_eq!(audience(good[2]), "https://db5p.notify.windows.com");
    }

    #[test]
    fn carga_el_archivo_de_php_y_guarda_sin_dejar_restos() {
        let path = scratch("vapid");
        let secret = SecretKey::generate();
        let point = SigningKey::from(secret.clone()).verifying_key().to_sec1_point(false);
        let public = URL_SAFE_NO_PAD.encode(point.as_bytes());
        let private = URL_SAFE_NO_PAD.encode(secret.to_bytes());
        // Tal como lo escribe `json_encode` de PHP.
        std::fs::write(&path, format!(r#"{{"publicKey":"{public}","privateKey":"{private}"}}"#)).unwrap();

        let loaded = Vapid::load(&path).unwrap();
        assert_eq!(loaded.public_key(), public);
        assert_eq!(
            claims(&loaded.token("https://a.example", "s", 1), &public)["aud"],
            "https://a.example"
        );

        let fresh = Vapid::generate();
        fresh.save(&path).unwrap();
        assert_eq!(Vapid::load(&path).unwrap().public_key(), fresh.public_key());
        assert!(!PathBuf::from(format!("{}.tmp", path.display())).exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }

        // Una pública que no corresponde a la privada se rechaza.
        let other = Vapid::generate().public;
        std::fs::write(&path, format!(r#"{{"publicKey":"{other}","privateKey":"{private}"}}"#)).unwrap();
        assert!(matches!(Vapid::load(&path), Err(PushError::Keys)));
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(Vapid::load(&path), Err(PushError::Io(_))));
    }
}
