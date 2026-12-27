<?php

namespace App\Http\Controllers;

use App\Models\Alert;
use App\Models\Server;
use App\Services\AxumTokenService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\View\View;

class DashboardController extends Controller
{
    public function index(AxumTokenService $tokens): View
    {
        $payload = $this->buildOverviewPayload();

        return view('dashboard.index', [
            'initialOverview' => $payload,
            'axumUrl' => config('services.axum.url'),
            'axumWsUrl' => config('services.axum.ws_url'),
            'axumToken' => $tokens->issueForUser(request()->user()),
        ]);
    }

    public function overview(): JsonResponse
    {
        return response()->json($this->buildOverviewPayload());
    }

    public function show(Server $server, AxumTokenService $tokens): View
    {
        return view('servers.show', [
            'server' => $server,
            'initialDetail' => $this->buildServerDetailPayload($server),
            'axumUrl' => config('services.axum.url'),
            'axumWsUrl' => config('services.axum.ws_url'),
            'axumToken' => $tokens->issueForUser(request()->user()),
        ]);
    }

    public function serverMetrics(Server $server): JsonResponse
    {
        return response()->json($this->buildServerDetailPayload($server));
    }

    public function storeServer(Request $request): RedirectResponse
    {
        $validated = $request->validate([
            'name' => ['required', 'string', 'max:120'],
            'cpu_warning_threshold' => ['nullable', 'numeric', 'min:10', 'max:100'],
            'memory_warning_threshold' => ['nullable', 'numeric', 'min:10', 'max:100'],
            'disk_warning_threshold' => ['nullable', 'numeric', 'min:10', 'max:100'],
        ]);

        $token = Server::generateToken();

        $server = Server::create([
            'name' => $validated['name'],
            'api_token_hash' => $token['hash'],
            'token_prefix' => $token['prefix'],
            'status' => 'offline',
            'cpu_warning_threshold' => (float) ($validated['cpu_warning_threshold'] ?? 80),
            'memory_warning_threshold' => (float) ($validated['memory_warning_threshold'] ?? 85),
            'disk_warning_threshold' => (float) ($validated['disk_warning_threshold'] ?? 90),
        ]);

        return redirect()
            ->route('servers.show', $server)
            ->with('new_agent_token', $token['plain']);
    }

    public function destroyServer(Server $server): RedirectResponse
    {
        $server->delete();

        return redirect()
            ->route('dashboard')
            ->with('status', 'Server removed from monitoring.');
    }

    public function resolveAlert(Alert $alert): RedirectResponse|JsonResponse
    {
        $alert->update(['resolved_at' => now()]);

        if (request()->expectsJson()) {
            return response()->json(['ok' => true]);
        }

        return back()->with('status', 'Alert marked as resolved.');
    }

    /**
     * @return array<string, mixed>
     */
    private function buildOverviewPayload(): array
    {
        $servers = Server::query()
            ->with('activeAlerts')
            ->orderByDesc('last_seen_at')
            ->orderBy('name')
            ->get();

        $mappedServers = $servers->map(function (Server $server): array {
            $status = $server->effectiveStatus();
            $metrics = $server->latest_metrics ?? [];

            return [
                'id' => $server->id,
                'name' => $server->name,
                'hostname' => $server->hostname,
                'ip_address' => $server->ip_address,
                'os' => trim(($server->os_name ?? '') . ' ' . ($server->os_version ?? '')) ?: 'Pending agent',
                'arch' => $server->arch,
                'cpu_cores' => $server->cpu_cores,
                'total_memory_bytes' => $server->total_memory_bytes,
                'token_prefix' => $server->token_prefix,
                'status' => $status,
                'uptime_seconds' => $server->uptime_seconds,
                'last_seen_at' => $server->last_seen_at?->toIso8601String(),
                'last_seen_human' => $server->last_seen_at?->diffForHumans() ?? 'Never',
                'cpu_percent' => (float) ($metrics['cpu_percent'] ?? 0),
                'memory_percent' => (float) ($metrics['memory_percent'] ?? 0),
                'memory_used_bytes' => (int) ($metrics['memory_used_bytes'] ?? 0),
                'memory_total_bytes' => (int) ($metrics['memory_total_bytes'] ?? $server->total_memory_bytes ?? 0),
                'disk_percent' => (float) ($metrics['disk_percent'] ?? 0),
                'net_rx_bps' => (int) ($metrics['net_rx_bps'] ?? 0),
                'net_tx_bps' => (int) ($metrics['net_tx_bps'] ?? 0),
                'active_alerts_count' => $server->activeAlerts->count(),
                'url' => route('servers.show', $server),
            ];
        })->values();

        $activeAlerts = Alert::query()
            ->with('server:id,name,hostname')
            ->whereNull('resolved_at')
            ->latest()
            ->limit(20)
            ->get()
            ->map(fn (Alert $alert): array => [
                'id' => $alert->id,
                'server_id' => $alert->server_id,
                'server_name' => $alert->server?->name ?? 'Unknown',
                'metric_type' => $alert->metric_type,
                'severity' => $alert->severity,
                'message' => $alert->message,
                'created_human' => $alert->created_at?->diffForHumans() ?? '',
                'resolve_url' => route('alerts.resolve', $alert),
            ])->values();

        $onlineServers = $mappedServers->where('status', '!=', 'offline');
        $avgCpu = $onlineServers->count() > 0 ? round($onlineServers->avg('cpu_percent'), 1) : 0.0;
        $avgMem = $onlineServers->count() > 0 ? round($onlineServers->avg('memory_percent'), 1) : 0.0;

        return [
            'generated_at' => now()->toIso8601String(),
            'summary' => [
                'total_servers' => $mappedServers->count(),
                'online_servers' => $onlineServers->count(),
                'offline_servers' => $mappedServers->where('status', 'offline')->count(),
                'warning_servers' => $mappedServers->where('status', 'warning')->count(),
                'active_alerts' => $activeAlerts->count(),
                'avg_cpu_percent' => $avgCpu,
                'avg_memory_percent' => $avgMem,
            ],
            'servers' => $mappedServers,
            'alerts' => $activeAlerts,
        ];
    }

    /**
     * @return array<string, mixed>
     */
    private function buildServerDetailPayload(Server $server): array
    {
        $server->load('activeAlerts');

        $snapshots = $server->snapshots()
            ->orderByDesc('recorded_at')
            ->limit(40)
            ->get()
            ->reverse()
            ->values();

        $alerts = $server->alerts()
            ->latest()
            ->limit(15)
            ->get()
            ->map(fn (Alert $alert): array => [
                'id' => $alert->id,
                'metric_type' => $alert->metric_type,
                'severity' => $alert->severity,
                'message' => $alert->message,
                'resolved_at' => $alert->resolved_at?->toIso8601String(),
                'created_human' => $alert->created_at?->diffForHumans() ?? '',
                'resolve_url' => route('alerts.resolve', $alert),
            ])->values();

        return [
            'server' => [
                'id' => $server->id,
                'name' => $server->name,
                'hostname' => $server->hostname,
                'ip_address' => $server->ip_address,
                'os_name' => $server->os_name,
                'os_version' => $server->os_version,
                'kernel_version' => $server->kernel_version,
                'arch' => $server->arch,
                'cpu_cores' => $server->cpu_cores,
                'total_memory_bytes' => $server->total_memory_bytes,
                'token_prefix' => $server->token_prefix,
                'status' => $server->effectiveStatus(),
                'uptime_seconds' => $server->uptime_seconds,
                'last_seen_human' => $server->last_seen_at?->diffForHumans() ?? 'Never',
                'cpu_warning_threshold' => $server->cpu_warning_threshold,
                'memory_warning_threshold' => $server->memory_warning_threshold,
                'disk_warning_threshold' => $server->disk_warning_threshold,
                'latest_metrics' => $server->latest_metrics ?? [],
            ],
            'history' => $snapshots->map(fn ($s): array => [
                'time' => $s->recorded_at->format('H:i:s'),
                'cpu_percent' => $s->cpu_percent,
                'memory_percent' => $s->memory_percent,
                'disk_percent' => $s->disk_percent,
                'net_rx_bps' => $s->net_rx_bps,
                'net_tx_bps' => $s->net_tx_bps,
            ])->values(),
            'alerts' => $alerts,
        ];
    }
}
