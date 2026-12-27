<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\HasMany;
use Illuminate\Support\Str;

class Server extends Model
{
    use HasFactory;

    protected $fillable = [
        'name',
        'hostname',
        'ip_address',
        'os_name',
        'os_version',
        'kernel_version',
        'arch',
        'cpu_cores',
        'total_memory_bytes',
        'api_token_hash',
        'token_prefix',
        'status',
        'cpu_warning_threshold',
        'memory_warning_threshold',
        'disk_warning_threshold',
        'uptime_seconds',
        'last_seen_at',
        'latest_metrics',
    ];

    protected $hidden = [
        'api_token_hash',
    ];

    protected function casts(): array
    {
        return [
            'cpu_cores' => 'integer',
            'total_memory_bytes' => 'integer',
            'cpu_warning_threshold' => 'float',
            'memory_warning_threshold' => 'float',
            'disk_warning_threshold' => 'float',
            'uptime_seconds' => 'integer',
            'last_seen_at' => 'datetime',
            'latest_metrics' => 'array',
        ];
    }

    public function snapshots(): HasMany
    {
        return $this->hasMany(MetricSnapshot::class);
    }

    public function alerts(): HasMany
    {
        return $this->hasMany(Alert::class);
    }

    public function activeAlerts(): HasMany
    {
        return $this->hasMany(Alert::class)->whereNull('resolved_at');
    }

    /**
     * Generate a new agent bearer token and its SHA-256 storage hash.
     *
     * @return array{plain: string, hash: string, prefix: string}
     */
    public static function generateToken(?string $fixedPlainToken = null): array
    {
        $plain = $fixedPlainToken ?? ('ms_' . Str::random(40));

        return [
            'plain' => $plain,
            'hash' => hash('sha256', $plain),
            'prefix' => substr($plain, 0, 11),
        ];
    }

    public static function findByPlainToken(string $plainToken): ?self
    {
        return self::query()
            ->where('api_token_hash', hash('sha256', $plainToken))
            ->first();
    }

    public function isOnline(int $staleAfterSeconds = 30): bool
    {
        return $this->last_seen_at !== null
            && $this->last_seen_at->greaterThanOrEqualTo(now()->subSeconds($staleAfterSeconds));
    }

    /**
     * Compute real-time status considering heartbeat freshness and active alerts.
     */
    public function effectiveStatus(int $staleAfterSeconds = 30): string
    {
        if (! $this->isOnline($staleAfterSeconds)) {
            return 'offline';
        }

        $hasActiveAlerts = $this->relationLoaded('activeAlerts')
            ? $this->activeAlerts->isNotEmpty()
            : $this->activeAlerts()->exists();

        return $hasActiveAlerts ? 'warning' : 'online';
    }
}
