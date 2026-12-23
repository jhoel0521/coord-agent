<?php

namespace App\Http\Controllers\Agent;

use App\Coord\Notifier;
use App\Coord\Stations;
use App\Http\Controllers\Controller;
use App\Models\Card;
use App\Models\Host;
use App\Models\Lease;
use App\Models\Station;
use Illuminate\Http\Request;
use Illuminate\Support\Collection;
use Illuminate\Support\Facades\DB;

class StationController extends Controller
{
    public function start(Request $request)
    {
        $data = $request->validate([
            ...Stations::WHO,
            ...Stations::HOST,
            'project' => 'required|string|max:120',
            'goal' => 'nullable|string|max:120',
            'provider' => 'nullable|string|max:2000',
            'model' => 'nullable|string|max:2000',
            'profile' => 'nullable|string|max:2000',
            'branch' => 'nullable|string|max:2000',
            'take' => 'required|boolean',
        ]);
        $credential = $request->attributes->get('credential');
        $who = $data['who'];

        return DB::transaction(function () use ($data, $who, $credential) {
            $key = ['host_id' => $credential->host_id, 'root' => $who['root'], 'section' => $who['section']];
            $station = Station::where($key)->first() ?? new Station($key);
            $same = $station->session === $who['session'];

            // El servidor no juzga si la otra sesión sigue viva: eso lo decide coord en la PC.
            if ($station->exists && ! $same && ! $data['take']) {
                return response()->json([
                    'message' => 'Otra sesión ocupa este puesto. Elija otra sección.',
                    'occupant' => $station->only('session', 'tool', 'seen_at'),
                ], 409);
            }

            abort_if(! $station->exists && Station::where('host_id', $credential->host_id)->count() >= Stations::MAX_STATIONS, 422,
                'Esta PC ya tiene '.Stations::MAX_STATIONS.' puestos. Retome una sección que ya exista o pida a la persona que quite en el tablero las que no se usan.');

            $goal = $data['goal'] ?? $station->goal;
            abort_if(! $goal, 422, "Falta el objetivo de este puesto. Agréguelo así: coord start --section {$who['section']} --goal \"…\"");

            // La misma sesión que repite start sin un dato lo conserva.
            $optional = fn (string $field) => $data[$field] ?? ($same ? $station->$field : null);
            $station->fill([
                'project' => $data['project'],
                'goal' => $goal,
                'tool' => $credential->tool,
                'provider' => $optional('provider'),
                'model' => $optional('model'),
                'profile' => $optional('profile') ?? $credential->profile,
                'branch' => $optional('branch'),
                'session' => $who['session'],
                'seen_at' => now(),
            ])->save();
            Stations::updateHost($credential->host, $data['host']);

            return response()->json([
                'station' => $station->fresh()->only('id', 'project', 'root', 'section', 'tool', 'goal', 'status',
                    'note', 'done', 'total', 'reported_at', 'seen_at'),
                ...Stations::schedule(now()),
                'answers' => Stations::answers($station),
            ]);
        });
    }

    public function report(Request $request)
    {
        $data = $request->validate([
            ...Stations::HOST,
            'status' => 'required|in:working,waiting,blocked,idle,done',
            'goal' => 'nullable|string|max:120',
            'note' => 'nullable|string|max:2000',
            'done' => 'required|integer|min:0|max:1000000000',
            'total' => 'required|integer|min:0|max:1000000000',
            'cards' => 'present|array|max:12',
            'cards.*.key' => 'required|string|max:2000|distinct',
            'cards.*.col' => 'required|in:doing,todo,done',
            'cards.*.important' => 'sometimes|boolean',
            'cards.*.title' => 'required|string|max:120',
            'cards.*.summary' => 'nullable|string|max:2000',
            'cards.*.section' => 'nullable|string|max:120',
            'cards.*.eta' => 'nullable|string|max:120',
            'cards.*.ref' => 'nullable|string|max:500',
            'decisions' => 'sometimes|array|max:12',
            ...Stations::decisionRules('decisions.*.'),
        ]);
        $newCards = $newDecisions = [];
        // Un reporte que llega hasta 2 minutos antes cuenta como el de esa hora.
        $at = now()->addMinutes(2);

        [$response, $available] = DB::transaction(function () use ($request, $data, $at, &$newCards, &$newDecisions) {
            $station = Stations::resolve($request);
            Stations::updateHost($request->attributes->get('credential')->host, $data['host']);
            $station->update([
                'status' => $data['status'],
                'goal' => $data['goal'] ?? $station->goal,
                'note' => $data['note'] ?? null,
                'done' => $data['done'],
                'total' => $data['total'],
                'reported_at' => now(),
            ]);
            $newCards = $this->replaceCards($station, $data['cards']);
            foreach ($data['decisions'] ?? [] as $decision) {
                $newDecisions[] = Stations::ask($station, $decision);
            }
            $schedule = Stations::schedule($at);

            return [[
                ...$schedule,
                'answers' => Stations::answers($station),
                'unread_important' => $station->cards()->where('important', true)->whereNull('read_at')->count(),
            ], $schedule['human']['available']];
        });

        if ($available) {
            Notifier::personIsBack();
        }
        foreach ($newCards as $card) {
            Notifier::importantCard($card);
        }
        foreach ($newDecisions as $decision) {
            if ($decision->wasRecentlyCreated) {
                Notifier::decisionCreated($decision);
            }
        }

        return response()->json($response);
    }

    public function status(Request $request)
    {
        $host = $request->attributes->get('credential')->host;

        return response()->json([
            'now' => now(),
            ...Stations::schedule(now()),
            'host' => $host->only('id', 'name', 'os', 'ram_total_mb', 'ram_free_mb', 'cpu_threads', 'cpu_pct',
                'temp_c', 'margin_mb', 'max_temp', 'seen_at'),
            'leases' => Lease::where('host_id', $host->id)->whereIn('status', ['queued', 'running'])->orderBy('id')
                ->get(['id', 'station_id', 'sub', 'label', 'ram_mb', 'cpu', 'heavy', 'status', 'reason', 'position',
                    'used_mb', 'queued_at', 'started_at']),
            'stations' => $this->neighbours($host),
        ]);
    }

    /** Los puestos de la PC y los de sus mismos proyectos en otras, para que nadie tome la tarea de otro. */
    private function neighbours(Host $host): Collection
    {
        return Station::where('host_id', $host->id)
            ->orWhere(fn ($q) => $q->whereIn('project', $host->stations()->select('project'))->where('status', '!=', 'done'))
            ->select('host_id', 'id', 'project', 'root', 'section', 'goal', 'tool', 'seen_at')
            ->with(['host:id,name', 'cards' => fn ($q) => $q->select('station_id', 'title')->where('col', 'doing')->where('dropped', false)->orderBy('position')])
            ->orderBy('project')->orderBy('section')->orderBy('id')->get()
            ->map(fn (Station $s) => [
                'project' => $s->project,
                'host' => $s->host->name,
                'here' => $s->host_id === $host->id,
                ...$s->only('root', 'section', 'goal'),
                'doing' => $s->cards->pluck('title'),
                ...$s->only('tool', 'seen_at'),
            ]);
    }

    /** Las tarjetas del reporte reemplazan a las anteriores. Devuelve las importantes nuevas. */
    private function replaceCards(Station $station, array $cards): array
    {
        $old = $station->cards()->get()->keyBy('key');
        $new = [];

        foreach (array_values($cards) as $position => $data) {
            $card = $old->pull($data['key']) ?? new Card(['station_id' => $station->id, 'key' => $data['key']]);
            $card->fill([
                'col' => $data['col'],
                'important' => (bool) ($data['important'] ?? false),
                'title' => $data['title'],
                'summary' => $data['summary'] ?? null,
                'section' => $data['section'] ?? null,
                'eta' => $data['eta'] ?? null,
                'ref' => $data['ref'] ?? null,
                'position' => $position,
                'dropped' => false,
            ]);
            if ($card->exists) {
                if ($card->isDirty(['title', 'col']) || ($card->isDirty('important') && $card->important)) {
                    $card->read_at = null;
                }
                // Cambiar solo de lugar no es una novedad.
                $card->timestamps = $card->isDirty(['col', 'important', 'title', 'summary', 'section', 'eta', 'ref']);
            }
            $card->save();
            if ($card->wasRecentlyCreated && $card->important) {
                $new[] = $card;
            }
        }

        // Lo que ya no viene se borra, salvo lo importante o la prueba cortada que la persona no leyó.
        foreach ($old as $card) {
            if ($card->read_at === null && ($card->important || str_starts_with($card->key, 'kill-'))) {
                $card->timestamps = false;
                $card->update(['dropped' => true]);
            } else {
                $card->delete();
            }
        }
        Stations::trimDropped($station->host_id);

        return $new;
    }
}
