<?php

namespace App\Coord;

use App\Models\Station;
use Illuminate\Http\Request;

final class Stations
{
    /** El puesto de `who` en la PC de la credencial; 404 si no existe y 409 si lo ocupa otra sesión. */
    public static function resolve(Request $request): Station
    {
        $who = $request->validate([
            'who.root' => 'required|string|max:2000',
            'who.section' => 'required|string|max:255',
            'who.session' => 'required|string|max:255',
        ])['who'];

        $station = Station::where('host_id', $request->attributes->get('credential')->host_id)
            ->where('root', $who['root'])->where('section', $who['section'])->first();
        abort_if($station === null, 404, 'Ese puesto no existe en esta PC. Corra «coord start».');
        abort_if($station->session !== $who['session'], 409, 'Otra sesión ocupa ahora este puesto. Corra «coord start» o elija otra sección.');

        return $station;
    }
}
