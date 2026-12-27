<?php

namespace App\Http\Controllers;

use App\Models\Alert;
use App\Models\Server;
use App\Models\TroubleshootingReport;
use App\Services\AxumTokenService;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Http;
use Illuminate\View\View;

class TroubleshootingController extends Controller
{
    public function index(AxumTokenService $tokens): View
    {
        return view('troubleshooting.index', [
            'servers' => Server::query()->orderBy('name')->get(),
            'reports' => TroubleshootingReport::query()
                ->with(['server:id,name,hostname', 'user:id,name'])
                ->latest()
                ->limit(15)
                ->get(),
            'axumUrl' => config('services.axum.url'),
            'axumToken' => $tokens->issueForUser(request()->user()),
        ]);
    }

    public function run(Request $request, Server $server, AxumTokenService $tokens): RedirectResponse
    {
        $axumUrl = rtrim((string) config('services.axum.url'), '/');
        $checks = [];

        // Ask the Rust Axum backend to run live host/container/network checks if reachable.
        try {
            $resp = Http::timeout(5)
                ->withToken($tokens->issueForUser($request->user()))
                ->post("{$axumUrl}/api/v1/servers/{$server->id}/troubleshoot");

            if ($resp->successful() && is_array($resp->json('checks'))) {
                $checks = $resp->json('checks');
            }
        } catch (\Throwable) {
            // Fall back to database-driven diagnostic checks below.
        }

        if ($checks === []) {
            $checks = $this->runFallbackChecks($server);
        }

        $hasFail = collect($checks)->contains(fn (array $c): bool => ($c['status'] ?? '') === 'fail');
        $hasWarn = collect($checks)->contains(fn (array $c): bool => ($c['status'] ?? '') === 'warn');
        $overall = $hasFail ? 'fail' : ($hasWarn ? 'warn' : 'pass');

        $passedCount = collect($checks)->where('status', 'pass')->count();
        $totalCount = count($checks);

        TroubleshootingReport::create([
            'server_id' => $server->id,
            'triggered_by' => $request->user()?->id,
            'overall_status' => $overall,
            'summary' => "{$passedCount}/{$totalCount} checks passed on {$server->name}",
            'checks' => $checks,
        ]);

        return back()->with('status', "Diagnostics completed for {$server->name} ({$overall}).");
    }

    /**
     * @return array<int, array<string, string>>
     */
    private function runFallbackChecks(Server $server): array
    {
        $metrics = $server->latest_metrics ?? [];
        $online = $server->isOnline();
        $cpu = (float) ($metrics['cpu_percent'] ?? 0);
        $mem = (float) ($metrics['memory_percent'] ?? 0);
        $disk = (float) ($metrics['disk_percent'] ?? 0);
        $activeAlerts = Alert::query()->where('server_id', $server->id)->whereNull('resolved_at')->count();
        $containers = is_array($metrics['containers'] ?? null) ? $metrics['containers'] : [];
        $unhealthyContainers = collect($containers)->filter(fn ($c) => ($c['state'] ?? '') !== 'running')->count();

        return [
            [
                'category' => 'network',
                'name' => 'Agent Heartbeat Connectivity',
                'status' => $online ? 'pass' : 'fail',
                'detail' => $online
                    ? 'Agent heartbeat received within 30s window.'
                    : 'No recent heartbeat received from monitoring-agent.',
            ],
            [
                'category' => 'server',
                'name' => 'CPU & Memory Pressure',
                'status' => ($cpu >= $server->cpu_warning_threshold || $mem >= $server->memory_warning_threshold) ? 'warn' : 'pass',
                'detail' => sprintf('CPU %.1f%% (threshold %.1f%%), RAM %.1f%% (threshold %.1f%%)', $cpu, $server->cpu_warning_threshold, $mem, $server->memory_warning_threshold),
            ],
            [
                'category' => 'server',
                'name' => 'Storage Capacity',
                'status' => $disk >= $server->disk_warning_threshold ? 'warn' : 'pass',
                'detail' => sprintf('Max partition usage %.1f%% (threshold %.1f%%)', $disk, $server->disk_warning_threshold),
            ],
            [
                'category' => 'container',
                'name' => 'Docker / Podman Containers',
                'status' => $unhealthyContainers > 0 ? 'warn' : 'pass',
                'detail' => count($containers) > 0
                    ? sprintf('%d containers discovered, %d non-running.', count($containers), $unhealthyContainers)
                    : 'No containers reported in latest snapshot.',
            ],
            [
                'category' => 'logs',
                'name' => 'Active Error Alerts',
                'status' => $activeAlerts > 0 ? 'warn' : 'pass',
                'detail' => "{$activeAlerts} unresolved threshold/system alerts in database.",
            ],
        ];
    }
}
