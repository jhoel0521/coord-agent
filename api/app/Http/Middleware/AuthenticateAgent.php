<?php

namespace App\Http\Middleware;

use App\Models\Credential;
use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/** Agentes: la credencial Bearer queda en $request->attributes->get('credential'). */
class AuthenticateAgent
{
    public function handle(Request $request, Closure $next): Response
    {
        $token = $request->bearerToken();
        $credential = $token ? Credential::with('host')->where('token_hash', hash('sha256', $token))->first() : null;
        abort_if($credential === null, 401, 'La credencial no sirve o fue revocada. Vuelva a conectar esta PC con «coord login».');

        if ($credential->last_used_at === null || $credential->last_used_at->lt(now()->subMinute())) {
            $credential->update(['last_used_at' => now()]);
        }
        $request->attributes->set('credential', $credential);

        return $next($request);
    }
}
