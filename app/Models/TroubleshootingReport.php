<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

class TroubleshootingReport extends Model
{
    protected $fillable = [
        'server_id',
        'triggered_by',
        'overall_status',
        'summary',
        'checks',
    ];

    protected function casts(): array
    {
        return [
            'checks' => 'array',
        ];
    }

    public function server(): BelongsTo
    {
        return $this->belongsTo(Server::class);
    }

    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class, 'triggered_by');
    }
}
