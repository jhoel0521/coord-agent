<?php

namespace App\Http\Controllers\Human;

use App\Coord\Clock;
use App\Coord\Settings;
use App\Coord\Stations;
use App\Http\Controllers\Controller;
use App\Models\Card;
use App\Models\Host;
use App\Models\Lease;
use App\Models\Station;
use Illuminate\Http\Request;

class BoardController extends Controller
{
    private const JSON = JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE | JSON_THROW_ON_ERROR;

    /**
     * El JSON se arma fila por fila: con una PC en todos sus topes, cargar las listas enteras y codificarlas
     * de una vez pasa de 128 MB.
     */
    public function show(Request $request)
    {
        $now = now();
        $clock = Clock::current();
        $settings = Settings::all();
        $vapid = config('coord.vapid_path');

        $body = substr(json_encode([
            'now' => $now,
            'tz' => config('coord.timezone'),
            'updated_at' => Station::orderByDesc('reported_at')->value('reported_at'),
            'push_key' => is_file($vapid) ? (json_decode(file_get_contents($vapid), true)['publicKey'] ?? null) : null,
            'clock' => [
                'quiet' => $clock->quiet($now),
                'mode' => $settings['mode'],
                'quiet_from' => $settings['quiet_from'],
                'quiet_to' => $settings['quiet_to'],
                'next' => $clock->next($now),
            ],
        ], self::JSON), 0, -1);

        $this->append($body, 'stations', Station::orderBy('project')->orderBy('section')->orderBy('id')->cursor()
            ->map(fn (Station $s) => [
                ...$s->only('id', 'host_id', 'project', 'root', 'section', 'tool', 'provider', 'model', 'profile',
                    'branch', 'goal', 'status', 'note', 'done', 'total', 'reported_at'),
                'late' => $clock->late($s->reported_at, $s->status, $now),
            ]));
        // Lo leído que terminó o que ya no se reporta no se manda.
        $this->append($body, 'cards', Card::where(fn ($q) => $q->whereNull('read_at')
            ->orWhere(fn ($q) => $q->where('col', '!=', 'done')->where('dropped', false)))
            ->orderBy('station_id')->orderBy('position')->orderBy('id')
            ->select('id', 'station_id', 'col', 'important', 'title', 'summary', 'section', 'eta', 'ref', 'read_at', 'updated_at')
            ->cursor());
        $this->append($body, 'decisions', Stations::visibleDecisions()->orderBy('id')
            ->select('id', 'station_id', 'question', 'context', 'example', 'options', 'urgent', 'answer',
                'answered_at', 'result', 'applied_at', 'created_at')
            ->cursor());
        $this->append($body, 'hosts', Host::with('credentials')->orderBy('name')->orderBy('id')->get()->map(fn (Host $h) => [
            ...$h->only('id', 'name', 'os', 'ram_total_mb', 'ram_free_mb', 'cpu_threads', 'cpu_pct', 'temp_c',
                'margin_mb', 'max_temp', 'seen_at'),
            'credentials' => $h->credentials->map->only('id', 'tool', 'last_used_at'),
        ]));
        // Las en marcha y en cola nunca pasan de 100 por PC; de las terminadas, las 100 más nuevas.
        $this->append($body, 'leases', Lease::query()->fromSub(Lease::selectRaw(
            "*, row_number() over (partition by host_id, status in ('queued', 'running') order by id desc) as n"
        ), 'leases')->where('n', '<=', 100)->orderBy('id')
            ->select('id', 'host_id', 'station_id', 'sub', 'label', 'ram_mb', 'cpu', 'heavy', 'status', 'reason',
                'position', 'used_mb', 'peak_mb', 'exit_code', 'queued_at', 'started_at', 'ended_at')
            ->cursor());
        $body .= '}';

        return response($body, 200, ['Content-Type' => 'application/json']);
    }

    private function append(string &$body, string $name, iterable $rows): void
    {
        $body .= ",\"{$name}\":[";
        $separator = '';
        foreach ($rows as $row) {
            $body .= $separator.json_encode($row, self::JSON);
            $separator = ',';
        }
        $body .= ']';
    }
}
