<?php

namespace App\Coord;

use Illuminate\Support\Facades\DB;

final class Settings
{
    private const DEFAULTS = ['mode' => 'auto', 'quiet_from' => '22:00', 'quiet_to' => '08:00', 'digest_due' => false];

    public static function all(): array
    {
        $saved = DB::table('settings')->pluck('value', 'key')->map(fn (string $v) => json_decode($v, true));

        return [...self::DEFAULTS, ...$saved->all()];
    }

    public static function get(string $key): mixed
    {
        return self::all()[$key] ?? null;
    }

    public static function put(array $values): void
    {
        foreach ($values as $key => $value) {
            DB::table('settings')->upsert(['key' => $key, 'value' => json_encode($value)], 'key');
        }
    }
}
