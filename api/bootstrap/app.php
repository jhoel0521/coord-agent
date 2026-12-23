<?php

use App\Http\Middleware\AuthenticateAgent;
use App\Http\Middleware\AuthenticatePerson;
use App\Http\Middleware\CleanAgentText;
use App\Http\Middleware\SweepLeases;
use Illuminate\Foundation\Application;
use Illuminate\Foundation\Configuration\Exceptions;
use Illuminate\Foundation\Configuration\Middleware;
use Illuminate\Http\Exceptions\HttpResponseException;
use Illuminate\Http\Exceptions\ThrottleRequestsException;
use Illuminate\Http\Middleware\HandleCors;
use Illuminate\Validation\ValidationException;
use Symfony\Component\HttpKernel\Exception\HttpExceptionInterface;

return Application::configure(basePath: dirname(__DIR__))
    ->withRouting(
        web: __DIR__.'/../routes/web.php',
        api: __DIR__.'/../routes/api.php',
        health: '/up',
    )
    ->withMiddleware(function (Middleware $middleware): void {
        // Nunca '*': un X-Forwarded-For inventado evitaría el límite de intentos.
        $middleware->trustProxies(at: ['PRIVATE_SUBNETS']);
        // El navegador ve un solo origen: ninguna otra página debe poder leer la API.
        $middleware->remove(HandleCors::class);
        $middleware->alias(['agent' => AuthenticateAgent::class, 'person' => AuthenticatePerson::class]);
        $middleware->api(prepend: CleanAgentText::class, append: SweepLeases::class);
        $middleware->web(append: SweepLeases::class);
    })
    ->withExceptions(function (Exceptions $exceptions): void {
        // Todo error sale como { "message": "…" } en español.
        $exceptions->render(function (Throwable $e) {
            if ($e instanceof HttpResponseException) {
                return null;
            }
            if ($e instanceof ValidationException) {
                $fields = implode(', ', array_keys($e->errors()));

                return response()->json(['message' => "Revise estos datos y vuelva a intentar: {$fields}."], 422);
            }

            $status = $e instanceof HttpExceptionInterface ? $e->getStatusCode() : 500;
            $message = $e instanceof HttpExceptionInterface ? $e->getMessage() : '';

            // Solo se conserva el texto puesto con abort(); los del framework vienen en inglés.
            if ($message === '' || $e->getPrevious() || $e instanceof ThrottleRequestsException || str_starts_with($message, 'The ')) {
                $message = match ($status) {
                    401 => 'Inicie sesión para continuar.',
                    403 => 'No tiene permiso para hacer esto.',
                    404 => 'No se encontró lo que pidió. Actualice e intente de nuevo.',
                    405 => 'Esta dirección no admite ese tipo de pedido.',
                    409 => 'Los datos cambiaron mientras tanto. Léalos otra vez e intente de nuevo.',
                    410 => 'Esto ya venció. Empiece de nuevo.',
                    419 => 'La página caducó. Recárguela e intente de nuevo.',
                    422 => 'Revise los datos que envió.',
                    429 => 'Demasiados intentos. Espere un minuto y vuelva a probar.',
                    default => 'Algo falló en el servidor. Intente de nuevo en un momento.',
                };
            }

            $headers = $e instanceof HttpExceptionInterface ? $e->getHeaders() : [];

            return response()->json(['message' => $message], $status, $headers);
        });
    })->create();
