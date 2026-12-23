<?php

namespace App\Coord;

use App\Models\Host;
use App\Models\Lease;
use App\Models\Station;
use Illuminate\Database\Eloquent\Builder;
use Illuminate\Support\Collection;
use Illuminate\Support\Facades\DB;

/** Reparte la RAM y la CPU de cada PC. advance() y shouldCut() van dentro de una transacción IMMEDIATE. */
final class Leases
{
    /** Las que todavía se pueden liberar: las vencidas cuentan porque un latido tardío las revive. */
    private const RELEASABLE = ['queued', 'running', 'expired', 'lost'];

    public static function cancel(Builder $leases, string $reason): void
    {
        $leases->whereIn('status', self::RELEASABLE)->update([
            'status' => 'cancelled', 'reason' => $reason, 'position' => null, 'kill_at' => null, 'ended_at' => now(),
        ]);
    }

    /** Se llama antes de quitar el puesto. */
    public static function releaseStation(Station $station): void
    {
        DB::transaction(function () use ($station) {
            self::cancel(Lease::where('station_id', $station->id), 'La persona quitó el puesto');
            self::advance(Host::findOrFail($station->host_id));
        });
    }

    /** Vence lo que dejó de dar señales: así un proceso o una PC que se cuelga no bloquea a nadie. */
    public static function sweep(): void
    {
        $due = fn () => Lease::whereIn('status', ['queued', 'running'])->where('expires_at', '<', now());
        $old = fn () => Lease::whereNotNull('ended_at')->where('ended_at', '<', now()->subDay());

        // Se consulta antes: el tablero pasa por aquí cada 5 s y no debe tomar el candado de escritura.
        if (! $due()->exists() && ! $old()->exists()) {
            return;
        }

        DB::transaction(function () use ($due, $old) {
            $hosts = $due()->pluck('host_id')->unique();
            $due()->where('status', 'queued')
                ->update(['status' => 'lost', 'reason' => 'Dejó de esperar', 'position' => null, 'ended_at' => now()]);
            $due()->where('status', 'running')
                ->update(['status' => 'expired', 'reason' => 'Dejó de dar señales', 'ended_at' => now()]);
            $old()->delete();
            foreach (Host::findMany($hosts) as $host) {
                self::advance($host);
            }
        });
    }

    /**
     * Da paso a la cola en orden de llegada. Quien no cabe conserva su lugar: lo que pidió queda apartado,
     * así una prueba chica puede adelantarse solo si no le quita nada a la que espera.
     */
    public static function advance(Host $host): void
    {
        $running = Lease::where('host_id', $host->id)->where('status', 'running')->get();
        $heldMb = $heldCpu = $ahead = 0;

        foreach (Lease::where('host_id', $host->id)->where('status', 'queued')->orderBy('id')->get() as $r) {
            $why = self::blocker($host, $running, $r, $heldMb, $heldCpu);
            if ($why === null) {
                $ttl = (int) config('coord.lease_seconds');
                $r->update(['status' => 'running', 'started_at' => now(), 'reason' => null, 'position' => null,
                    'ttl_seconds' => $ttl, 'expires_at' => now()->addSeconds($ttl)]);
                $running->push($r);

                continue;
            }
            $r->update(['reason' => $why, 'position' => ++$ahead]);
            $heldMb += $r->ram_mb;
            $heldCpu += $r->cpu;
        }
    }

    /** Por qué no puede empezar todavía, o null si puede. */
    private static function blocker(Host $host, Collection $running, Lease $r, int $heldMb, int $heldCpu): ?string
    {
        $heavy = $running->firstWhere('heavy', true);
        if ($r->heavy && $heavy) {
            return 'Hay otra prueba pesada en marcha: '.$heavy->label;
        }
        if ($host->temp_c !== null && $host->temp_c >= $host->max_temp) {
            return sprintf('La PC está caliente: %d °C (límite %d °C)', (int) round($host->temp_c), $host->max_temp);
        }
        if ($r->heavy && $host->cpu_pct !== null && $host->cpu_pct >= 90) {
            return sprintf('La CPU está al %d %%', (int) round($host->cpu_pct));
        }
        if ($running->sum('cpu') + $heldCpu + $r->cpu > $host->cpu_threads) {
            return 'No quedan hilos de CPU sin reservar';
        }
        // Lo que las pruebas en marcha reservaron y todavía no usan ya tiene dueño, aunque figure libre.
        $promised = $running->sum(fn (Lease $x) => max(0, $x->ram_mb - ($x->used_mb ?? 0)));
        $room = min(
            $host->ram_free_mb - $promised,
            $host->ram_total_mb - $running->sum('ram_mb'),
        ) - $host->margin_mb - $heldMb;

        return $room < $r->ram_mb
            ? sprintf('Falta RAM: pide %s GB y hay %s GB para reservar', self::gb($r->ram_mb), self::gb(max(0, $room)))
            : null;
    }

    /**
     * Se llama en cada latido de una prueba en marcha. Con la PC casi sin RAM en dos latidos seguidos,
     * elige una sola para cortar; devuelve true si la elegida es la que está latiendo.
     */
    public static function shouldCut(Host $host, Lease $lease): bool
    {
        $low = $host->ram_free_mb < config('coord.critical_free_mb');
        $lease->update(['low_reads' => $low ? $lease->low_reads + 1 : 0]);

        $running = Lease::where('host_id', $host->id)->where('status', 'running')->orderBy('id')->get();
        $chosen = $running->first(fn (Lease $r) => $r->kill_at?->gt(now()->subSeconds(15)));

        if (! $chosen && $lease->low_reads >= 2) {
            $excess = fn (Lease $r) => ($r->used_mb ?? 0) - $r->ram_mb;
            $over = $running->filter(fn (Lease $r) => $excess($r) > 0);
            $chosen = $over->isNotEmpty()
                ? $over->sortByDesc($excess)->first()
                : $running->sortByDesc(fn (Lease $r) => $r->used_mb ?? 0)->first();
            $chosen->update(['kill_at' => now()]);
        }

        // Si para cuando late la RAM ya volvió, no se corta.
        return $low && $chosen?->id === $lease->id;
    }

    public static function gb(int $mb): string
    {
        return number_format($mb / 1024, 1, ',', '');
    }
}
