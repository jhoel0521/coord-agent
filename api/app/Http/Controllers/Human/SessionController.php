<?php

namespace App\Http\Controllers\Human;

use App\Http\Controllers\Controller;
use App\Http\Middleware\AuthenticatePerson;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\RateLimiter;

class SessionController extends Controller
{
    public function show(Request $request)
    {
        return response()->json(['logged_in' => AuthenticatePerson::check($request)]);
    }

    public function store(Request $request)
    {
        $data = $request->validate(['user' => 'required|string|max:2000', 'password' => 'required|string|max:2000']);
        $key = 'login-failed:'.$request->ip();

        if (RateLimiter::tooManyAttempts($key, 5)) {
            return response()->json(['message' => 'Demasiados intentos. Espere un minuto y vuelva a probar.'], 429,
                ['Retry-After' => RateLimiter::availableIn($key)]);
        }

        $fingerprint = AuthenticatePerson::fingerprint();
        // Sin cortar en la primera diferencia: el tiempo de respuesta no dice cuál de los dos falló.
        $user = hash_equals(hash('sha256', (string) config('coord.admin_user')), hash('sha256', $data['user']));
        $password = hash_equals(hash('sha256', (string) config('coord.admin_password')), hash('sha256', $data['password']));
        if ($fingerprint === null || ! ($user & $password)) {
            RateLimiter::hit($key, 60);
            abort(401, 'El usuario o la contraseña no son correctos.');
        }

        AuthenticatePerson::close($request);
        $request->session()->regenerate();
        $request->session()->put(AuthenticatePerson::open());

        return response()->json(['logged_in' => true]);
    }

    public function destroy(Request $request)
    {
        AuthenticatePerson::close($request);
        $request->session()->invalidate();
        $request->session()->regenerateToken();

        return response()->json(['logged_in' => false]);
    }
}
