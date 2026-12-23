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
        RateLimiter::for('agent-token', fn (Request $r) => Limit::perMinute(30)
            ->by(is_string($code = $r->input('device_code')) ? hash('sha256', $code) : $r->ip()));
    }
}
