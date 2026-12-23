<?php

namespace App\Http\Controllers\Agent;

use App\Coord\Notifier;
use App\Coord\Stations;
use App\Http\Controllers\Controller;
use Carbon\CarbonImmutable;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;

class DecisionController extends Controller
{
    public function store(Request $request)
    {
        $data = $request->validate(Stations::decisionRules());
        $decision = DB::transaction(fn () => Stations::ask(Stations::resolve($request), $data));
        if ($decision->wasRecentlyCreated) {
            Notifier::decisionCreated($decision);
        }

        return response()->json([
            'id' => $decision->id,
            'status' => $decision->applied_at ? 'applied' : ($decision->answered_at ? 'answered' : 'pending'),
        ], 201);
    }

    public function answers(Request $request)
    {
        return response()->json(['answers' => Stations::answers(Stations::resolve($request))]);
    }

    public function applied(Request $request, int $id)
    {
        $data = $request->validate(['result' => 'required|string|max:2000', 'answered_at' => 'present|nullable|date']);

        return DB::transaction(function () use ($request, $data, $id) {
            $decision = Stations::resolve($request)->decisions()->find($id);
            abort_if($decision === null, 404, 'Esa pregunta ya no existe en este puesto.');

            // Con null solo se cierra una pregunta que sigue sin responder.
            $seen = $data['answered_at'] === null ? null : CarbonImmutable::parse($data['answered_at']);
            $same = $seen === null ? $decision->answered_at === null : (bool) $decision->answered_at?->equalTo($seen);
            abort_unless($same, 409, 'La respuesta cambió. Léala otra vez con «coord answers».');

            if ($decision->applied_at === null) {
                $decision->update(['result' => $data['result'], 'applied_at' => now()]);
            }

            return response()->json(['id' => $decision->id, 'status' => 'applied']);
        });
    }
}
