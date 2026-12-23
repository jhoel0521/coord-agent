<?php

namespace App\Http\Middleware;

use Closure;
use Illuminate\Foundation\Http\Middleware\TransformsRequest;

/** El texto de un agente es un dato: se limpia una sola vez, al entrar a /api/v1. */
class CleanAgentText extends TransformsRequest
{
    private const MAX_BYTES = 256 * 1024;

    private const MULTILINE = ['note', 'summary', 'question', 'context', 'example', 'detail', 'result'];

    // Controles, separadores de línea y los que cambian la dirección del texto. El que une emojis queda.
    private const HIDDEN = '\p{Cc}\x{2028}\x{2029}\x{202A}-\x{202E}\x{2066}-\x{2069}';

    private const NOT_UTF8 = 'El texto tiene que estar en UTF-8. Guárdelo así y vuelva a enviarlo.';

    public function handle($request, Closure $next)
    {
        abort_if((int) $request->header('Content-Length') > self::MAX_BYTES || strlen($request->getContent()) > self::MAX_BYTES,
            413, 'El pedido es demasiado grande (más de 256 KB). Mande textos más cortos.');
        abort_if(! $request->isMethodSafe() && ! ($request->isJson() && is_array(json_decode($request->getContent(), true))),
            422, 'Envíe el pedido como JSON en UTF-8.');

        return parent::handle($request, $next);
    }

    protected function transform($key, $value)
    {
        if (! is_string($value)) {
            return $value;
        }
        abort_unless(mb_check_encoding($value, 'UTF-8'), 422, self::NOT_UTF8);

        $segments = explode('.', $key);
        if (in_array(end($segments), self::MULTILINE, true)) {
            $value = preg_replace('/\r\n?/', "\n", $value);
            $value = preg_replace('/(?![\n\t])['.self::HIDDEN.']/u', '', $value);
        } else {
            $value = preg_replace('/[\t\n\x0B\f\r\x{85}\x{2028}\x{2029}]+/u', ' ', $value);
            $value = preg_replace('/['.self::HIDDEN.']/u', '', $value);
        }

        // Como en el resto de Laravel: un texto vacío es un dato que no vino.
        return trim($value) === '' ? null : trim($value);
    }
}
