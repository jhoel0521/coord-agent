<?php

namespace App\Providers;

use Carbon\CarbonImmutable;
use Illuminate\Cache\RateLimiting\Limit;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Date;
use Illuminate\Support\Facades\RateLimiter;
use Illuminate\Support\ServiceProvider;

class AppServiceProvider extends ServiceProvider
{
    public function boot(): void
    {
        Date::use(CarbonImmutable::class);

        RateLimiter::for('agent-login', fn (Request $r) => Limit::perMinute(10)->by($r->ip()));
        // Por IP: cada código inventado abriría su propio contador. coord consulta 20 veces por minuto,
        // así entran dos PCs conectándose a la vez desde la misma casa.
        RateLimiter::for('agent-token', fn (Request $r) => Limit::perMinute(60)->by($r->ip()));
    }
}
