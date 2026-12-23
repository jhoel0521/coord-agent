<?php

namespace App\Http\Middleware;

use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/** La persona: la sesión guarda en 'person' la huella del usuario y la contraseña vigentes. */
class AuthenticatePerson
{
    /** Null si no hay contraseña configurada: entonces nadie entra. */
    public static function fingerprint(): ?string
    {
        $password = (string) config('coord.admin_password');

        return $password === '' ? null
            : hash_hmac('sha256', config('coord.admin_user')."\n".$password, (string) config('app.key'));
    }

    public static function check(Request $request): bool
    {
        $expected = self::fingerprint();
        $saved = $request->session()->get('person');

        return $expected !== null && is_string($saved) && hash_equals($expected, $saved);
    }

    public function handle(Request $request, Closure $next): Response
    {
        if (! self::check($request)) {
            // Una credencial de agente nunca sirve aquí.
            abort_if($request->bearerToken() !== null, 403, 'Solo la persona puede hacer esto.');
            abort(401, 'Inicie sesión para continuar.');
        }

        return $next($request);
    }
}
