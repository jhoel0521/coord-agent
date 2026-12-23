<?php

namespace App\Coord;

use App\Models\Decision;
use App\Models\Host;
use App\Models\Station;
use Carbon\CarbonImmutable;
use Illuminate\Http\Request;

/** Lo que comparten los controladores de puestos, decisiones y tablero. */
final class Stations
{
    public const WHO = [
        'who.root' => 'required|string|max:2000',
        'who.section' => 'required|string|max:255',
        'who.session' => 'required|string|max:255',
    ];

    public const HOST = [
        'host' => 'required|array',
        'host.os' => 'nullable|string|max:2000',
        'host.ram_total_mb' => 'nullable|integer|min:0',
        'host.ram_free_mb' => 'nullable|integer|min:0',
        'host.cpu_threads' => 'nullable|integer|min:0',
        'host.cpu_pct' => 'nullable|numeric|min:0',
        'host.temp_c' => 'nullable|numeric',
    ];

    /** El puesto de `who` en la PC de la credencial; 404 si no existe y 409 si lo ocupa otra sesión. */
    public static function resolve(Request $request): Station
    {
        $who = $request->validate(self::WHO)['who'];

        $station = Station::where('host_id', $request->attributes->get('credential')->host_id)
            ->where('root', $who['root'])->where('section', $who['section'])->first();
        abort_if($station === null, 404, 'Ese puesto no existe en esta PC. Corra «coord start».');
        abort_if($station->session !== $who['session'], 409, 'Otra sesión ocupa ahora este puesto. Corra «coord start» o elija otra sección.');
        $station->update(['seen_at' => now()]);

        return $station;
    }

    public static function updateHost(Host $host, array $data): void
    {
        $host->update([...$data, 'seen_at' => now()]);
    }

    /** Una PC sin credenciales ni puestos sale del tablero. */
    public static function removeHostIfUnused(Host $host): void
    {
        if (! $host->credentials()->exists() && ! $host->stations()->exists()) {
            $host->delete();
        }
    }

    /** Respuesta común: cuándo toca el próximo reporte y si la persona está disponible. */
    public static function schedule(CarbonImmutable $at): array
    {
        $clock = Clock::current();

        return [
            'next_report_at' => $clock->next($at),
            'human' => ['available' => ! $clock->quiet($at), 'mode' => Settings::all()['mode']],
        ];
    }

    /** Respuestas que el puesto todavía no aplicó. */
    public static function answers(Station $station): array
    {
        return $station->decisions()->whereNotNull('answered_at')->whereNull('applied_at')->orderBy('id')->get()
            ->map->only('id', 'key', 'question', 'answer', 'answered_at')->all();
    }

    public static function decisionRules(string $prefix = ''): array
    {
        return [
            $prefix.'key' => 'required|string|max:2000',
            $prefix.'question' => 'required|string|max:2000',
            $prefix.'context' => 'nullable|string|max:2000',
            $prefix.'example' => 'nullable|string|max:2000',
            $prefix.'options' => 'present|array|max:6',
            $prefix.'options.*.label' => 'required|string|max:120',
            $prefix.'options.*.detail' => 'nullable|string|max:2000',
            $prefix.'options.*.recommended' => 'sometimes|boolean',
            $prefix.'urgent' => 'sometimes|boolean',
        ];
    }

    /**
     * Deja una pregunta. Repetida e igual no cambia nada; si cambia lo que la persona lee, es otra decisión.
     * La recién creada se reconoce por wasRecentlyCreated. Va dentro de una transacción.
     */
    public static function ask(Station $station, array $data): Decision
    {
        $content = [
            'question' => $data['question'],
            'context' => $data['context'] ?? null,
            'example' => $data['example'] ?? null,
            'options' => array_values(array_map(fn (array $o) => [
                'label' => $o['label'],
                'detail' => $o['detail'] ?? null,
                'recommended' => (bool) ($o['recommended'] ?? false),
            ], $data['options'])),
        ];
        $urgent = (bool) ($data['urgent'] ?? false);

        $old = $station->decisions()->where('key', $data['key'])->first();
        if ($old && $content == $old->only(array_keys($content))) {
            if ($old->applied_at === null) {
                $old->update(['urgent' => $urgent]);
            }

            return $old;
        }
        $old?->delete();

        return $station->decisions()->create([...$content, 'key' => $data['key'], 'urgent' => $urgent]);
    }
}
