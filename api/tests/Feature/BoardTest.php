<?php

namespace Tests\Feature;

use App\Http\Middleware\AuthenticatePerson;
use App\Models\Card;
use App\Models\Credential;
use App\Models\Host;
use App\Models\Station;
use Carbon\CarbonImmutable;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\DB;
use Tests\TestCase;

class BoardTest extends TestCase
{
    use RefreshDatabase;

    private function person(): static
    {
        return $this->withSession(['person' => AuthenticatePerson::fingerprint()]);
    }

    private function login(string $password = 'clave-de-prueba', string $user = 'persona', string $ip = '203.0.113.8')
    {
        return $this->withServerVariables(['REMOTE_ADDR' => $ip])->postJson('/api/ui/login', compact('user', 'password'));
    }

    private function station(string $section = 'api', array $over = []): Station
    {
        $host = Host::firstOrCreate(['machine_id' => 'm-1'], ['name' => 'PC-1']);

        return Station::create(['host_id' => $host->id, 'root' => '/demo-app', 'section' => $section, 'project' => 'demo-app',
            'goal' => 'MVP', 'tool' => 'claude-code', 'session' => $section, ...$over]);
    }

    public function test_entrar_y_salir(): void
    {
        $this->getJson('/api/ui/session')->assertOk()->assertExactJson(['logged_in' => false])->assertCookie('XSRF-TOKEN');
        $this->getJson('/api/ui/board')->assertUnauthorized();
        $this->login('mala')->assertUnauthorized();
        $this->login(user: 'otro')->assertUnauthorized();
        $this->login()->assertOk();
        $this->getJson('/api/ui/session')->assertExactJson(['logged_in' => true]);
        $this->getJson('/api/ui/board')->assertOk();
        $this->postJson('/api/ui/logout')->assertOk();
        $this->getJson('/api/ui/board')->assertUnauthorized();
    }

    public function test_cambiar_la_contrasena_cierra_la_sesion_y_sin_contrasena_nadie_entra(): void
    {
        $this->login()->assertOk();
        config(['coord.admin_password' => 'otra']);
        $this->getJson('/api/ui/board')->assertUnauthorized();
        config(['coord.admin_password' => '']);
        $this->login('x')->assertUnauthorized();
        config(['coord.admin_password' => null]);
        $this->login('x')->assertUnauthorized();
    }

    public function test_cinco_fallos_frenan_esa_ip_un_minuto(): void
    {
        for ($i = 0; $i < 6; $i++) {
            $this->login()->assertOk(); // los aciertos no cuentan
        }
        for ($i = 0; $i < 5; $i++) {
            $this->login('mala')->assertUnauthorized();
        }
        $this->login()->assertStatus(429)->assertHeader('Retry-After');
        $this->login(ip: '198.51.100.9')->assertOk();
        $this->travel(61)->seconds();
        $this->login()->assertOk();
    }

    public function test_una_credencial_de_agente_no_ve_el_tablero(): void
    {
        $this->getJson('/api/ui/board', ['Authorization' => 'Bearer tok'])->assertForbidden();
    }

    public function test_datos_del_tablero(): void
    {
        $this->travelTo(CarbonImmutable::parse('2026-12-23 14:05', 'America/Lima'));
        $station = $this->station('api', ['done' => 12, 'total' => 30, 'reported_at' => now()]);
        Credential::create(['host_id' => $station->host_id, 'tool' => 'claude-code', 'token_hash' => 'secreto']);

        $response = $this->person()->getJson('/api/ui/board')->assertOk()->assertJsonStructure([
            'now', 'tz', 'updated_at', 'push_key', 'clock' => ['quiet', 'mode', 'quiet_from', 'quiet_to', 'next'],
            'stations' => [['id', 'host_id', 'project', 'root', 'section', 'tool', 'provider', 'model', 'profile', 'branch',
                'goal', 'status', 'note', 'done', 'total', 'reported_at', 'late']],
            'cards', 'decisions', 'leases',
            'hosts' => [['id', 'name', 'os', 'ram_total_mb', 'ram_free_mb', 'cpu_threads', 'cpu_pct', 'temp_c', 'margin_mb',
                'max_temp', 'seen_at', 'credentials' => [['id', 'tool', 'last_used_at']]]],
        ])->assertJsonPath('tz', 'America/Lima')->assertJsonPath('stations.0.late', false)
            ->assertJsonPath('updated_at', $station->reported_at->startOfSecond()->toJSON());
        $this->assertStringNotContainsString('secreto', $response->getContent());
        $this->assertStringNotContainsString('m-1', $response->getContent());
    }

    public function test_agentes_atrasados(): void
    {
        $this->travelTo(CarbonImmutable::parse('2026-12-23 14:01', 'America/Lima'));
        foreach (['working', 'waiting', 'blocked', 'idle', 'done'] as $status) {
            $this->station($status, ['status' => $status, 'reported_at' => now()]);
        }
        $this->travelTo(CarbonImmutable::parse('2026-12-23 14:29', 'America/Lima'));
        $this->station('puntual', ['reported_at' => now()]);
        $this->travelTo(CarbonImmutable::parse('2026-12-23 14:36', 'America/Lima'));

        $late = collect($this->person()->getJson('/api/ui/board')->json('stations'))->where('late', true)->pluck('section');
        $this->assertSame(['blocked', 'waiting', 'working'], $late->sort()->values()->all());
    }

    public function test_marcar_como_leidas_solo_las_pedidas_y_deshacer(): void
    {
        $mine = $this->station();
        $other = $this->station('web', ['project' => 'otra-app']);
        $card = fn (Station $s, string $key, string $col, bool $dropped = false) => Card::create(['station_id' => $s->id,
            'key' => $key, 'col' => $col, 'title' => $key, 'important' => true, 'dropped' => $dropped]);
        $ids = [$card($mine, 'hecha', 'done')->id, $card($mine, 'marcha', 'doing')->id, $card($mine, 'ida', 'todo', true)->id];
        $card($other, 'ajena', 'done');
        $titles = fn () => collect($this->person()->getJson('/api/ui/board')->json('cards'))->pluck('title')->sort()->values()->all();
        $updated = Card::find($ids[1])->updated_at;

        $this->travel(5)->minutes();
        $this->person()->postJson('/api/ui/cards/read', ['ids' => $ids, 'read' => true])->assertOk();
        $this->assertSame(['ajena', 'marcha'], $titles());
        $this->assertNull(Card::where('key', 'ajena')->first()->read_at);
        $this->assertTrue($updated->equalTo(Card::find($ids[1])->updated_at));

        $this->person()->postJson('/api/ui/cards/read', ['ids' => $ids, 'read' => false])->assertOk();
        $this->assertSame(['ajena', 'hecha', 'ida', 'marcha'], $titles());
    }

    public function test_pcs_y_ajustes(): void
    {
        $host = $this->station()->host;
        $this->person()->patchJson("/api/ui/hosts/{$host->id}", ['margin_mb' => 2048, 'max_temp' => 90])->assertOk();
        $this->assertSame([2048, 90], [$host->fresh()->margin_mb, $host->fresh()->max_temp]);
        $this->person()->patchJson("/api/ui/hosts/{$host->id}", ['max_temp' => 500])->assertStatus(422);
        $this->person()->patchJson('/api/ui/hosts/999', ['max_temp' => 90])->assertNotFound();

        $this->travelTo(CarbonImmutable::parse('2026-12-23 10:10', 'America/Lima'));
        $this->person()->putJson('/api/ui/settings', ['mode' => 'away', 'quiet_from' => '23:00', 'quiet_to' => '07:00'])->assertOk();
        $board = $this->person()->getJson('/api/ui/board')->assertJsonPath('clock.mode', 'away')
            ->assertJsonPath('clock.quiet', true)->assertJsonPath('clock.quiet_from', '23:00');
        $this->assertTrue(CarbonImmutable::parse($board->json('clock.next'))->equalTo(CarbonImmutable::parse('2026-12-23 11:00', 'America/Lima')));
        $this->person()->putJson('/api/ui/settings', ['mode' => 'auto', 'quiet_from' => '25:00', 'quiet_to' => '07:00'])->assertStatus(422);
    }

    public function test_sin_una_consulta_por_puesto(): void
    {
        $count = function () {
            DB::flushQueryLog();
            DB::enableQueryLog();
            $this->person()->getJson('/api/ui/board')->assertOk();

            return count(DB::getQueryLog());
        };
        $this->station();
        $one = $count();
        foreach (['web', 'cli', 'docs'] as $section) {
            $this->station($section);
        }
        $this->assertSame($one, $count());
    }
}
