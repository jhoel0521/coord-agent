<?php

namespace Tests\Feature;

use App\Http\Middleware\AuthenticatePerson;
use App\Models\Credential;
use App\Models\Host;
use App\Models\Lease;
use App\Models\LoginRequest;
use App\Models\Station;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class LoginTest extends TestCase
{
    use RefreshDatabase;

    private function ask(array $over = []): array
    {
        return $this->postJson('/api/v1/login', [
            'machine_id' => 'm-1', 'host_name' => 'PC-1', 'os' => 'Windows', 'tool' => 'claude-code', ...$over,
        ])->assertCreated()->json();
    }

    private function person(): static
    {
        return $this->withSession(AuthenticatePerson::open());
    }

    private function approve(string $code, bool $approve = true): void
    {
        $this->person()->postJson("/api/ui/logins/$code", ['approve' => $approve])->assertOk();
    }

    private function poll(array $login)
    {
        return $this->postJson('/api/v1/login/token', ['device_code' => $login['device_code']]);
    }

    private function connect(array $over = []): string
    {
        $login = $this->ask($over);
        $this->approve($login['user_code']);

        return $this->poll($login)->assertOk()->json('token');
    }

    private function ping(string $token)
    {
        return $this->getJson('/api/v1/status', ['Authorization' => "Bearer $token"]);
    }

    public function test_el_login_aprobado_entrega_el_token_una_sola_vez(): void
    {
        $login = $this->ask();
        $this->assertSame('https://tablero.example/activar?codigo='.$login['user_code'], $login['verify_url']);
        $this->assertSame([3, 600], [$login['interval'], $login['expires_in']]);
        $this->poll($login)->assertStatus(202);

        $this->approve($login['user_code']);
        $token = $this->poll($login)->assertOk()->assertJson(['host' => 'PC-1', 'tool' => 'claude-code'])->json('token');
        $this->poll($login)->assertStatus(410);
        $this->ping($token)->assertOk();
    }

    public function test_la_base_no_guarda_nada_que_sirva_para_conectarse(): void
    {
        $login = $this->ask();
        $this->approve($login['user_code']);
        $token = $this->poll($login)->json('token');

        $dump = json_encode([Credential::all()->makeVisible('token_hash'), LoginRequest::all()->makeVisible('device_code_hash')]);
        $this->assertStringNotContainsString($token, $dump);
        $this->assertStringNotContainsString($login['device_code'], $dump);
    }

    public function test_rechazado_y_vencido(): void
    {
        $rejected = $this->ask();
        $this->approve($rejected['user_code'], false);
        $this->poll($rejected)->assertForbidden();

        $late = $this->ask();
        $this->travel(11)->minutes();
        $this->poll($late)->assertStatus(410);
        $this->person()->postJson("/api/ui/logins/{$late['user_code']}", ['approve' => true])->assertStatus(410);
        $this->assertSame(0, Credential::count());

        // Pedir otro código limpia los vencidos.
        $this->ask();
        $this->assertSame(1, LoginRequest::count());
    }

    public function test_la_pantalla_dice_quien_pide_y_avisa_si_la_pc_es_nueva_o_repite_nombre(): void
    {
        $first = $this->ask(['profile' => 'trabajo']);
        $this->getJson("/api/ui/logins/{$first['user_code']}")->assertUnauthorized()->assertJsonMissingPath('host_name');
        $this->person()->getJson("/api/ui/logins/{$first['user_code']}")->assertOk()
            ->assertJson(['host_name' => 'PC-1', 'os' => 'Windows', 'tool' => 'claude-code', 'profile' => 'trabajo', 'pc' => 'new']);
        $this->approve($first['user_code']);
        $this->poll($first);
        $this->person()->postJson("/api/ui/logins/{$first['user_code']}", ['approve' => false])->assertStatus(409);

        $known = $this->ask(['tool' => 'codex']);
        $this->person()->getJson("/api/ui/logins/{$known['user_code']}")->assertJson(['pc' => 'known']);
        $other = $this->ask(['machine_id' => 'm-2']);
        $this->person()->getJson("/api/ui/logins/{$other['user_code']}")->assertJson(['pc' => 'name_taken']);
        $this->approve($other['user_code']);
        $this->poll($other)->assertOk();
        $this->assertSame(2, Host::count());
    }

    public function test_aprobar_otra_vez_la_misma_pc_y_herramienta_reemplaza_la_credencial(): void
    {
        $old = $this->connect();
        $codex = $this->connect(['tool' => 'codex']);
        $new = $this->connect();

        $this->ping($old)->assertUnauthorized();
        $this->ping($new)->assertOk();
        $this->ping($codex)->assertOk();
        $this->assertSame([1, 2], [Host::count(), Credential::count()]);
    }

    public function test_revocar_una_herramienta_no_afecta_a_las_demas_y_la_pc_sin_nada_se_borra(): void
    {
        $claude = $this->connect();
        $codex = $this->connect(['tool' => 'codex']);
        [$a, $b] = Credential::orderBy('id')->get()->all();

        $this->person()->deleteJson("/api/ui/credentials/{$a->id}")->assertOk();
        $this->ping($claude)->assertUnauthorized();
        $this->ping($codex)->assertOk();
        $this->assertSame(1, Host::count());

        $this->person()->deleteJson("/api/ui/credentials/{$b->id}")->assertOk();
        $this->assertSame(0, Host::count());
        $this->person()->deleteJson("/api/ui/credentials/{$b->id}")->assertNotFound();
    }

    public function test_revocar_libera_las_reservas_y_conserva_los_puestos(): void
    {
        $this->connect();
        $credential = Credential::first();
        $station = Station::create(['host_id' => $credential->host_id, 'root' => '/demo-app', 'section' => 'api',
            'project' => 'demo-app', 'goal' => 'MVP', 'tool' => 'claude-code', 'session' => 's1']);
        $lease = Lease::create(['host_id' => $credential->host_id, 'station_id' => $station->id, 'label' => 'e2e',
            'ram_mb' => 100, 'status' => 'running', 'ttl_seconds' => 90, 'expires_at' => now()->addMinute()]);

        $this->person()->deleteJson("/api/ui/credentials/{$credential->id}")->assertOk();
        $this->assertSame([1, 1], [Host::count(), Station::count()]);
        $this->assertNotContains($lease->fresh()?->status, ['queued', 'running']);
    }

    public function test_quitar_el_ultimo_puesto_de_una_pc_sin_credenciales_la_borra(): void
    {
        $host = Host::create(['machine_id' => 'm-9', 'name' => 'PC-9']);
        [$a, $b] = array_map(fn (string $section) => Station::create(['host_id' => $host->id, 'root' => '/demo-app',
            'section' => $section, 'project' => 'demo-app', 'goal' => 'MVP', 'tool' => 'codex', 'session' => 's']), ['api', 'web']);

        $this->person()->deleteJson("/api/ui/stations/{$a->id}")->assertOk();
        $this->assertSame(1, Host::count());
        $this->person()->deleteJson("/api/ui/stations/{$b->id}")->assertOk();
        $this->assertSame(0, Host::count());
    }

    public function test_limites_de_pedidos(): void
    {
        for ($i = 0; $i < 10; $i++) {
            $login = $this->ask();
        }
        $this->postJson('/api/v1/login', [])->assertStatus(429);

        // Por IP: inventar un código en cada pedido no abre un contador nuevo.
        for ($i = 0; $i < 60; $i++) {
            $this->poll($i % 2 ? $login : ['device_code' => "inventado-$i"])->assertStatus($i % 2 ? 202 : 410);
        }
        $this->poll(['device_code' => 'otro-inventado'])->assertStatus(429);
    }
}
