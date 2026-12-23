<?php

namespace Tests\Feature;

use App\Http\Middleware\AuthenticatePerson;
use App\Models\Credential;
use App\Models\Decision;
use App\Models\Host;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class DecisionTest extends TestCase
{
    use RefreshDatabase;

    private const HOST = ['os' => 'Linux', 'ram_total_mb' => 16000, 'ram_free_mb' => 8000, 'cpu_threads' => 8, 'cpu_pct' => 5, 'temp_c' => null];

    private const WHO = ['root' => '/demo-app', 'section' => 'api', 'session' => 's1'];

    private const OTHER = ['root' => '/demo-app', 'section' => 'web', 'session' => 's2'];

    protected function setUp(): void
    {
        parent::setUp();
        $host = Host::create(['machine_id' => 'm-1', 'name' => 'PC-1']);
        Credential::create(['host_id' => $host->id, 'tool' => 'claude-code', 'token_hash' => hash('sha256', 'tok')]);
        foreach ([self::WHO, self::OTHER] as $who) {
            $this->agent('start', ['who' => $who, 'project' => 'demo-app', 'goal' => 'MVP', 'take' => false, 'host' => self::HOST])->assertOk();
        }
    }

    private function agent(string $path, array $data)
    {
        return $this->postJson("/api/v1/$path", $data, ['Authorization' => 'Bearer tok']);
    }

    private function person(): static
    {
        return $this->withSession(['person' => AuthenticatePerson::fingerprint()]);
    }

    private function question(array $over = []): array
    {
        return ['who' => self::WHO, 'key' => 'base', 'question' => '¿Qué base usamos?', 'context' => 'Hay dos',
            'example' => 'Como en demo-app', 'options' => [['label' => 'A', 'recommended' => true], ['label' => 'B']],
            'urgent' => false, ...$over];
    }

    private function ask(array $over = []): int
    {
        return $this->agent('decisions', $this->question($over))->assertCreated()->json('id');
    }

    private function answer(int $id, string $text = 'A')
    {
        return $this->person()->postJson("/api/ui/decisions/$id/answer", ['answer' => $text]);
    }

    private function answers(array $who = self::WHO): array
    {
        return $this->agent('answers', ['who' => $who])->assertOk()->json('answers');
    }

    private function applied(int $id, ?string $answeredAt, array $who = self::WHO, string $result = 'Queda así: A')
    {
        return $this->agent("decisions/$id/applied", ['who' => $who, 'result' => $result, 'answered_at' => $answeredAt]);
    }

    public function test_ida_y_vuelta(): void
    {
        $id = $this->ask();
        $this->assertSame([], $this->answers());
        $this->answer($id, 'Con mis palabras')->assertOk();

        $answers = $this->answers();
        $this->assertSame([$id, 'base', 'Con mis palabras'], [$answers[0]['id'], $answers[0]['key'], $answers[0]['answer']]);
        $this->agent('report', ['who' => self::WHO, 'status' => 'working', 'done' => 0, 'total' => 0, 'cards' => [], 'host' => self::HOST])
            ->assertJsonPath('answers.0.answer', 'Con mis palabras');

        $this->applied($id, $answers[0]['answered_at'])->assertOk();
        $this->applied($id, $answers[0]['answered_at'])->assertOk(); // reintento tras perder la respuesta
        $this->assertSame([], $this->answers());
        $this->assertSame('Queda así: A', Decision::find($id)->result);
        $this->answer($id, 'B')->assertStatus(409);
        $this->assertSame('Con mis palabras', Decision::find($id)->answer);
    }

    public function test_un_agente_no_puede_responder(): void
    {
        $id = $this->ask();
        $this->postJson("/api/ui/decisions/$id/answer", ['answer' => 'A'], ['Authorization' => 'Bearer tok'])->assertForbidden();
        $this->assertNull(Decision::find($id)->answer);
    }

    public function test_otro_puesto_no_la_ve_ni_la_aplica(): void
    {
        $id = $this->ask();
        $this->answer($id);
        $at = $this->answers()[0]['answered_at'];

        $this->assertSame([], $this->answers(self::OTHER));
        $this->applied($id, $at, self::OTHER)->assertNotFound();
        $this->assertNull(Decision::find($id)->applied_at);
    }

    public function test_repetir_conserva_la_respuesta_y_cambiar_crea_otra(): void
    {
        $id = $this->ask();
        $this->answer($id);
        $this->assertSame($id, $this->ask(['urgent' => true]));
        $this->assertCount(1, $this->answers());

        // Cada cambio se suma al anterior: basta con uno para que sea otra decisión.
        $last = $id;
        $changes = [];
        foreach ([['question' => '¿Otra?'], ['context' => 'Hay tres'], ['example' => null], ['options' => [['label' => 'C']]]] as $change) {
            $changes = [...$changes, ...$change];
            $new = $this->ask($changes);
            $this->assertNotSame($last, $new);
            $last = $new;
        }
        $this->assertSame(1, Decision::count());
        $this->assertSame([], $this->answers());
        // La persona todavía veía la anterior.
        $this->answer($id)->assertStatus(409);
        $this->assertNull(Decision::find($last)->answer);
    }

    public function test_el_reporte_usa_las_mismas_reglas(): void
    {
        $id = $this->ask();
        $report = fn (array $decisions) => $this->agent('report', ['who' => self::WHO, 'status' => 'working', 'done' => 0,
            'total' => 0, 'cards' => [], 'host' => self::HOST, 'decisions' => $decisions])->assertOk();
        $same = collect($this->question())->except('who')->all();

        $report([$same]);
        $this->assertSame([$id], Decision::pluck('id')->all());
        $report([]); // omitirla no la borra
        $this->assertSame(1, Decision::count());
        $report([[...$same, 'question' => '¿Otra?']]);
        $this->assertNotSame([$id], Decision::pluck('id')->all());
    }

    public function test_una_respuesta_que_cambio_antes_de_aplicarse(): void
    {
        $this->freezeSecond();
        $id = $this->ask();
        $this->answer($id, 'A');
        $old = $this->answers()[0]['answered_at'];
        $this->travel(1000)->microseconds(); // en el mismo segundo
        $this->answer($id, 'B');

        $this->applied($id, $old)->assertStatus(409);
        $this->applied($id, null)->assertStatus(409);
        $this->assertNull(Decision::find($id)->applied_at);
        $this->assertSame('B', $this->answers()[0]['answer']);
        $this->applied($id, $this->answers()[0]['answered_at'])->assertOk();
    }

    public function test_cerrar_una_sin_responder(): void
    {
        $id = $this->ask();
        $this->applied($id, null, result: 'Ya no hace falta')->assertOk();
        $this->assertSame('Ya no hace falta', Decision::find($id)->result);
        $this->assertSame($id, $this->ask());
    }

    public function test_leido_la_saca_del_tablero_y_no_renace(): void
    {
        $id = $this->ask();
        $this->person()->deleteJson("/api/ui/decisions/$id")->assertStatus(409);
        $this->applied($id, null);
        $this->person()->getJson('/api/ui/board')->assertJsonCount(1, 'decisions');

        $this->person()->deleteJson("/api/ui/decisions/$id")->assertOk();
        $this->assertSame($id, $this->ask());
        $this->person()->getJson('/api/ui/board')->assertJsonCount(0, 'decisions');
    }

    public function test_aplicada_hace_24_horas_sale_del_tablero(): void
    {
        $this->applied($this->ask(), null);
        $this->travel(23)->hours();
        $this->person()->getJson('/api/ui/board')->assertJsonCount(1, 'decisions');
        $this->travel(2)->hours();
        $this->person()->getJson('/api/ui/board')->assertJsonCount(0, 'decisions');
    }
}
