<?php

namespace App\Http\Controllers\Agent;

use App\Coord\Leases;
use App\Coord\Notifier;
use App\Coord\Stations;
use App\Http\Controllers\Controller;
use App\Models\Card;
use App\Models\Host;
use App\Models\Lease;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;

/** Pedir, latir y terminar van cada uno en una transacción: entre leer el cupo y guardar no entra otro. */
class LeaseController extends Controller
{
    private const HOST_RULES = [
        'host' => 'required|array',
        'host.os' => 'nullable|string|max:120',
        'host.ram_total_mb' => 'required|integer|min:1|max:100000000',
        'host.ram_free_mb' => 'required|integer|min:0|max:100000000',
        'host.cpu_threads' => 'required|integer|min:1|max:100000',
        'host.cpu_pct' => 'nullable|numeric|between:0,100',
        'host.temp_c' => 'nullable|numeric|between:-50,150',
    ];

    /** En marcha y en cola, por PC: el tablero las muestra todas. */
    private const MAX_ACTIVE = 100;

    public function store(Request $request)
    {
        $data = $request->validate([
            'sub' => 'nullable|string|max:120',
            'label' => 'required|string|max:120',
            'ram_mb' => 'required|integer|min:1|max:100000000',
            'cpu' => 'required|integer|min:1|max:100000',
            ...self::HOST_RULES,
        ]);

        $lease = DB::transaction(function () use ($request, $data) {
            $station = Stations::resolve($request);
            $host = $this->updateHost($request, $data['host']);

            $most = max(0, $host->ram_total_mb - $host->margin_mb);
            abort_if($data['ram_mb'] > $most, 422, sprintf(
                'Esta PC nunca podrá dar tanta RAM: pide %s GB y como máximo hay %s GB. Pida menos.',
                Leases::gb($data['ram_mb']), Leases::gb($most),
            ));
            abort_if($data['cpu'] > $host->cpu_threads, 422,
                "Esta PC tiene {$host->cpu_threads} hilos de CPU y pide {$data['cpu']}. Pida menos.");
            abort_if($this->active($host) >= self::MAX_ACTIVE, 422,
                'Esta PC ya tiene '.self::MAX_ACTIVE.' pruebas en marcha o en cola. Espere a que terminen.');

            $ttl = (int) config('coord.queue_seconds');
            $lease = Lease::create([
                'host_id' => $host->id,
                'station_id' => $station->id,
                'sub' => $data['sub'] ?? null,
                'label' => $data['label'],
                'ram_mb' => $data['ram_mb'],
                'cpu' => $data['cpu'],
                'heavy' => $data['ram_mb'] >= 3072 || $host->cpu_threads <= $data['cpu'] * 2,
                'ttl_seconds' => $ttl,
                'expires_at' => now()->addSeconds($ttl),
                'queued_at' => now(),
            ]);
            Leases::advance($host);

            return $lease->refresh();
        });

        return response()->json($lease->only('id', 'status', 'reason', 'position'), 201);
    }

    public function beat(Request $request, int $id)
    {
        $data = $request->validate(['used_mb' => 'nullable|integer|min:0|max:100000000', ...self::HOST_RULES]);

        return DB::transaction(function () use ($request, $data, $id) {
            $host = $this->updateHost($request, $data['host']);
            $lease = Lease::where('host_id', $host->id)->findOrFail($id);
            $kill = false;

            // Un latido tardío la devuelve al estado que tenía, aunque ya corra otra pesada.
            if (in_array($lease->status, ['expired', 'lost'], true) && $this->active($host) < self::MAX_ACTIVE) {
                $running = $lease->status === 'expired';
                $lease->fill([
                    'status' => $running ? 'running' : 'queued',
                    'ttl_seconds' => (int) config($running ? 'coord.lease_seconds' : 'coord.queue_seconds'),
                    'reason' => null, 'ended_at' => null, 'kill_at' => null, 'low_reads' => 0,
                ]);
            }

            if (in_array($lease->status, ['queued', 'running'], true)) {
                if ($lease->status === 'running' && isset($data['used_mb'])) {
                    $lease->used_mb = $data['used_mb'];
                    $lease->peak_mb = max((int) $lease->peak_mb, $data['used_mb']);
                }
                $lease->expires_at = now()->addSeconds($lease->ttl_seconds);
                $lease->save();
                Leases::advance($host);
                $lease->refresh();
                $kill = $lease->status === 'running' && Leases::shouldCut($host, $lease);
            }

            return [...$lease->only('status', 'reason', 'position'), 'kill' => $kill];
        });
    }

    public function end(Request $request, int $id)
    {
        $data = $request->validate([
            'outcome' => 'required|in:finished,killed,cancelled',
            'exit_code' => 'nullable|integer|between:-4294967295,4294967295',
            'peak_mb' => 'nullable|integer|min:0|max:100000000',
        ]);

        DB::transaction(function () use ($request, $data, $id) {
            $host = Host::findOrFail($request->attributes->get('credential')->host_id);
            $lease = Lease::where('host_id', $host->id)->findOrFail($id);
            // Repetirlo, o terminar una ya liberada, no cambia nada. Una vencida sí se cierra.
            if (in_array($lease->status, ['finished', 'killed', 'cancelled'], true)) {
                return;
            }

            $peak = max((int) ($data['peak_mb'] ?? 0), (int) $lease->peak_mb, (int) $lease->used_mb);
            $killed = $data['outcome'] === 'killed';
            $lease->update([
                'status' => $data['outcome'],
                'exit_code' => $data['exit_code'] ?? null,
                'peak_mb' => $peak ?: null,
                'reason' => $killed ? 'Se cortó porque la PC se quedó casi sin RAM' : null,
                'position' => null,
                'kill_at' => null,
                'ended_at' => now(),
            ]);

            if ($killed) {
                Card::updateOrCreate(['station_id' => $lease->station_id, 'key' => "kill-{$lease->id}"], [
                    'col' => 'done',
                    'important' => true,
                    // No viene de un reporte: cuenta en el tope de las que ya no se reportan.
                    'dropped' => true,
                    'title' => 'Se cortó una prueba por falta de RAM',
                    'summary' => sprintf(
                        '«%s» había reservado %s GB y llegó a usar %s GB. La PC se quedó casi sin RAM. Revise cuánta RAM pide esa prueba.',
                        $lease->label, Leases::gb($lease->ram_mb), Leases::gb($peak),
                    ),
                ]);
                Stations::trimDropped($host->id);
                // Las demás vuelven a contar de cero: la RAM de la cortada tarda un momento en liberarse.
                Lease::where('host_id', $host->id)->where('status', 'running')->update(['low_reads' => 0]);
                Notifier::testKilled($lease);
            }

            Leases::advance($host);
        });

        return response()->json(['ok' => true]);
    }

    private function active(Host $host): int
    {
        return Lease::where('host_id', $host->id)->whereIn('status', ['queued', 'running'])->count();
    }

    private function updateHost(Request $request, array $sample): Host
    {
        // Se lee dentro de la transacción: la que trae la credencial es de antes del candado.
        $host = Host::findOrFail($request->attributes->get('credential')->host_id);
        $host->fill([
            'os' => $sample['os'] ?? $host->os,
            'ram_total_mb' => $sample['ram_total_mb'],
            'ram_free_mb' => $sample['ram_free_mb'],
            'cpu_threads' => $sample['cpu_threads'],
            'cpu_pct' => $sample['cpu_pct'] ?? null,
            'temp_c' => $sample['temp_c'] ?? null,
            'seen_at' => now(),
        ])->save();

        return $host;
    }
}
