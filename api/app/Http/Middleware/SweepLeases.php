<?php

namespace App\Http\Middleware;

use App\Coord\Leases;
use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/** No hay procesos de fondo: lo vencido se limpia al atender cualquier pedido. */
class SweepLeases
{
    public function handle(Request $request, Closure $next): Response
    {
        Leases::sweep();

        return $next($request);
    }
}
