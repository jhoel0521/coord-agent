<?php

namespace App\Http\Controllers\Human;

use App\Http\Controllers\Controller;
use App\Models\Host;
use App\Models\LoginRequest;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;

class LoginController extends Controller
{
    public function show(Request $request, string $user_code)
    {
        $login = $this->pending($user_code);
        // Primero el nombre repetido: es la señal de que puede no ser la PC que parece.
        $pc = match (true) {
            Host::where('name', $login->host_name)->where('machine_id', '!=', $login->machine_id)->exists() => 'name_taken',
            Host::where('machine_id', $login->machine_id)->exists() => 'known',
            default => 'new',
        };

        return response()->json([...$login->only('host_name', 'os', 'tool', 'profile', 'created_at'), 'pc' => $pc]);
    }

    public function update(Request $request, string $user_code)
    {
        $approve = $request->validate(['approve' => 'required|boolean'])['approve'];

        DB::transaction(fn () => $this->pending($user_code)->update(['status' => $approve ? 'approved' : 'rejected']));

        return response()->json(['ok' => true]);
    }

    private function pending(string $userCode): LoginRequest
    {
        $login = LoginRequest::where('user_code', strtoupper($userCode))->first();
        abort_if($login === null, 404, 'Ese código no existe. Compárelo con el que muestra la terminal.');
        abort_if($login->expires_at->isPast(), 410, 'El código venció. Pida al agente que empiece de nuevo.');
        abort_if($login->status !== 'pending', 409, 'Este código ya fue respondido.');

        return $login;
    }
}
