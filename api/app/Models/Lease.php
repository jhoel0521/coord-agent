<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

class Lease extends Model
{
    protected $guarded = [];

    protected $attributes = ['status' => 'queued', 'cpu' => 1, 'heavy' => false, 'low_reads' => 0];

    protected function casts(): array
    {
        return [
            'heavy' => 'boolean', 'expires_at' => 'datetime', 'queued_at' => 'datetime',
            'started_at' => 'datetime', 'kill_at' => 'datetime', 'ended_at' => 'datetime',
        ];
    }

    public function host(): BelongsTo
    {
        return $this->belongsTo(Host::class);
    }

    public function station(): BelongsTo
    {
        return $this->belongsTo(Station::class);
    }
}
