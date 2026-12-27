<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

class NotificationChannel extends Model
{
    protected $fillable = [
        'name',
        'type',
        'url',
        'is_enabled',
        'events',
        'last_triggered_at',
    ];

    protected function casts(): array
    {
        return [
            'is_enabled' => 'boolean',
            'events' => 'array',
            'last_triggered_at' => 'datetime',
        ];
    }
}
