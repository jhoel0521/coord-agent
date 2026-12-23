<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

class Decision extends Model
{
    protected $guarded = [];

    protected $attributes = ['urgent' => false];

    // Con microsegundos: dos respuestas seguidas deben tener un answered_at distinto.
    protected $dateFormat = 'Y-m-d H:i:s.u';

    protected function casts(): array
    {
        return ['options' => 'array', 'urgent' => 'boolean', 'answered_at' => 'datetime', 'applied_at' => 'datetime'];
    }

    public function station(): BelongsTo
    {
        return $this->belongsTo(Station::class);
    }
}
