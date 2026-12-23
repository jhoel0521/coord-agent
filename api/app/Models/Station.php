<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;

class Station extends Model
{
    protected $guarded = [];

    protected $attributes = ['status' => 'working', 'done' => 0, 'total' => 0];

    protected function casts(): array
    {
        return ['reported_at' => 'datetime', 'seen_at' => 'datetime'];
    }

    public function host(): BelongsTo
    {
        return $this->belongsTo(Host::class);
    }

    public function cards(): HasMany
    {
        return $this->hasMany(Card::class);
    }

    public function decisions(): HasMany
    {
        return $this->hasMany(Decision::class);
    }

    public function leases(): HasMany
    {
        return $this->hasMany(Lease::class);
    }
}
