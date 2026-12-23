<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\HasMany;

class Host extends Model
{
    protected $guarded = [];

    protected $attributes = ['margin_mb' => 3072, 'max_temp' => 85];

    protected function casts(): array
    {
        return ['seen_at' => 'datetime', 'cpu_pct' => 'float', 'temp_c' => 'float'];
    }

    public function credentials(): HasMany
    {
        return $this->hasMany(Credential::class);
    }

    public function stations(): HasMany
    {
        return $this->hasMany(Station::class);
    }

    public function leases(): HasMany
    {
        return $this->hasMany(Lease::class);
    }
}
