//! Avisos push: lo del mismo pedido sale junto, una vez confirmado y después de responder.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use laravel::container::Inject;
use laravel::{context, db, task};
use serde::Serialize;
use serde_json::json;

use crate::config::coord::Coord;
use crate::coord::presencia::Presencia;
use crate::coord::push::{Outcome, PushError, Vapid};
use crate::coord::{events, settings, stations};
use crate::models::{Card, Decision, Host, Lease, PushSubscription, Station};

const DECISIONS: &str = "/?tab=decisiones";
const BOARD: &str = "/?tab=tablero";
/// Tope de todos los envíos juntos y de cada dispositivo.
const TOTAL: Duration = Duration::from_secs(5);
const PER_DEVICE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Serialize)]
pub struct Message {
    pub title: String,
    pub body: String,
    /// La dirección de la web anterior.
    pub url: String,
    pub tag: String,
    /// La dirección del chat en ese punto; `/` si reúne varios.
    pub path: String,
}

impl Message {
    fn at(mut self, station_id: i64, event_id: Option<i64>) -> Self {
        self.path = match event_id {
            Some(event_id) => format!("/chats/{station_id}?en={event_id}"),
            None => format!("/chats/{station_id}"),
        };

        self
    }
}

type Falso = Box<dyn Fn(&PushSubscription, &str, Duration) -> laravel::Result<u16> + Send + Sync>;

/// Por donde salen los avisos. Es un servicio: en las pruebas se cambia con
/// `app.swap(PushGateway::fake(|suscripcion, json, tope| Ok(201)))`.
#[derive(Default)]
pub struct PushGateway {
    falso: Option<Falso>,
    en_curso: AtomicUsize,
}

impl PushGateway {
    pub fn fake(
        falso: impl Fn(&PushSubscription, &str, Duration) -> laravel::Result<u16> + Send + Sync + 'static,
    ) -> Self {
        Self {
            falso: Some(Box::new(falso)),
            ..Self::default()
        }
    }

    /// Devuelve el código HTTP del servicio de avisos (0 sin respuesta).
    pub async fn deliver(&self, subscription: &PushSubscription, json: &str, tope: Duration) -> laravel::Result<u16> {
        if let Some(falso) = &self.falso {
            return falso(subscription, json, tope);
        }
        let vapid = Vapid::load(&laravel::config().section::<Coord>().vapid_path)?;
        let envio = vapid.send(
            &subscription.endpoint,
            &subscription.p256dh,
            &subscription.auth,
            json.as_bytes(),
        );

        Ok(match tokio::time::timeout(tope, envio).await {
            Ok(Ok(Outcome::Sent)) => 201,
            Ok(Ok(Outcome::Gone)) => 410,
            Ok(Ok(Outcome::Failed(status))) => status,
            // Un servicio que no contesta no es un fallo nuestro. El error no trae la dirección.
            Ok(Err(PushError::Http(error))) => {
                tracing::warn!("El servicio de avisos no contestó: {error}");
                0
            }
            Ok(Err(error)) => return Err(error.into()),
            Err(_) => {
                tracing::warn!("El servicio de avisos no contestó a tiempo.");
                0
            }
        })
    }

    /// Espera a que salgan los avisos que quedaron para después de responder (para las pruebas).
    pub async fn idle(&self) {
        while self.en_curso.load(Ordering::SeqCst) > 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Decision,
    Card,
    Message,
}

enum Event {
    News { kind: Kind, message: Message },
    Back,
}

/// Lo que este pedido tiene por avisar.
type Queue = Arc<Mutex<Vec<Event>>>;

pub async fn decision_created(decision: &Decision) -> laravel::Result<()> {
    let station = Station::find_or_fail(decision.station_id).await?;

    add(Event::News {
        kind: Kind::Decision,
        message: message(
            format!("Decisión pendiente · {}", station.project),
            &decision.question,
            DECISIONS,
            format!("decision-{}", decision.id),
        )
        .at(station.id, decision.event_id),
    })
    .await
}

pub async fn important_card(card: &Card) -> laravel::Result<()> {
    let station = Station::find_or_fail(card.station_id).await?;

    add(Event::News {
        kind: Kind::Card,
        message: message(
            format!("Aviso importante · {}", station.project),
            &card.title,
            BOARD,
            format!("card-{}", card.id),
        )
        .at(station.id, card.event_id),
    })
    .await
}

pub async fn test_killed(lease: &Lease, event_id: i64) -> laravel::Result<()> {
    let station = Station::find_or_fail(lease.station_id).await?;
    let host = Host::find_or_fail(lease.host_id).await?;

    add(Event::News {
        kind: Kind::Card,
        message: message(
            format!("Prueba cortada · {}", station.project),
            format!(
                "La PC {} se quedó casi sin RAM y se cortó «{}».",
                host.name, lease.label
            ),
            BOARD,
            format!("kill-{}", lease.id),
        )
        .at(station.id, Some(event_id)),
    })
    .await
}

/// Un agente le escribió a la persona. Si ella tiene ese chat a la vista, ya lo está leyendo.
pub async fn agent_message(station: &Station, event_id: i64, text: &str) -> laravel::Result<()> {
    if laravel::resolve::<Presencia>().await?.chats.active(station.id) {
        return Ok(());
    }

    add(Event::News {
        kind: Kind::Message,
        message: message(
            format!("{} · {}", station.section, station.project),
            text,
            BOARD,
            format!("chat-{}", station.id),
        )
        .at(station.id, Some(event_id)),
    })
    .await
}

pub async fn person_is_back() -> laravel::Result<()> {
    add(Event::Back).await
}

/// Si la transacción se deshace, no queda nada que avisar.
async fn add(event: Event) -> laravel::Result<()> {
    db::after_commit(async move || {
        let queue = laravel::once(async || Queue::default()).await;
        queue.lock().expect("cola de avisos").push(event);
        context::on_finish_for("coord-notices", move || dispatch(queue));

        Ok(())
    })
    .await
}

/// Al terminar el pedido: el envío sigue aparte para no demorar la respuesta.
async fn dispatch(queue: Queue) -> laravel::Result<()> {
    let events = std::mem::take(&mut *queue.lock().expect("cola de avisos"));
    if events.is_empty() {
        return Ok(());
    }
    let gateway = laravel::resolve::<PushGateway>().await?;
    gateway.en_curso.fetch_add(1, Ordering::SeqCst);
    let pending = Pending(gateway);

    task::background(async move {
        let _pending = pending;

        flush(events).await
    })
}

/// Descuenta el envío aunque falle o entre en pánico.
struct Pending(Inject<PushGateway>);

impl Drop for Pending {
    fn drop(&mut self) {
        self.0.en_curso.fetch_sub(1, Ordering::SeqCst);
    }
}

async fn flush(events: Vec<Event>) -> laravel::Result<()> {
    let mut back = false;
    let mut news = Vec::new();
    for event in events {
        match event {
            Event::Back => back = true,
            Event::News { kind, message } => news.push((kind, message)),
        }
    }
    if let Some(message) = compose(news, back).await? {
        send(&PushSubscription::all().await?, &message).await?;
    }

    Ok(())
}

/// El aviso que corresponde, o `None` si ahora no hay que mandar nada.
async fn compose(mut news: Vec<(Kind, Message)>, back: bool) -> laravel::Result<Option<Message>> {
    // Al volver sale el resumen una sola vez: solo lo manda quien logra bajar la marca.
    if back && settings::take_digest_due().await? {
        return summary(&[]).await;
    }
    if news.is_empty() {
        return Ok(None);
    }
    // Si la persona volvió en este mismo pedido, no se mira la hora.
    if !back && settings::reloj().await?.quiet(laravel::now().timestamp()) {
        settings::put("digest_due", json!(true)).await?;

        return Ok(None);
    }
    if news.len() == 1 {
        return Ok(news.pop().map(|(_, message)| message));
    }

    summary(&news).await
}

/// Un solo aviso que dice cuántas cosas esperan. Con `news`, el ejemplo sale de lo recién llegado.
async fn summary(news: &[(Kind, Message)]) -> laravel::Result<Option<Message>> {
    // Una pregunta cerrada sin respuesta tiene applied_at: ya no espera a nadie.
    let pending = Decision::query()
        .with(Decision::station)
        .filter(Decision::answer.is_null())
        .filter(Decision::applied_at.is_null())
        .filter(Decision::station_id.is_in(stations::active_ids()))
        .order_by(Decision::urgent.desc())
        .order_by(Decision::id)
        .get()
        .await?;
    let cards = Card::query()
        .with(Card::station)
        .filter(Card::important.eq(true))
        .filter(Card::read_at.is_null())
        .filter(Card::station_id.is_in(stations::active_ids()))
        .order_by(Card::id)
        .get()
        .await?;
    let messages = unread_messages().await?;
    let first = news
        .iter()
        .find(|(kind, _)| *kind == Kind::Decision)
        .or_else(|| news.first());
    let decisions = if first.is_none_or(|(kind, _)| *kind == Kind::Decision) {
        pending.len()
    } else {
        0
    };

    let mut parts = Vec::new();
    match decisions {
        0 => {}
        1 => parts.push("1 decisión espera su respuesta".to_owned()),
        n => parts.push(format!("{n} decisiones esperan su respuesta")),
    }
    match cards.len() {
        0 => {}
        1 => parts.push("1 aviso importante sin leer".to_owned()),
        n => parts.push(format!("{n} avisos importantes sin leer")),
    }
    match messages.iter().map(|(_, _, total)| total).sum::<i64>() {
        0 => {}
        1 => parts.push("1 mensaje sin leer".to_owned()),
        n => parts.push(format!("{n} mensajes sin leer")),
    }
    if parts.is_empty() {
        return Ok(first.map(|(_, message)| message.clone()));
    }

    let example = if let Some((_, first)) = first {
        let project = first
            .title
            .split_once(" · ")
            .map_or(first.title.as_str(), |(_, project)| project);
        format!("{project}: {}", first.body)
    } else if let Some(decision) = pending.first() {
        format!("{}: {}", decision.station.project, decision.question)
    } else if let Some(card) = cards.first() {
        format!("{}: {}", card.station.project, card.title)
    } else if let Some((project, text, _)) = messages.first() {
        format!("{project}: {text}")
    } else {
        String::new()
    };
    let url = if decisions > 0 { DECISIONS } else { BOARD };

    let last = parts.pop().unwrap_or_default();
    let title = if parts.is_empty() {
        last
    } else {
        format!("{} y {last}", parts.join(", "))
    };

    Ok(Some(message(title, example, url, "coord-resumen")))
}

/// De cada chat que la persona no tiene a la vista: proyecto, primer mensaje sin leer y cuántos son.
async fn unread_messages() -> laravel::Result<Vec<(String, String, i64)>> {
    let presencia = laravel::resolve::<Presencia>().await?;

    Ok(events::unread_by_chat()
        .await?
        .into_iter()
        .filter(|chat| !presencia.chats.active(chat.station_id))
        .map(|chat| (chat.project, chat.text.unwrap_or_default(), chat.total))
        .collect())
}

/// Manda el aviso y borra los dispositivos que ya no existen. Devuelve el último código (0 sin respuesta).
pub async fn send(subscriptions: &[PushSubscription], message: &Message) -> laravel::Result<u16> {
    let gateway = laravel::resolve::<PushGateway>().await?;
    let json = serde_json::to_string(message)?;
    let start = Instant::now();
    let mut status = 0;

    for subscription in subscriptions {
        let left = TOTAL.saturating_sub(start.elapsed());
        if left.is_zero() {
            break;
        }
        // Tope por dispositivo: uno que no contesta no deja sin aviso a los demás.
        status = match gateway.deliver(subscription, &json, left.min(PER_DEVICE)).await {
            Ok(status) => status,
            Err(error) => {
                laravel::report(error);
                0
            }
        };
        if matches!(status, 404 | 410) {
            let gone = PushSubscription::query().filter(PushSubscription::id.eq(subscription.id));
            if let Err(error) = gone.delete().await {
                laravel::report(error);
                status = 0;
            }
        }
    }

    Ok(status)
}

pub fn message(
    title: impl Into<String>,
    body: impl Into<String>,
    url: impl Into<String>,
    tag: impl Into<String>,
) -> Message {
    Message {
        title: title.into(),
        body: clip(body.into()),
        url: url.into(),
        tag: tag.into(),
        path: "/".into(),
    }
}

/// El `mb_strimwidth($texto, 0, 180, '…')` de PHP: los signos anchos cuentan doble.
fn clip(text: String) -> String {
    const WIDTH: usize = 180;
    let width = |c: char| match u32::from(c) {
        0x1100..=0x115F
        | 0x2E80..=0x303E
        | 0x3041..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE6F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1F64F
        | 0x1F900..=0x1F9FF
        | 0x20000..=0x3FFFD => 2,
        _ => 1,
    };
    if text.chars().map(width).sum::<usize>() <= WIDTH {
        return text;
    }
    let mut used = 0;
    let mut cut: String = text
        .chars()
        .take_while(|&c| {
            used += width(c);
            used < WIDTH
        })
        .collect();
    cut.push('…');

    cut
}
