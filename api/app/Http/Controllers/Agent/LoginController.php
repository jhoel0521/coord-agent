<?php

namespace App\Http\Controllers\Agent;

use App\Http\Controllers\Controller;
use App\Models\Host;
use App\Models\LoginRequest;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;

class LoginController extends Controller
{
    private const MINUTES = 10;

    // Sin vocales ni signos que se confundan al compararlos a ojo.
    private const LETTERS = 'BCDFGHJKLMNPQRSTVWXZ23456789';

    public function store(Request $request)
    {
        $data = $request->validate([
            'machine_id' => 'required|string|max:255',
            'host_name' => 'required|string|max:120',
            'os' => 'required|string|max:120',
            'tool' => 'required|string|max:120',
            'profile' => 'nullable|string|max:2000',
        ]);
        $deviceCode = bin2hex(random_bytes(32));

        $userCode = DB::transaction(function () use ($data, $deviceCode) {
            LoginRequest::where('expires_at', '<', now())->delete();
            do {
                $code = $this->letters().'-'.$this->letters();
            } while (LoginRequest::where('user_code', $code)->exists());
            LoginRequest::create([...$data, 'user_code' => $code,
                'device_code_hash' => hash('sha256', $deviceCode), 'expires_at' => now()->addMinutes(self::MINUTES)]);

            return $code;
        });

        return response()->json([
            'device_code' => $deviceCode,
            'user_code' => $userCode,
            // Sale de APP_URL, no del pedido.
            'verify_url' => rtrim((string) config('app.url'), '/').'/activar?codigo='.$userCode,
            'interval' => 3,
            'expires_in' => self::MINUTES * 60,
        ], 201);
    }

    public function token(Request $request)
    {
        $code = $request->validate(['device_code' => 'required|string|max:255'])['device_code'];

        // La transacción toma el candado al empezar: de dos pedidos a la vez, solo uno ve «approved».
        return DB::transaction(function () use ($code) {
            $login = LoginRequest::where('device_code_hash', hash('sha256', $code))->first();
            abort_if($login === null || $login->expires_at->isPast() || $login->status === 'delivered', 410,
                'El código venció o ya se usó. Corra «coord login» otra vez.');
            abort_if($login->status === 'rejected', 403, 'La persona rechazó la conexión.');
            if ($login->status === 'pending') {
                return response()->json(['message' => 'Falta que la persona apruebe el código.'], 202);
            }

            $host = Host::updateOrCreate(['machine_id' => $login->machine_id], ['name' => $login->host_name, 'os' => $login->os]);
            $token = bin2hex(random_bytes(32));
            $host->credentials()->updateOrCreate(['tool' => $login->tool], [
                'profile' => $login->profile, 'token_hash' => hash('sha256', $token), 'last_used_at' => null,
            ]);
            $login->update(['status' => 'delivered']);

            return response()->json(['token' => $token, 'host' => $host->name, 'tool' => $login->tool]);
        });
    }

    private function letters(): string
    {
        return implode('', array_map(fn () => self::LETTERS[random_int(0, strlen(self::LETTERS) - 1)], range(1, 4)));
    }
}
