<?php

namespace Tests\Feature;

use App\Coord\Notifier;
use App\Coord\Settings;
use App\Http\Middleware\AuthenticatePerson;
use App\Models\Card;
use App\Models\Decision;
use App\Models\Host;
use App\Models\PushSubscription;
use App\Models\Station;
use Carbon\CarbonImmutable;
use GuzzleHttp\Handler\MockHandler;
use GuzzleHttp\Psr7\Response;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use Illuminate\Support\Facades\Route;
use Minishlink\WebPush\VAPID;
use RuntimeException;
use Tests\TestCase;

class PushTest extends TestCase
{
    use RefreshDatabase;

    private array $sent = [];

    private int $answer = 201;

    private Station $station;

    protected function setUp(): void
    {
        parent::setUp();
        config(['coord.timezone' => 'America/Lima']);
        $this->at('12:00');

        app()->instance('coord.push', function (PushSubscription $to, string $json, float $seconds) {
            $this->sent[] = [...json_decode($json, true), 'to' => $to->endpoint];

            return $this->answer;
        });

        $host = Host::create(['machine_id' => 'id-1', 'name' => 'PC-1']);
        $this->station = Station::create(['host_id' => $host->id, 'root' => '/demo-app', 'section' => 'api',
            'project' => 'demo-app', 'goal' => 'Terminar', 'tool' => 'claude-code', 'session' => 's1']);

        // Un pedido cualquiera que avisa dentro de una transacción, como los de los agentes.
        Route::post('_prueba', function () {
            DB::transaction(function () {
                foreach ((array) request('do') as $step) {
                    match ($step) {
                        'decision' => Notifier::decisionCreated($this->decision()),
                        'card' => Notifier::importantCard($this->card()),
                        'back' => Notifier::personIsBack(),
                        'fail' => throw new RuntimeException('se deshace'),
                    };
                }
            });

            return ['ok' => true];
        });
    }

    private function at(string $time, string $day = '2026-12-23'): void
    {
        $this->travelTo(CarbonImmutable::parse("{$day} {$time}", 'America/Lima'));
    }

    private function decision(): Decision
    {
        $n = Decision::count() + 1;

        return Decision::create(['station_id' => $this->station->id, 'key' => "d{$n}", 'question' => "¿Pregunta {$n}?", 'options' => []]);
    }

    private function card(): Card
    {
        $n = Card::count() + 1;

        return Card::create(['station_id' => $this->station->id, 'key' => "c{$n}", 'col' => 'done', 'important' => true, 'title' => "Se publicó {$n}"]);
    }

    private function device(int $n = 1): PushSubscription
    {
        return PushSubscription::create(['endpoint' => "https://tablero.example/push/{$n}", 'p256dh' => 'p', 'auth' => 'a']);
    }

    private function happens(string ...$steps): void
    {
        $this->postJson('/_prueba', ['do' => $steps]);
    }

    private function asPerson(): static
    {
        return $this->withSession(['person' => AuthenticatePerson::fingerprint()]);
    }

    public function test_one_decision_names_the_project_and_the_question(): void
    {
        $this->device();
        $this->happens('decision');

        $this->assertSame([[
            'title' => 'Decisión pendiente · demo-app', 'body' => '¿Pregunta 1?', 'url' => '/?tab=decisiones',
            'tag' => 'decision-1', 'to' => 'https://tablero.example/push/1',
        ]], $this->sent);
    }

    public function test_several_in_one_request_become_one_notice(): void
    {
        $this->device();
        $this->happens('decision', 'decision', 'decision', 'decision', 'decision');

        $this->assertCount(1, $this->sent);
        $this->assertSame('5 decisiones esperan su respuesta', $this->sent[0]['title']);
        $this->assertSame('demo-app: ¿Pregunta 1?', $this->sent[0]['body']);
        $this->assertSame('/?tab=decisiones', $this->sent[0]['url']);

        $this->sent = [];
        Decision::query()->delete();
        $this->happens('card', 'card');
        $this->assertCount(1, $this->sent);
        $this->assertSame(['2 avisos importantes sin leer', '/?tab=tablero'], [$this->sent[0]['title'], $this->sent[0]['url']]);
    }

    public function test_an_important_card_opens_the_board(): void
    {
        $this->device();
        $this->happens('card');

        $this->assertSame(['Aviso importante · demo-app', 'Se publicó 1', '/?tab=tablero'],
            [$this->sent[0]['title'], $this->sent[0]['body'], $this->sent[0]['url']]);
    }

    public function test_nothing_is_sent_if_the_transaction_is_rolled_back(): void
    {
        $this->device();
        $this->happens('decision', 'fail');

        $this->assertSame([], $this->sent);
    }

    public function test_silent_at_night_and_one_summary_with_the_report_of_eight(): void
    {
        $this->device();
        $this->at('23:15');
        $this->happens('decision');
        $this->happens('decision');
        $this->assertSame([], $this->sent);
        $this->assertTrue(Settings::all()['digest_due']);

        $this->at('07:58', '2026-12-24'); // el reporte de las 08:00 puede llegar un poco antes
        $this->happens('back');
        $this->happens('back');

        $this->assertCount(1, $this->sent);
        $this->assertSame('2 decisiones esperan su respuesta', $this->sent[0]['title']);
        $this->assertFalse(Settings::all()['digest_due']);
    }

    public function test_a_new_decision_and_the_return_in_one_request_give_one_notice(): void
    {
        $this->device();
        foreach ([['back', 'decision'], ['decision', 'back']] as $steps) {
            $this->at('23:15');
            $this->happens('decision');
            $this->sent = [];

            $this->at('07:59', '2026-12-24');
            $this->happens(...$steps);

            $this->assertCount(1, $this->sent);
            $this->assertFalse(Settings::all()['digest_due']);
        }

        // Sin nada pendiente de la noche, la nueva sale igual: la persona ya volvió.
        $this->sent = [];
        $this->happens('back', 'decision');
        $this->assertCount(1, $this->sent);
    }

    public function test_returning_with_nothing_pending_sends_nothing(): void
    {
        $this->device();
        $this->happens('back');
        $this->at('23:15');
        $this->happens('decision');
        Decision::query()->update(['answer' => 'sí']);
        $this->at('08:00', '2026-12-24');
        $this->happens('back');

        $this->assertSame([], $this->sent);
    }

    public function test_travel_mode_is_silent_all_day(): void
    {
        $this->device();
        Settings::put(['mode' => 'away']);
        $this->happens('decision');
        $this->assertSame([], $this->sent);

        Settings::put(['mode' => 'auto']);
        $this->happens('back');
        $this->assertCount(1, $this->sent);
    }

    public function test_expired_devices_are_removed_and_failures_do_not_break_the_request(): void
    {
        $this->device();
        foreach ([404, 410] as $gone) {
            $this->device($gone);
            $this->answer = $gone;
            $this->happens('decision');
        }
        $this->assertSame(0, PushSubscription::count());

        $this->device();
        $this->answer = 500;
        $this->happens('decision');
        $this->assertSame(1, PushSubscription::count());

        app()->instance('coord.push', fn () => throw new RuntimeException('sin red'));
        $this->postJson('/_prueba', ['do' => ['decision']])->assertOk();
    }

    public function test_sending_stops_after_five_seconds_in_total(): void
    {
        $limits = [];
        app()->instance('coord.push', function ($to, $json, float $seconds) use (&$limits) {
            $limits[] = $seconds;
            usleep(1_800_000);

            return 0;
        });

        Notifier::send(array_map($this->device(...), [1, 2, 3, 4, 5]), ['title' => 'x']);

        $this->assertCount(3, $limits);
        $this->assertEquals(2.0, $limits[0]);
        $this->assertLessThan(1.5, $limits[2]);
    }

    public function test_the_person_enables_tries_and_disables_a_device(): void
    {
        $endpoint = 'https://tablero.example/push/celular';
        $this->device(); // otro dispositivo: la prueba no le llega

        $try = fn () => $this->asPerson()->postJson('/api/ui/push/test', ['endpoint' => $endpoint]);
        $try()->assertNotFound()->assertExactJson(['message' => 'Primero active los avisos en este dispositivo y después pruebe.']);
        $this->asPerson()->postJson('/api/ui/push/test')->assertStatus(422);
        $this->assertSame([], $this->sent);
        $this->asPerson()->postJson('/api/ui/push', ['endpoint' => 'http://tablero.example/x', 'keys' => ['p256dh' => 'p', 'auth' => 'a']])
            ->assertStatus(422);
        foreach (['uno', 'dos'] as $key) {
            $this->asPerson()->postJson('/api/ui/push', ['endpoint' => $endpoint, 'keys' => ['p256dh' => $key, 'auth' => 'a']])->assertOk();
        }
        $this->assertSame('dos', PushSubscription::where('endpoint', $endpoint)->sole()->p256dh);

        $this->at('23:15'); // la prueba sale aunque sea de noche
        $try()->assertOk();
        $this->assertSame([$endpoint], array_column($this->sent, 'to'));

        $this->answer = 500;
        $try()->assertStatus(422);

        $this->asPerson()->deleteJson('/api/ui/push', ['endpoint' => $endpoint])->assertOk();
        $this->assertSame(1, PushSubscription::count());
        $try()->assertNotFound();
    }

    /** El envío real, sin red: cifrado, claves VAPID y código de respuesta. */
    public function test_real_delivery_encrypts_and_returns_the_status(): void
    {
        if (! openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1'])) {
            $this->markTestSkipped('OpenSSL no crea claves EC aquí: en Windows defina OPENSSL_CONF con el openssl.cnf de PHP.');
        }

        $path = sys_get_temp_dir().'/coord-vapid-'.bin2hex(random_bytes(6)).'.json';
        File::put($path, json_encode(VAPID::createVapidKeys()));
        config(['coord.vapid_path' => $path]);
        $device = new PushSubscription([
            'endpoint' => 'https://tablero.example/push/1',
            'p256dh' => VAPID::createVapidKeys()['publicKey'],
            'auth' => rtrim(strtr(base64_encode(random_bytes(16)), '+/', '-_'), '='),
        ]);
        $mock = new MockHandler([new Response(410)]);

        try {
            $status = Notifier::deliver($device, '{"title":"secreto"}', 2.0, $mock);
        } finally {
            File::delete($path);
        }

        $this->assertSame(410, $status);
        $request = $mock->getLastRequest();
        $this->assertSame(['POST', 'aes128gcm'], [$request->getMethod(), $request->getHeaderLine('Content-Encoding')]);
        $this->assertStringStartsWith('vapid ', $request->getHeaderLine('Authorization'));
        $this->assertStringNotContainsString('secreto', (string) $request->getBody());
        $this->assertEquals(2.0, $mock->getLastOptions()['timeout']);
    }
}
