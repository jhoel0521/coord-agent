<?php

namespace App\Http\Controllers\Human;

use App\Coord\Leases;
use App\Http\Controllers\Controller;
use App\Models\Host;
use App\Models\Lease;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;

class LeaseController extends Controller
{
    public function destroy(Request $request, int $id)
    {
        DB::transaction(function () use ($id) {
            $lease = Lease::findOrFail($id);
            Leases::cancel(Lease::whereKey($id), 'La persona la liberó desde el tablero');
            Leases::advance(Host::findOrFail($lease->host_id));
        });

        return response()->json(['ok' => true]);
    }
}
