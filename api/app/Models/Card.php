<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

class Card extends Model
{
    protected $guarded = [];

    protected $attributes = ['important' => false, 'dropped' => false];

    protected function casts(): array
    {
        return ['important' => 'boolean', 'dropped' => 'boolean', 'read_at' => 'datetime'];
    }

    public function station(): BelongsTo
    {
        return $this->belongsTo(Station::class);
    }
}
