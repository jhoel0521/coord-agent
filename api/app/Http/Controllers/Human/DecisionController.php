<?php

namespace App\Http\Controllers\Human;

use App\Http\Controllers\Controller;
use App\Models\Decision;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;

class DecisionController extends Controller
{
    public function answer(Request $request, int $id)
    {
        $answer = $request->validate(['answer' => 'required|string|max:2000'])['answer'];

        return DB::transaction(function () use ($id, $answer) {
            $decision = Decision::find($id);
            abort_if($decision === null, 409, 'La pregunta cambió. Léala otra vez antes de responder.');
            abort_if($decision->applied_at !== null, 409, 'El agente ya aplicó esta respuesta y no se puede cambiar.');

            // La misma respuesta repetida conserva su hora, así el agente no la ve como un cambio.
            if ($decision->answer !== $answer) {
                $decision->update(['answer' => $answer, 'answered_at' => now()]);
            }

            return response()->json($decision->only('id', 'answer', 'answered_at'));
        });
    }

    public function destroy(Request $request, int $id)
    {
        $decision = Decision::findOrFail($id);
        abort_if($decision->applied_at === null, 409, 'El agente todavía no aplicó esta respuesta.');

        // No se borra la fila: si el agente repite la pregunta, no debe volver. Con una fecha vieja sale del tablero.
        $decision->update(['applied_at' => now()->subYear()]);

        return response()->json(['ok' => true]);
    }
}
