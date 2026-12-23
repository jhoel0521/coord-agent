<?php

namespace App\Http\Controllers\Human;

use App\Coord\Clock;
use App\Coord\Settings;
use App\Http\Controllers\Controller;
use App\Models\Card;
use App\Models\Decision;
use App\Models\Host;
use App\Models\Lease;
use App\Models\Station;
use Illuminate\Http\Request;

class BoardController extends Controller
{
    public function show(Request $request)
    {
        $now = now();
        $clock = Clock::current();
        $settings = Settings::all();
        $stations = Station::orderBy('project')->orderBy('section')->orderBy('id')->get();
        $vapid = config('coord.vapid_path');

        return response()->json([
            'now' => $now,
            'tz' => config('coord.timezone'),
            'updated_at' => $stations->max('reported_at'),
            'push_key' => is_file($vapid) ? (json_decode(file_get_contents($vapid), true)['publicKey'] ?? null) : null,
            'clock' => [
                'quiet' => $clock->quiet($now),
                'mode' => $settings['mode'],
                'quiet_from' => $settings['quiet_from'],
                'quiet_to' => $settings['quiet_to'],
                'next' => $clock->next($now),
            ],
            'stations' => $stations->map(fn (Station $s) => [
                ...$s->only('id', 'host_id', 'project', 'root', 'section', 'tool', 'provider', 'model', 'profile',
                    'branch', 'goal', 'status', 'note', 'done', 'total', 'reported_at'),
                'late' => $clock->late($s->reported_at, $s->status, $now),
            ]),
            // Lo leído que terminó o que ya no se reporta no se manda.
            'cards' => Card::where(fn ($q) => $q->whereNull('read_at')
                ->orWhere(fn ($q) => $q->where('col', '!=', 'done')->where('dropped', false)))
                ->orderBy('station_id')->orderBy('position')->orderBy('id')
                ->get(['id', 'station_id', 'col', 'important', 'title', 'summary', 'section', 'eta', 'ref', 'read_at', 'updated_at']),
            // Una aplicada se ve 24 horas, o hasta que la persona toca «Leído».
            'decisions' => Decision::where(fn ($q) => $q->whereNull('applied_at')->orWhere('applied_at', '>', $now->subDay()))
                ->orderBy('id')
                ->get(['id', 'station_id', 'question', 'context', 'example', 'options', 'urgent', 'answer',
                    'answered_at', 'result', 'applied_at', 'created_at']),
            'hosts' => Host::with('credentials')->orderBy('name')->orderBy('id')->get()->map(fn (Host $h) => [
                ...$h->only('id', 'name', 'os', 'ram_total_mb', 'ram_free_mb', 'cpu_threads', 'cpu_pct', 'temp_c',
                    'margin_mb', 'max_temp', 'seen_at'),
                'credentials' => $h->credentials->map->only('id', 'tool', 'last_used_at'),
            ]),
            'leases' => Lease::orderBy('id')->get(['id', 'host_id', 'station_id', 'sub', 'label', 'ram_mb', 'cpu',
                'heavy', 'status', 'reason', 'position', 'used_mb', 'peak_mb', 'exit_code', 'queued_at',
                'started_at', 'ended_at']),
        ]);
    }
}
