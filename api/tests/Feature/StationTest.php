<?php

namespace Tests\Feature;

use App\Models\Credential;
use App\Models\Host;
use App\Models\Station;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\DB;
use Tests\TestCase;

class StationTest extends TestCase
{
    use RefreshDatabase;

    private const HOST = ['os' => 'Windows', 'ram_total_mb' => 32000, 'ram_free_mb' => 16000, 'cpu_threads' => 16, 'cpu_pct' => 12.5, 'temp_c' => null];

    private function token(string $machine = 'm-1', string $tool = 'claude-code'): string
    {
        $host = Host::firstOrCreate(['machine_id' => $machine], ['name' => $machine]);
        $token = "tok-$machine-$tool";
        Credential::create(['host_id' => $host->id, 'tool' => $tool, 'token_hash' => hash('sha256', $token)]);

        return $token;
    }

    private function start(string $token, array $over = [], array $who = [])
    {
        return $this->postJson('/api/v1/start', [
            'who' => ['root' => '/demo-app', 'section' => 'api', 'session' => 's1', ...$who],
            'project' => 'demo-app', 'goal' => 'Llegar al MVP', 'take' => false, 'host' => self::HOST, ...$over,
        ], ['Authorization' => "Bearer $token"]);
    }

    public function test_un_puesto_nuevo_sin_objetivo_se_rechaza_y_dice_como_agregarlo(): void
    {
        $response = $this->start($this->token(), ['goal' => null])->assertStatus(422);
        $this->assertStringContainsString('coord start --section api --goal', $response->json('message'));
        $this->assertSame(0, Station::count());
    }

    public function test_el_objetivo_se_conserva_y_se_reemplaza(): void
    {
        $token = $this->token();
        $this->start($token, ['model' => 'modelo-1', 'branch' => 'release'])->assertOk()
            ->assertJsonPath('station.goal', 'Llegar al MVP')->assertJsonStructure(['next_report_at', 'human' => ['available', 'mode'], 'answers']);
        // La misma sesión repite sin datos opcionales: no los borra.
        $this->start($token, ['goal' => null])->assertOk()->assertJsonPath('station.goal', 'Llegar al MVP');
        $this->assertSame(['modelo-1', 'release'], [Station::first()->model, Station::first()->branch]);
        $this->start($token, ['goal' => null, 'take' => true], ['session' => 's2'])->assertOk()->assertJsonPath('station.goal', 'Llegar al MVP');
        $this->assertNull(Station::first()->model);
        $this->start($token, ['goal' => 'Resolver todas las issues'], ['session' => 's2'])->assertOk();
        $this->assertSame(['Resolver todas las issues', 1], [Station::first()->goal, Station::count()]);
        $this->start($token, ['goal' => str_repeat('a', 121)], ['session' => 's2'])->assertStatus(422);
    }

    public function test_un_puesto_ocupado_responde_409_sin_take_aunque_la_otra_sesion_sea_vieja(): void
    {
        $token = $this->token();
        $this->start($token)->assertOk();
        $this->travel(3)->days();

        $this->start($token, [], ['session' => 's2'])->assertStatus(409)
            ->assertJson(['occupant' => ['session' => 's1', 'tool' => 'claude-code']])
            ->assertJsonStructure(['message', 'occupant' => ['seen_at']]);
        $this->assertSame('s1', Station::first()->session);

        $this->start($token, ['take' => true], ['session' => 's2'])->assertOk();
        $this->assertSame('s2', Station::first()->session);
    }

    public function test_la_sesion_desplazada_no_cambia_nada(): void
    {
        $token = $this->token();
        $this->start($token);
        $this->start($token, ['take' => true], ['session' => 's2']);

        $who = ['root' => '/demo-app', 'section' => 'api', 'session' => 's1'];
        $auth = ['Authorization' => "Bearer $token"];
        $this->postJson('/api/v1/report', ['who' => $who, 'status' => 'done', 'done' => 1, 'total' => 1,
            'cards' => [['key' => 'a', 'col' => 'done', 'title' => 'A']], 'host' => self::HOST], $auth)->assertStatus(409);
        $this->postJson('/api/v1/answers', ['who' => $who], $auth)->assertStatus(409);
        $this->assertSame(['working', 0], [Station::first()->status, Station::first()->cards()->count()]);
        $this->postJson('/api/v1/answers', ['who' => [...$who, 'section' => 'web']], $auth)->assertNotFound();
    }

    public function test_dos_copias_del_proyecto_y_dos_pcs_son_puestos_distintos(): void
    {
        $token = $this->token();
        $this->start($token)->assertOk();
        $this->start($token, [], ['root' => '/copia/demo-app', 'session' => 's2'])->assertOk();
        $other = $this->token('m-2');
        $this->start($other, [], ['session' => 's3'])->assertOk();
        $this->assertSame(3, Station::count());

        // La otra PC no llega a los puestos de la primera.
        $this->postJson('/api/v1/answers', ['who' => ['root' => '/copia/demo-app', 'section' => 'api', 'session' => 's2']],
            ['Authorization' => "Bearer $other"])->assertNotFound();
    }

    public function test_otra_herramienta_continua_el_puesto(): void
    {
        $this->start($this->token())->assertOk();
        $this->start($this->token('m-1', 'codex'), ['take' => true, 'goal' => null], ['session' => 's2'])->assertOk();
        $this->assertSame(['codex', 1], [Station::first()->tool, Station::count()]);
    }

    public function test_status_muestra_los_puestos_de_la_pc_sin_una_consulta_por_cada_uno(): void
    {
        $token = $this->token();
        $this->start($token);
        $this->start($this->token('m-2'), [], ['session' => 'x']);

        $count = function () use ($token) {
            DB::flushQueryLog();
            DB::enableQueryLog();
            $response = $this->getJson('/api/v1/status', ['Authorization' => "Bearer $token"])->assertOk();

            return [count(DB::getQueryLog()), $response];
        };
        $count(); // la primera actualiza last_used_at
        [$one, $response] = $count();
        $response->assertJsonCount(1, 'stations')->assertJsonPath('stations.0.goal', 'Llegar al MVP')
            ->assertJsonPath('host.ram_free_mb', 16000)->assertJsonStructure(['now', 'next_report_at', 'human', 'leases']);

        foreach (['web', 'cli', 'docs'] as $section) {
            $this->start($token, [], ['section' => $section]);
        }
        [$many] = $count();
        $this->assertSame($one, $many);
    }
}
