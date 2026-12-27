<?php

namespace App\Services;

use App\Models\Alert;
use App\Models\MetricSnapshot;
use App\Models\Server;
use Carbon\CarbonImmutable;
use Illuminate\Support\Facades\DB;

class MetricIngestionService
{
    /**
     * Persist an agent telemetry payload, update server state, and evaluate threshold alerts.
     *
     * @param  array<string, mixed>  $payload
     */
    public function ingest(Server $server, array $payload, ?string $sourceIp = null): MetricSnapshot
    {
        $recordedAt = isset($payload['collected_at'])
            ? CarbonImmutable::parse((string) $payload['collected_at'])
            : CarbonImmutable::now();

        $cpuPercent = round((float) ($payload['cpu']['usage_percent'] ?? 0), 2);
        $memoryUsed = (int) ($payload['memory']['used_bytes'] ?? 0);
        $memoryTotal = max(1, (int) ($payload['memory']['total_bytes'] ?? 1));
        $memoryPercent = round((float) ($payload['memory']['usage_percent'] ?? (($memoryUsed / $memoryTotal) * 100)), 2);

        $disks = is_array($payload['disks'] ?? null) ? $payload['disks'] : [];
        $diskPercent = $this->computeMaxDiskPercent($disks);

        $netRxBps = (int) ($payload['network']['rx_bytes_per_sec'] ?? 0);
        $netTxBps = (int) ($payload['network']['tx_bytes_per_sec'] ?? 0);
        $uptimeSeconds = (int) ($payload['uptime_seconds'] ?? 0);
        $loadOne = isset($payload['cpu']['load_avg']['one']) ? (float) $payload['cpu']['load_avg']['one'] : null;

        return DB::transaction(function () use (
            $server,
            $payload,
            $sourceIp,
            $recordedAt,
            $cpuPercent,
            $memoryUsed,
            $memoryTotal,
            $memoryPercent,
            $disks,
            $diskPercent,
            $netRxBps,
            $netTxBps,
            $uptimeSeconds,
            $loadOne
        ): MetricSnapshot {
            $snapshot = $server->snapshots()->create([
                'cpu_percent' => $cpuPercent,
                'memory_percent' => $memoryPercent,
                'memory_used_bytes' => $memoryUsed,
                'memory_total_bytes' => $memoryTotal,
                'disk_percent' => $diskPercent,
                'net_rx_bps' => $netRxBps,
                'net_tx_bps' => $netTxBps,
                'load_one' => $loadOne,
                'uptime_seconds' => $uptimeSeconds,
                'disks' => $disks,
                'top_processes' => is_array($payload['top_processes'] ?? null) ? $payload['top_processes'] : [],
                'recorded_at' => $recordedAt,
            ]);

            $hasAlerts = $this->evaluateThresholds($server, [
                'cpu' => [
                    'label' => 'CPU usage',
                    'value' => $cpuPercent,
                    'threshold' => $server->cpu_warning_threshold,
                ],
                'memory' => [
                    'label' => 'Memory usage',
                    'value' => $memoryPercent,
                    'threshold' => $server->memory_warning_threshold,
                ],
                'disk' => [
                    'label' => 'Disk usage',
                    'value' => $diskPercent,
                    'threshold' => $server->disk_warning_threshold,
                ],
            ]);

            $server->update([
                'hostname' => $payload['hostname'] ?? $server->hostname,
                'ip_address' => $sourceIp ?? $server->ip_address,
                'os_name' => $payload['os_name'] ?? $server->os_name,
                'os_version' => $payload['os_version'] ?? $server->os_version,
                'kernel_version' => $payload['kernel_version'] ?? $server->kernel_version,
                'arch' => $payload['arch'] ?? $server->arch,
                'cpu_cores' => $payload['cpu']['cores_count'] ?? $server->cpu_cores,
                'total_memory_bytes' => (int) ($payload['memory']['total_bytes'] ?? $server->total_memory_bytes ?? 0) ?: null,
                'uptime_seconds' => $uptimeSeconds,
                'last_seen_at' => now(),
                'status' => $hasAlerts ? 'warning' : 'online',
                'latest_metrics' => [
                    'cpu_percent' => $cpuPercent,
                    'memory_percent' => $memoryPercent,
                    'memory_used_bytes' => $memoryUsed,
                    'memory_total_bytes' => $memoryTotal,
                    'swap_used_bytes' => (int) ($payload['memory']['swap_used_bytes'] ?? 0),
                    'swap_total_bytes' => (int) ($payload['memory']['swap_total_bytes'] ?? 0),
                    'disk_percent' => $diskPercent,
                    'net_rx_bps' => $netRxBps,
                    'net_tx_bps' => $netTxBps,
                    'load_avg' => $payload['cpu']['load_avg'] ?? null,
                    'per_core' => $payload['cpu']['per_core'] ?? [],
                    'disks' => $disks,
                    'top_processes' => $payload['top_processes'] ?? [],
                    'services' => $payload['services'] ?? [],
                    'containers' => $payload['containers'] ?? [],
                    'recorded_at' => $recordedAt->toIso8601String(),
                ],
            ]);

            return $snapshot;
        });
    }

    /**
     * @param  array<int, array<string, mixed>>  $disks
     */
    private function computeMaxDiskPercent(array $disks): float
    {
        if ($disks === []) {
            return 0.0;
        }

        $max = 0.0;
        foreach ($disks as $disk) {
            $usage = (float) ($disk['usage_percent'] ?? 0);
            if ($usage > $max) {
                $max = $usage;
            }
        }

        return round($max, 2);
    }

    /**
     * @param  array<string, array{label: string, value: float, threshold: float}>  $checks
     */
    private function evaluateThresholds(Server $server, array $checks): bool
    {
        $anyActive = false;

        foreach ($checks as $type => $check) {
            $value = $check['value'];
            $threshold = $check['threshold'];
            $existing = Alert::query()
                ->where('server_id', $server->id)
                ->where('metric_type', $type)
                ->whereNull('resolved_at')
                ->first();

            if ($value >= $threshold) {
                $criticalAt = min(98.0, $threshold + 10.0);
                $severity = $value >= $criticalAt ? 'critical' : 'warning';
                $message = sprintf('%s reached %.1f%% (threshold %.1f%%)', $check['label'], $value, $threshold);

                if ($existing !== null) {
                    $existing->update([
                        'severity' => $severity,
                        'value' => $value,
                        'threshold' => $threshold,
                        'message' => $message,
                    ]);
                } else {
                    Alert::create([
                        'server_id' => $server->id,
                        'metric_type' => $type,
                        'severity' => $severity,
                        'message' => $message,
                        'value' => $value,
                        'threshold' => $threshold,
                    ]);
                }

                $anyActive = true;
            } elseif ($existing !== null) {
                $existing->update(['resolved_at' => now()]);
            }
        }

        return $anyActive;
    }
}
