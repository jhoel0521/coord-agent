<?php

namespace App\Http\Controllers\Human;

use App\Coord\Clock;
use App\Coord\Notifier;
use App\Coord\Settings;
use App\Http\Controllers\Controller;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;

class SettingsController extends Controller
{
    public function update(Request $request)
    {
        $data = $request->validate([
            'mode' => 'required|in:auto,away,available',
            'quiet_from' => 'required|date_format:H:i',
            'quiet_to' => 'required|date_format:H:i',
        ]);
        DB::transaction(fn () => Settings::put($data));

        if (! Clock::current()->quiet(now())) {
            Notifier::personIsBack();
        }

        return response()->json($data);
    }
}
