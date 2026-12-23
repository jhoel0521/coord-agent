<?php

namespace App\Coord;

use App\Models\Card;
use App\Models\Decision;
use App\Models\Lease;
use App\Models\PushSubscription;
use ArrayObject;
use GuzzleHttp\Client;
use GuzzleHttp\HandlerStack;
use Illuminate\Support\Facades\DB;
use Minishlink\WebPush\Subscription;
use Minishlink\WebPush\WebPush;
use Throwable;

use function Illuminate\Support\defer;

/** Avisos push: lo del mismo pedido sale junto, una vez confirmado y después de responder. */
final class Notifier
{
    private const DECISIONS = '/?tab=decisiones';

    private const BOARD = '/?tab=tablero';

    public static function decisionCreated(Decision $decision): void
    {
        self::add('decision', self::message(
            "Decisión pendiente · {$decision->station->project}", $decision->question, self::DECISIONS, "decision-{$decision->id}",
        ));
    }

    public static function importantCard(Card $card): void
    {
        self::add('card', self::message(
            "Aviso importante · {$card->station->project}", $card->title, self::BOARD, "card-{$card->id}",
        ));
    }

    public static function testKilled(Lease $reservation): void
    {
        self::add('card', self::message(
            "Prueba cortada · {$reservation->station->project}",
            "La PC {$reservation->host->name} se quedó casi sin RAM y se cortó «{$reservation->label}».",
            self::BOARD, "kill-{$reservation->id}",
        ));
    }

    public static function personIsBack(): void
    {
        self::add('back');
    }

    /**
     * Manda un aviso a esos dispositivos, con 5 s en total, y borra los que ya no existen.
     * Devuelve el último código HTTP (0 si no hubo respuesta).
     * Para probar sin enviar: app()->instance('coord.push', fn ($suscripcion, $json, $segundos) => 201).
     */
    public static function send(iterable $subscriptions, array $message): int
    {
        $send = app()->bound('coord.push') ? app('coord.push') : self::deliver(...);
        $json = json_encode($message, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
        $deadline = microtime(true) + 5;
        $status = 0;

        foreach ($subscriptions as $subscription) {
            $left = $deadline - microtime(true);
            if ($left <= 0) {
                break;
            }
            try {
                // Tope por dispositivo: uno que no contesta no deja sin aviso a los demás.
                $status = $send($subscription, $json, min(2.0, $left));
                if ($status === 404 || $status === 410) {
                    $subscription->delete();
                }
            } catch (Throwable $e) {
                $status = 0;
                report($e);
            }
        }

        return $status;
    }

    /** El envío real. $handler solo lo usan las pruebas. */
    public static function deliver(PushSubscription $subscription, string $json, float $seconds, ?callable $handler = null): int
    {
        $keys = json_decode(file_get_contents(config('coord.vapid_path')), true, flags: JSON_THROW_ON_ERROR);
        $client = new Client([
            'timeout' => $seconds,
            'connect_timeout' => $seconds,
            'allow_redirects' => false,
            'handler' => HandlerStack::create($handler),
        ]);
        $push = new WebPush(['VAPID' => [
            'subject' => config('app.url'),
            'publicKey' => $keys['publicKey'],
            'privateKey' => $keys['privateKey'],
        ]], [], $client);

        $report = $push->sendOneNotification(
            new Subscription($subscription->endpoint, $subscription->p256dh, $subscription->auth, 'aes128gcm'), $json,
        );

        return $report->getResponse()?->getStatusCode() ?? 0;
    }

    public static function message(string $title, string $body, string $url, string $tag): array
    {
        return ['title' => $title, 'body' => mb_strimwidth($body, 0, 180, '…'), 'url' => $url, 'tag' => $tag];
    }

    private static function add(string $type, array $message = []): void
    {
        // Si la transacción se deshace, no queda nada que avisar.
        DB::afterCommit(function () use ($type, $message) {
            if (! app()->bound('coord.notices')) {
                app()->instance('coord.notices', new ArrayObject);
            }
            app('coord.notices')[] = [$type, $message];
            defer(self::flush(...), 'coord-notices')->always();
        });
    }

    private static function flush(): void
    {
        $events = collect(app('coord.notices')->exchangeArray([]));

        try {
            $message = self::compose(
                $events->reject(fn (array $e) => $e[0] === 'back')->values()->all(),
                $events->contains(fn (array $e) => $e[0] === 'back'),
            );
            if ($message) {
                self::send(PushSubscription::all(), $message);
            }
        } catch (Throwable $e) {
            report($e);
        }
    }

    /** El aviso que corresponde, o null si ahora no hay que mandar nada. */
    private static function compose(array $news, bool $back): ?array
    {
        // Al volver sale el resumen una sola vez: solo lo manda quien logra bajar la marca.
        if ($back && DB::table('settings')->where('key', 'digest_due')->where('value', 'true')->update(['value' => 'false'])) {
            return self::summary();
        }
        if (! $news) {
            return null;
        }
        // Si la persona volvió en este mismo pedido, no se mira la hora.
        if (! $back && Clock::current()->quiet(now())) {
            Settings::put(['digest_due' => true]);

            return null;
        }

        return count($news) === 1 ? $news[0][1] : self::summary($news);
    }

    /** Un solo aviso que dice cuántas cosas esperan. Con $news, el ejemplo sale de lo recién llegado. */
    private static function summary(array $news = []): ?array
    {
        // Una pregunta cerrada sin respuesta tiene applied_at: ya no espera a nadie.
        $pending = Decision::with('station')->whereNull('answer')->whereNull('applied_at')
            ->orderByDesc('urgent')->orderBy('id')->get();
        $cards = Card::with('station')->where('important', true)->whereNull('read_at')->orderBy('id')->get();
        $first = collect($news)->first(fn (array $e) => $e[0] === 'decision') ?? $news[0] ?? null;
        $decisions = ! $news || $first[0] === 'decision' ? $pending->count() : 0;

        $parts = [];
        if ($decisions) {
            $parts[] = $decisions === 1 ? '1 decisión espera su respuesta' : "{$decisions} decisiones esperan su respuesta";
        }
        if ($cards->count()) {
            $parts[] = $cards->count() === 1 ? '1 aviso importante sin leer' : "{$cards->count()} avisos importantes sin leer";
        }
        if (! $parts) {
            return $first[1] ?? null;
        }

        $example = match (true) {
            $first !== null => preg_replace('/^.*? · /u', '', $first[1]['title']).': '.$first[1]['body'],
            $pending->isNotEmpty() => "{$pending[0]->station->project}: {$pending[0]->question}",
            default => "{$cards[0]->station->project}: {$cards[0]->title}",
        };

        return self::message(implode(' y ', $parts), $example, $decisions ? self::DECISIONS : self::BOARD, 'coord-resumen');
    }
}
