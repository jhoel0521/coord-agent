<?php

namespace Tests\Feature;

use App\Coord\Leases;
use App\Http\Middleware\AuthenticatePerson;
use App\Models\Card;
use App\Models\Credential;
use App\Models\Host;
use App\Models\Lease;
use App\Models\PushSubscription;
use App\Models\Station;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use Illuminate\Testing\TestResponse;
use Symfony\Component\Process\Process;
use Tests\TestCase;

class LeaseTest extends TestCase
{
    use RefreshDatabase;

    /** @var array<string, array{token: string, who: array, station: Station}> */
    private array $pcs = [];

    private array $sample = [
        'os' => 'windows', 'ram_total_mb' => 16384, 'ram_free_mb' => 14000,
        'cpu_threads' => 8, 'cpu_pct' => 10, 'temp_c' => 50,
    ];

    protected function setUp(): void
    {
        parent::setUp();
        $this->pc('PC-1');
    }

    private function pc(string $name, ?string $connection = null): void
    {
        $host = Host::on($connection)->create(['machine_id' => "id-{$name}", 'name' => $name]);
        Credential::on($connection)->create(['host_id' => $host->id, 'tool' => 'claude-code', 'token_hash' => hash('sha256', "clave-{$name}")]);
        $station = Station::on($connection)->create(['host_id' => $host->id, 'root' => '/demo-app', 'section' => 'api',
            'project' => 'demo-app', 'goal' => 'Terminar', 'tool' => 'claude-code', 'session' => 's1']);
        $this->pcs[$name] = ['token' => "clave-{$name}", 'station' => $station,
            'who' => ['root' => '/demo-app', 'section' => 'api', 'session' => 's1']];
    }

    private function send(string $path, array $body, string $pc = 'PC-1'): TestResponse
    {
        return $this->withToken($this->pcs[$pc]['token'])->postJson("/api/v1/{$path}", $body);
    }

    private function ask(int $ram, int $cpu = 1, string $label = 'pruebas', string $pc = 'PC-1', array $host = []): TestResponse
    {
        return $this->send('leases', ['who' => $this->pcs[$pc]['who'], 'label' => $label, 'ram_mb' => $ram,
            'cpu' => $cpu, 'host' => [...$this->sample, ...$host]], $pc);
    }

    private function beat(int $id, int $used = 0, array $host = [], string $pc = 'PC-1'): TestResponse
    {
        return $this->send("leases/{$id}/beat", ['used_mb' => $used, 'host' => [...$this->sample, ...$host]], $pc);
    }

    private function end(int $id, string $outcome = 'finished', array $more = [], string $pc = 'PC-1'): TestResponse
    {
        return $this->send("leases/{$id}/end", ['outcome' => $outcome, ...$more], $pc);
    }

    private function statusOf(int $id): string
    {
        return Lease::findOrFail($id)->status;
    }

    public function test_enough_room_starts_and_updates_the_pc(): void
    {
        $id = $this->ask(4096)->assertCreated()
            ->assertJson(['status' => 'running', 'reason' => null, 'position' => null])->json('id');

        $lease = Lease::findOrFail($id);
        $this->assertTrue($lease->heavy);
        $this->assertNotNull($lease->started_at);
        $this->assertEqualsWithDelta(90, now()->diffInSeconds($lease->expires_at), 2);
        $host = Host::first();
        $this->assertSame([14000, 50.0], [$host->ram_free_mb, $host->temp_c]);
        $this->assertNotNull($host->seen_at);

        $this->beat($id, 100, ['temp_c' => null, 'ram_free_mb' => 9000])->assertOk()
            ->assertExactJson(['status' => 'running', 'reason' => null, 'position' => null, 'kill' => false]);
        $this->assertSame([9000, null], [Host::first()->ram_free_mb, Host::first()->temp_c]);
    }

    public function test_not_enough_ram_waits_and_says_how_much_is_missing(): void
    {
        $this->ask(6144, host: ['ram_free_mb' => 5222])->assertCreated()->assertJson([
            'status' => 'queued', 'position' => 1,
            'reason' => 'Falta RAM: pide 6,0 GB y hay 2,1 GB para reservar',
        ]);
    }

    public function test_impossible_requests_are_rejected_at_once(): void
    {
        $this->ask(13313)->assertStatus(422)->assertJsonStructure(['message']);
        $this->ask(100, 9)->assertStatus(422)->assertJsonStructure(['message']);
        $this->assertSame(0, Lease::count());
        $this->ask(13312, 8, host: ['ram_free_mb' => 16384])->assertCreated()->assertJson(['status' => 'running']);
    }

    public function test_one_heavy_test_per_pc_and_the_next_starts_when_it_ends(): void
    {
        $this->pc('PC-2');
        $first = $this->ask(4096, label: 'e2e')->json('id');
        $second = $this->ask(4096)->assertJson(['status' => 'queued', 'reason' => 'Hay otra prueba pesada en marcha: e2e'])->json('id');
        $this->ask(4096, pc: 'PC-2')->assertJson(['status' => 'running']);

        $this->end($first, 'finished', ['exit_code' => 7, 'peak_mb' => 3000])->assertOk()->assertExactJson(['ok' => true]);

        $this->assertSame('running', $this->statusOf($second));
        $lease = Lease::findOrFail($first);
        $this->assertSame(['finished', 7, 3000], [$lease->status, $lease->exit_code, $lease->peak_mb]);
    }

    public function test_the_server_decides_what_is_heavy(): void
    {
        $heavy = fn (int $ram, int $cpu) => Lease::findOrFail($this->send('leases', [
            'who' => $this->pcs['PC-1']['who'], 'label' => 'x', 'ram_mb' => $ram, 'cpu' => $cpu,
            'heavy' => false, 'host' => $this->sample,
        ])->json('id'))->heavy;

        $this->assertTrue($heavy(3072, 1));
        $this->assertTrue($heavy(100, 4));
        $this->assertFalse($heavy(3071, 3));
    }

    public function test_small_test_runs_beside_a_waiting_big_one_only_if_it_takes_nothing_from_it(): void
    {
        $this->ask(4096, label: 'e2e')->assertJson(['status' => 'running']);
        // Quedan 6832 para reservar y la pesada que espera aparta 5000.
        $big = $this->ask(5000)->assertJson(['status' => 'queued', 'position' => 1])->json('id');
        $this->ask(1000)->assertJson(['status' => 'running']);
        // Ahora quedan 5832: con 2000 le quitaría RAM a la grande.
        $this->ask(2000)->assertJson(['status' => 'queued', 'position' => 2]);
        $this->assertSame(['queued', 1], [$this->statusOf($big), Lease::findOrFail($big)->position]);
    }

    public function test_nothing_jumps_over_one_that_waits_for_ram(): void
    {
        $first = $this->ask(8000, host: ['ram_free_mb' => 9000])->assertJson(['status' => 'queued'])->json('id');
        // Solas cabrían, pero usarían la RAM que pidió la primera, pesada o no.
        $this->ask(3072, host: ['ram_free_mb' => 9000])->assertJson(['status' => 'queued', 'position' => 2]);
        $this->ask(500, host: ['ram_free_mb' => 9000])->assertJson(['status' => 'queued', 'position' => 3]);

        $this->beat($first, host: ['ram_free_mb' => 12000])->assertJson(['status' => 'running']);
    }

    public function test_cpu_and_temperature_also_hold_the_queue(): void
    {
        $this->ask(100, host: ['temp_c' => 88])
            ->assertJson(['status' => 'queued', 'reason' => 'La PC está caliente: 88 °C (límite 85 °C)']);
        Lease::query()->delete();
        $this->ask(4096, host: ['cpu_pct' => 93.4])->assertJson(['reason' => 'La CPU está al 93 %']);
        Lease::query()->delete();
        $this->ask(100, 3)->assertJson(['status' => 'running']);
        $this->ask(100, 3)->assertJson(['status' => 'running']);
        $this->ask(100, 3)->assertJson(['status' => 'queued', 'reason' => 'No quedan hilos de CPU sin reservar']);
    }

    public function test_silence_releases_the_reservation_and_the_queue_moves(): void
    {
        $first = $this->ask(4096)->json('id');
        $second = $this->ask(4096)->json('id');
        $this->travel(40)->seconds();
        $this->beat($second);
        $this->travel(40)->seconds();
        $this->beat($second)->assertJson(['status' => 'queued']);
        $this->travel(11)->seconds();

        // Cualquier pedido limpia, también uno de la persona.
        $this->getJson('/api/ui/session')->assertOk();
        $this->assertSame(['expired', 'running'], [$this->statusOf($first), $this->statusOf($second)]);
    }

    public function test_a_late_beat_revives_with_the_state_it_had(): void
    {
        $first = $this->ask(4096)->json('id');
        $second = $this->ask(4096)->json('id');
        $this->travel(46)->seconds();
        $this->getJson('/api/ui/session');
        $this->assertSame('lost', $this->statusOf($second));
        $this->beat($second)->assertJson(['status' => 'queued', 'position' => 1]);

        $this->travel(40)->seconds();
        $this->beat($second);
        $this->travel(10)->seconds();
        $this->getJson('/api/ui/session');
        $this->assertSame(['expired', 'running'], [$this->statusOf($first), $this->statusOf($second)]);

        $this->beat($first)->assertJson(['status' => 'running', 'kill' => false]);
        $this->assertSame('running', $this->statusOf($second));
        $this->assertNull(Lease::findOrFail($first)->ended_at);
        $third = $this->ask(4096)->assertJson(['status' => 'queued'])->json('id');
        $this->end($first);
        $this->assertSame('queued', $this->statusOf($third));
        $this->end($second);
        $this->assertSame('running', $this->statusOf($third));
    }

    public function test_sweep_does_not_write_when_nothing_expired(): void
    {
        $this->ask(100);
        DB::enableQueryLog();
        Leases::sweep();

        $queries = array_column(DB::getQueryLog(), 'query');
        $this->assertNotEmpty($queries);
        foreach ($queries as $query) {
            $this->assertStringStartsWith('select', $query);
        }
    }

    public function test_the_person_releases_a_reservation(): void
    {
        $first = $this->ask(4096)->json('id');
        $second = $this->ask(4096)->json('id');

        $this->asPerson()->deleteJson("/api/ui/leases/{$first}")->assertOk();

        $this->assertSame('running', $this->statusOf($second));
        $this->beat($first)->assertOk()->assertJson(['status' => 'cancelled', 'kill' => false]);
        $this->end($first)->assertOk();
        $this->assertSame('cancelled', $this->statusOf($first));

        // Una vencida que la persona libera ya no revive.
        $this->travel(91)->seconds();
        $this->getJson('/api/ui/session');
        $this->asPerson()->deleteJson("/api/ui/leases/{$second}")->assertOk();
        $this->beat($second)->assertJson(['status' => 'cancelled']);
        $this->asPerson()->deleteJson('/api/ui/leases/999')->assertNotFound();
    }

    public function test_releasing_a_station_moves_the_queue(): void
    {
        $first = $this->ask(4096)->json('id');
        $other = Station::create([...$this->pcs['PC-1']['station']->only('host_id', 'root', 'project', 'goal', 'tool', 'session'), 'section' => 'web']);
        $this->pcs['PC-1']['who']['section'] = 'web';
        $second = $this->ask(4096)->json('id');

        Leases::releaseStation($this->pcs['PC-1']['station']);

        $this->assertSame(['cancelled', 'running'], [$this->statusOf($first), $this->statusOf($second)]);
        $this->assertSame($other->id, Lease::findOrFail($second)->station_id);
    }

    public function test_low_ram_cuts_only_the_one_that_exceeded_the_most(): void
    {
        $greedy = $this->ask(2000)->json('id');
        $quiet = $this->ask(2000)->json('id');
        $big = $this->ask(3000)->json('id');
        $low = ['ram_free_mb' => 1023];
        $this->beat($greedy, 6000);
        $this->beat($big, 3200);

        // Una lectura sola no corta, y una buena vuelve la cuenta a cero.
        $this->beat($quiet, 1000, $low)->assertJson(['kill' => false]);
        $this->beat($quiet, 1000, ['ram_free_mb' => 1024])->assertJson(['kill' => false]);
        $this->beat($quiet, 1000, $low)->assertJson(['kill' => false]);
        $this->assertNull(Lease::findOrFail($greedy)->kill_at);

        $this->beat($quiet, 1000, $low)->assertJson(['kill' => false]);
        $this->assertNotNull(Lease::findOrFail($greedy)->kill_at);
        $this->beat($big, 9000, $low)->assertJson(['kill' => false]);
        $this->beat($big, 9000, $low)->assertJson(['kill' => false]); // no se elige otra
        // Con la RAM recuperada no se corta, ni siquiera a la elegida.
        $this->beat($greedy, 6000, ['ram_free_mb' => 5000])->assertJson(['kill' => false]);
        $this->beat($greedy, 6000, $low)->assertJson(['status' => 'running', 'kill' => true]);

        // Si no termina en 15 s, se puede elegir de nuevo.
        $this->travel(16)->seconds();
        $this->beat($big, 9000, $low)->assertJson(['kill' => true]);
    }

    public function test_low_ram_without_excess_cuts_the_one_using_the_most(): void
    {
        $small = $this->ask(2000)->json('id');
        $large = $this->ask(5000)->json('id');
        $low = ['ram_free_mb' => 500];
        $this->beat($large, 4000);

        $this->beat($small, 1500, $low)->assertJson(['kill' => false]);
        $this->beat($small, 1500, $low)->assertJson(['kill' => false]);
        $this->beat($large, 4000, $low)->assertJson(['kill' => true]);

        // Al terminar la cortada, las demás cuentan de nuevo desde cero.
        $this->end($large, 'killed');
        $this->beat($small, 1500, $low)->assertJson(['kill' => false]);
        $this->beat($small, 1500, $low)->assertJson(['kill' => true]);
    }

    public function test_a_killed_test_leaves_one_important_card_and_one_notice(): void
    {
        $sent = [];
        app()->instance('coord.push', function ($subscription, string $json) use (&$sent) {
            $sent[] = json_decode($json, true);

            return 201;
        });
        config(['coord.timezone' => 'UTC']);
        $this->travelTo(now()->setTime(12, 0));
        PushSubscription::create(['endpoint' => 'https://tablero.example/push/1', 'p256dh' => 'p', 'auth' => 'a']);
        $id = $this->ask(4096, label: 'e2e')->json('id');
        $this->beat($id, 12288);

        $this->end($id, 'killed', ['peak_mb' => 12000])->assertOk();
        $this->end($id, 'killed')->assertOk()->assertExactJson(['ok' => true]);
        $this->end($id, 'finished', ['exit_code' => 0])->assertOk();

        $this->assertSame(['killed', null], [$this->statusOf($id), Lease::findOrFail($id)->exit_code]);
        $card = Card::sole();
        $this->assertSame(["kill-{$id}", 'done', true, $this->pcs['PC-1']['station']->id],
            [$card->key, $card->col, $card->important, $card->station_id]);
        $this->assertStringContainsString('«e2e» había reservado 4,0 GB y llegó a usar 12,0 GB', $card->summary);
        $this->assertCount(1, $sent);
        $this->assertSame('Prueba cortada · demo-app', $sent[0]['title']);
        $this->assertSame('/?tab=tablero', $sent[0]['url']);
    }

    public function test_another_pc_cannot_beat_or_end_a_reservation(): void
    {
        $this->pc('PC-2');
        $id = $this->ask(4096)->json('id');

        $this->beat($id, pc: 'PC-2')->assertNotFound()->assertJsonStructure(['message']);
        $this->end($id, 'killed', pc: 'PC-2')->assertNotFound()->assertJsonStructure(['message']);

        $this->assertSame('running', $this->statusOf($id));
        $this->assertSame(0, Card::count());
    }

    public function test_another_session_cannot_ask_but_beats_still_count(): void
    {
        $id = $this->ask(4096)->json('id');
        $this->pcs['PC-1']['station']->update(['session' => 's2']);

        $this->ask(100)->assertStatus(409);
        $this->beat($id, 200)->assertOk()->assertJson(['status' => 'running']);
        $this->end($id)->assertOk();
    }

    /** Dos procesos de verdad piden a la vez una prueba pesada sobre el mismo archivo. */
    public function test_two_processes_never_get_two_heavy_tests(): void
    {
        $dir = sys_get_temp_dir().'/coord-carrera-'.bin2hex(random_bytes(6));
        File::makeDirectory($dir);
        File::put("{$dir}/pide.php", <<<'PHP'
        <?php
        [, $base, $dir, $me, $body] = $argv;
        require "{$base}/vendor/autoload.php";
        $app = require "{$base}/bootstrap/app.php";
        $kernel = $app->make(Illuminate\Contracts\Http\Kernel::class);
        $kernel->bootstrap();
        // Alarga el hueco entre leer y escribir, y lo desfasa al azar, para que los dos procesos se crucen.
        Illuminate\Support\Facades\DB::listen(function ($query) {
            if (preg_match('/^select \* from "(hosts|leases)"/', $query->sql)) {
                usleep(random_int(10_000, 90_000));
            }
        });
        touch("{$dir}/listo-{$me}");
        for ($i = 0; ! file_exists("{$dir}/ya") && $i < 20000; $i++) {
            usleep(1000);
        }
        $response = $kernel->handle(Illuminate\Http\Request::create('/api/v1/leases', 'POST', server: [
            'HTTP_AUTHORIZATION' => 'Bearer clave-PC-9', 'CONTENT_TYPE' => 'application/json', 'HTTP_ACCEPT' => 'application/json',
        ], content: $body));
        echo $response->getStatusCode(), ' ', $response->getContent();
        PHP);

        config(['database.connections.carrera' => [...config('database.connections.sqlite'), 'database' => "{$dir}/base.sqlite"]]);
        touch("{$dir}/base.sqlite");

        try {
            Artisan::call('migrate', ['--database' => 'carrera', '--force' => true]);
            $this->pc('PC-9', 'carrera');
            $body = json_encode(['who' => $this->pcs['PC-9']['who'], 'label' => 'e2e', 'ram_mb' => 4096, 'cpu' => 1, 'host' => $this->sample]);

            for ($round = 1; $round <= 20; $round++) {
                Lease::on('carrera')->delete();
                File::delete(["{$dir}/ya", "{$dir}/listo-a", "{$dir}/listo-b"]);
                $processes = [];
                foreach (['a', 'b'] as $me) {
                    $processes[$me] = new Process([PHP_BINARY, "{$dir}/pide.php", base_path(), $dir, $me, $body],
                        env: ['DB_DATABASE' => "{$dir}/base.sqlite"], timeout: 60);
                    $processes[$me]->start();
                }
                for ($i = 0; $i < 20000 && ! (file_exists("{$dir}/listo-a") && file_exists("{$dir}/listo-b")); $i++) {
                    usleep(1000);
                }
                touch("{$dir}/ya");

                $answers = [];
                foreach ($processes as $process) {
                    $process->wait();
                    [$code, $json] = explode(' ', $process->getOutput().' ', 2);
                    $this->assertSame('201', $code, "Ronda {$round}: ".$process->getOutput().$process->getErrorOutput());
                    $answers[] = json_decode(trim($json), true)['status'];
                }
                sort($answers);
                $this->assertSame(['queued', 'running'], $answers, "Ronda {$round}");
                $this->assertSame(1, Lease::on('carrera')->where('status', 'running')->count(), "Ronda {$round}");
            }
        } finally {
            DB::purge('carrera');
            File::deleteDirectory($dir);
        }
    }

    private function asPerson(): static
    {
        return $this->withSession(['person' => AuthenticatePerson::fingerprint()])->withoutToken();
    }
}
