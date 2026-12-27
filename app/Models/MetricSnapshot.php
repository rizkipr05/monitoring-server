<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

class MetricSnapshot extends Model
{
    use HasFactory;

    protected $fillable = [
        'server_id',
        'cpu_percent',
        'memory_percent',
        'memory_used_bytes',
        'memory_total_bytes',
        'disk_percent',
        'net_rx_bps',
        'net_tx_bps',
        'load_one',
        'uptime_seconds',
        'disks',
        'top_processes',
        'recorded_at',
    ];

    protected function casts(): array
    {
        return [
            'cpu_percent' => 'float',
            'memory_percent' => 'float',
            'memory_used_bytes' => 'integer',
            'memory_total_bytes' => 'integer',
            'disk_percent' => 'float',
            'net_rx_bps' => 'integer',
            'net_tx_bps' => 'integer',
            'load_one' => 'float',
            'uptime_seconds' => 'integer',
            'disks' => 'array',
            'top_processes' => 'array',
            'recorded_at' => 'datetime',
        ];
    }

    public function server(): BelongsTo
    {
        return $this->belongsTo(Server::class);
    }
}
