<?php

namespace App\Http\Middleware;

use Closure;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;
use Symfony\Component\HttpFoundation\Response;

/**
 * La persona: la sesión guarda en 'person' la huella del usuario y la contraseña vigentes, y en 'person_id'
 * un identificador que tiene que seguir en la base. La cookie sola no alcanza: salir lo borra.
 */
class AuthenticatePerson
{
    /** Null si no hay contraseña configurada: entonces nadie entra. */
    public static function fingerprint(): ?string
    {
        $password = (string) config('coord.admin_password');

        return $password === '' ? null
            : hash_hmac('sha256', config('coord.admin_user')."\n".$password, (string) config('app.key'));
    }

    private const UNUSED_DAYS = 31;

    /** Anota una entrada nueva y devuelve lo que va en la sesión. */
    public static function open(): array
    {
        $id = bin2hex(random_bytes(32));
        DB::table('person_sessions')->where('last_used_at', '<', now()->subDays(self::UNUSED_DAYS))->delete();
        DB::table('person_sessions')->insert(['id_hash' => hash('sha256', $id), 'last_used_at' => now()]);

        return ['person' => self::fingerprint(), 'person_id' => $id];
    }

    public static function close(Request $request): void
    {
        $id = $request->session()->get('person_id');
        if (is_string($id)) {
            DB::table('person_sessions')->where('id_hash', hash('sha256', $id))->delete();
        }
    }

    public static function check(Request $request): bool
    {
        $expected = self::fingerprint();
        $saved = $request->session()->get('person');
        $id = $request->session()->get('person_id');
        if ($expected === null || ! is_string($saved) || ! is_string($id) || ! hash_equals($expected, $saved)) {
            return false;
        }

        $row = DB::table('person_sessions')->where('id_hash', hash('sha256', $id))
            ->where('last_used_at', '>=', now()->subDays(self::UNUSED_DAYS));
        $used = $row->value('last_used_at');
        // El tablero consulta cada 5 s: se anota como mucho una vez al día.
        if ($used !== null && $used < now()->subDay()->toDateTimeString()) {
            $row->update(['last_used_at' => now()]);
        }

        return $used !== null;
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
