<?php

namespace App\Http\Controllers\Human;

use App\Coord\Leases;
use App\Coord\Stations;
use App\Http\Controllers\Controller;
use App\Models\Credential;
use App\Models\Host;
use App\Models\Station;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;

class HostController extends Controller
{
    public function update(Request $request, int $id)
    {
        $data = $request->validate([
            'margin_mb' => 'sometimes|required|integer|min:0|max:1048576',
            'max_temp' => 'sometimes|required|integer|min:25|max:115',
        ]);
        Host::findOrFail($id)->update($data);

        return response()->json(['ok' => true]);
    }

    public function destroyCredential(Request $request, int $id)
    {
        DB::transaction(function () use ($id) {
            $credential = Credential::findOrFail($id);
            $host = $credential->host;
            // Los puestos quedan para que otra herramienta los retome; sus reservas, no.
            foreach ($host->stations()->where('tool', $credential->tool)->get() as $station) {
                Leases::releaseStation($station);
            }
            $credential->delete();
            Stations::removeHostIfUnused($host);
        });

        return response()->json(['ok' => true]);
    }

    public function destroyStation(Request $request, int $id)
    {
        DB::transaction(function () use ($id) {
            $station = Station::findOrFail($id);
            $host = $station->host;
            Leases::releaseStation($station);
            $station->delete();
            Stations::removeHostIfUnused($host);
        });

        return response()->json(['ok' => true]);
    }
}
