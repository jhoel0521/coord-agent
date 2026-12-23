<?php

namespace App\Coord;

use App\Models\Host;
use App\Models\Lease;
use App\Models\Station;
use Illuminate\Support\Collection;

/** Reparte la RAM y la CPU de cada PC. Se llama siempre dentro de una transacción IMMEDIATE. */
final class Leases
{
    /** Libera las reservas de un puesto que se va a quitar. Todavía no hace nada. */
    public static function releaseStation(Station $station): void {}

    /** Vence lo que dejó de dar señales: así un proceso o una PC que se cuelga no bloquea a nadie. */
    public static function sweep(): void
    {
        $now = now();
        Lease::where('status', 'queued')->where('expires_at', '<', $now)
            ->update(['status' => 'lost', 'reason' => 'Dejó de esperar', 'ended_at' => $now]);
        Lease::where('status', 'running')->where('expires_at', '<', $now)
            ->update(['status' => 'expired', 'reason' => 'Dejó de dar señales', 'ended_at' => $now]);
        Lease::whereNotNull('ended_at')->where('ended_at', '<', $now->copy()->subDay())->delete();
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
                $r->update(['status' => 'running', 'started_at' => now(), 'reason' => null, 'position' => null,
                    'expires_at' => now()->addSeconds($r->ttl_seconds)]);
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
        $heavy = $running->where('heavy', true);
        if ($r->heavy && $heavy->isNotEmpty()) {
            return 'Hay otra prueba pesada en marcha: '.$heavy->first()->label;
        }
        if ($host->temp_c !== null && $host->temp_c >= $host->max_temp) {
            return sprintf('La PC está caliente: %d °C (límite %d °C)', $host->temp_c, $host->max_temp);
        }
        if ($r->heavy && $host->cpu_pct !== null && $host->cpu_pct >= 90) {
            return sprintf('CPU al %d %%', $host->cpu_pct);
        }
        if ($host->cpu_threads && $running->sum('cpu') + $heldCpu + $r->cpu > $host->cpu_threads) {
            return 'No quedan hilos de CPU sin reservar';
        }
        // Lo que las pruebas en marcha reservaron y todavía no usan ya tiene dueño, aunque figure libre.
        $promised = $running->sum(fn (Lease $x) => max(0, $x->ram_mb - ($x->used_mb ?? 0)));
        $byFree = $host->ram_free_mb - $promised - $host->margin_mb - $heldMb;
        $byBudget = $host->ram_total_mb - $running->sum('ram_mb') - $host->margin_mb - $heldMb;
        $room = min($byFree, $byBudget);

        return $room < $r->ram_mb
            ? sprintf('Falta RAM: pide %s GB y hay %s GB para reservar', self::gb($r->ram_mb), self::gb(max(0, $room)))
            : null;
    }

    /** Con la PC casi sin RAM, elige una sola prueba para cortar: la que más se pasó de su reserva. */
    public static function mustDie(Host $host, Lease $asking): bool
    {
        if ($host->ram_free_mb === null || $host->ram_free_mb >= config('coord.critical_free_mb')) {
            return false;
        }
        $running = Lease::where('host_id', $host->id)->where('status', 'running')->get();
        $chosen = $running->first(fn (Lease $r) => $r->kill_at?->gt(now()->subSeconds(10)));
        if (! $chosen) {
            $chosen = $running->sortByDesc(fn (Lease $r) => ($r->used_mb ?? 0) - $r->ram_mb)->first();
            $chosen?->update(['kill_at' => now()]);
        }

        return $chosen?->id === $asking->id;
    }

    public static function gb(int $mb): string
    {
        return number_format($mb / 1024, 1, ',', '');
    }
}
