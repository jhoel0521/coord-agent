<?php

namespace Tests\Feature;

use App\Models\Card;
use App\Models\Credential;
use App\Models\Decision;
use App\Models\Host;
use App\Models\Station;
use Carbon\CarbonImmutable;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class ReportTest extends TestCase
{
    use RefreshDatabase;

    private const HOST = ['os' => 'Linux', 'ram_total_mb' => 16000, 'ram_free_mb' => 8000, 'cpu_threads' => 8, 'cpu_pct' => 5, 'temp_c' => 50];

    private const WHO = ['root' => '/demo-app', 'section' => 'api', 'session' => 's1'];

    protected function setUp(): void
    {
        parent::setUp();
        $this->at('10:05');
        $host = Host::create(['machine_id' => 'm-1', 'name' => 'PC-1']);
        Credential::create(['host_id' => $host->id, 'tool' => 'claude-code', 'token_hash' => hash('sha256', 'tok')]);
        $this->withToken('tok')->postJson('/api/v1/start', ['who' => self::WHO, 'project' => 'demo-app', 'goal' => 'MVP',
            'take' => false, 'host' => self::HOST])->assertOk();
    }

    private function at(string $time): void
    {
        $this->travelTo(CarbonImmutable::parse("2026-12-23 $time", 'America/Lima'));
    }

    private function card(string $key, array $over = []): array
    {
        return ['key' => $key, 'col' => 'doing', 'important' => false, 'title' => "Tarea $key", ...$over];
    }

    private function report(array $cards = [], array $over = [])
    {
        return $this->withToken('tok')->postJson('/api/v1/report', ['who' => self::WHO, 'status' => 'working',
            'done' => 12, 'total' => 30, 'cards' => $cards, 'host' => self::HOST, ...$over]);
    }

    private function keys(): array
    {
        return Card::orderBy('key')->pluck('key')->all();
    }

    private function read(string $key): void
    {
        Card::where('key', $key)->update(['read_at' => now()]);
    }

    public function test_el_reporte_reemplaza_las_tarjetas(): void
    {
        $this->report([$this->card('a'), $this->card('b')])->assertOk()->assertJson(['unread_important' => 0, 'answers' => []]);
        $this->report([$this->card('b'), $this->card('c')])->assertOk();
        $this->assertSame(['b', 'c'], $this->keys());
        $station = Station::first();
        $this->assertSame([12, 30, 'working'], [$station->done, $station->total, $station->status]);
        $this->assertSame(8000, Host::first()->ram_free_mb);
    }

    public function test_repetir_un_reporte_no_cambia_nada(): void
    {
        $cards = [$this->card('a', ['important' => true, 'summary' => 'algo']), $this->card('b')];
        $decisions = [['key' => 'd', 'question' => '¿Cuál?', 'options' => [['label' => 'A']]]];
        $this->report($cards, ['decisions' => $decisions])->assertOk();
        $this->read('b');
        $before = [Card::orderBy('id')->get()->toArray(), Decision::get()->toArray()];

        $this->at('10:30');
        $this->report($cards, ['decisions' => $decisions])->assertOk();
        $this->assertSame($before, [Card::orderBy('id')->get()->toArray(), Decision::get()->toArray()]);
    }

    public function test_el_objetivo_es_opcional_y_reemplaza_si_viene(): void
    {
        $this->report();
        $this->assertSame('MVP', Station::first()->goal);
        $this->report([], ['goal' => 'Resolver todas las issues']);
        $this->assertSame('Resolver todas las issues', Station::first()->goal);
    }

    public function test_una_importante_sin_leer_se_queda_aunque_ya_no_venga(): void
    {
        $this->report([$this->card('a', ['important' => true]), $this->card('kill-7', ['col' => 'done'])])->assertJson(['unread_important' => 1]);
        $this->report()->assertJson(['unread_important' => 1]);
        $this->report();
        $this->assertSame(['a', 'kill-7'], $this->keys());
        $this->assertTrue(Card::where('key', 'a')->first()->dropped);

        $this->read('a');
        $this->read('kill-7');
        $this->report()->assertJson(['unread_important' => 0]);
        $this->assertSame([], $this->keys());
    }

    public function test_una_leida_vuelve_a_no_leida_si_cambia_titulo_columna_o_pasa_a_importante(): void
    {
        $this->report([$this->card('a'), $this->card('b'), $this->card('c'), $this->card('d', ['important' => true])]);
        foreach (['a', 'b', 'c', 'd'] as $key) {
            $this->read($key);
        }
        $this->report([$this->card('a', ['title' => 'Otro']), $this->card('b', ['col' => 'done']),
            $this->card('c', ['important' => true]), $this->card('d', ['summary' => 'más', 'important' => false])]);

        $this->assertSame(['a', 'b', 'c'], Card::whereNull('read_at')->orderBy('key')->pluck('key')->all());
    }

    public function test_todo_o_nada(): void
    {
        $this->report([$this->card('a')]);
        Card::creating(fn (Card $card) => $card->key === 'falla' ? throw new \RuntimeException : null);

        $this->report([$this->card('b'), $this->card('falla')], ['status' => 'done'])->assertStatus(500);
        $this->assertSame(['a'], $this->keys());
        $this->assertSame('working', Station::first()->status);
    }

    public function test_datos_que_no_se_admiten(): void
    {
        $this->report(array_map(fn (int $i) => $this->card("k$i"), range(1, 13)))->assertStatus(422);
        $this->report([$this->card('a'), $this->card('a')])->assertStatus(422);
        $this->report([$this->card('a', ['title' => str_repeat('x', 121)])])->assertStatus(422);
        $this->report([], ['status' => 'otro'])->assertStatus(422);
        $this->assertSame([], $this->keys());
    }

    public function test_el_reporte_de_las_14_29_cuenta_como_el_de_las_14_30(): void
    {
        $this->at('14:29');
        $next = $this->report()->assertOk()->json('next_report_at');
        $this->assertTrue(CarbonImmutable::parse($next)->equalTo(CarbonImmutable::parse('2026-12-23 15:00', 'America/Lima')));
        // start y status usan la hora actual.
        $next = $this->withToken('tok')->getJson('/api/v1/status')->json('next_report_at');
        $this->assertTrue(CarbonImmutable::parse($next)->equalTo(CarbonImmutable::parse('2026-12-23 14:30', 'America/Lima')));
    }

    public function test_de_noche_dice_que_la_persona_no_esta(): void
    {
        $this->at('23:00');
        $response = $this->report()->assertOk()->assertJsonPath('human.available', false);
        $this->assertTrue(CarbonImmutable::parse($response->json('next_report_at'))->equalTo(CarbonImmutable::parse('2026-12-24 00:00', 'America/Lima')));
        $this->at('07:59');
        $this->report()->assertJsonPath('human.available', true);
    }
}
