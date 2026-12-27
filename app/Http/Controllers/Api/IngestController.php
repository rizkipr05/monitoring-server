<?php

namespace App\Http\Controllers\Api;

use App\Http\Controllers\Controller;
use App\Models\Server;
use App\Services\MetricIngestionService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class IngestController extends Controller
{
    public function health(): JsonResponse
    {
        return response()->json([
            'status' => 'ok',
            'service' => config('app.name', 'Monitoring Server'),
            'timestamp' => now()->toIso8601String(),
        ]);
    }

    public function store(Request $request, MetricIngestionService $ingestionService): JsonResponse
    {
        $token = $request->bearerToken() ?: (string) $request->header('X-Agent-Token', '');
        if ($token === '') {
            return response()->json(['message' => 'Missing agent token.'], 401);
        }

        $server = Server::findByPlainToken($token);
        if ($server === null) {
            return response()->json(['message' => 'Invalid agent token.'], 401);
        }

        $validated = $request->validate([
            'hostname' => ['nullable', 'string', 'max:255'],
            'os_name' => ['nullable', 'string', 'max:255'],
            'os_version' => ['nullable', 'string', 'max:255'],
            'kernel_version' => ['nullable', 'string', 'max:255'],
            'arch' => ['nullable', 'string', 'max:32'],
            'uptime_seconds' => ['nullable', 'integer', 'min:0'],
            'collected_at' => ['nullable', 'date'],
            'cpu' => ['required', 'array'],
            'cpu.usage_percent' => ['required', 'numeric', 'min:0', 'max:100'],
            'cpu.cores_count' => ['nullable', 'integer', 'min:1'],
            'cpu.per_core' => ['nullable', 'array'],
            'cpu.load_avg' => ['nullable', 'array'],
            'memory' => ['required', 'array'],
            'memory.total_bytes' => ['required', 'integer', 'min:1'],
            'memory.used_bytes' => ['required', 'integer', 'min:0'],
            'memory.usage_percent' => ['nullable', 'numeric', 'min:0', 'max:100'],
            'memory.swap_total_bytes' => ['nullable', 'integer', 'min:0'],
            'memory.swap_used_bytes' => ['nullable', 'integer', 'min:0'],
            'disks' => ['nullable', 'array'],
            'network' => ['nullable', 'array'],
            'network.rx_bytes_per_sec' => ['nullable', 'integer', 'min:0'],
            'network.tx_bytes_per_sec' => ['nullable', 'integer', 'min:0'],
            'top_processes' => ['nullable', 'array'],
        ]);

        $snapshot = $ingestionService->ingest($server, $validated, $request->ip());

        return response()->json([
            'ok' => true,
            'server_id' => $server->id,
            'status' => $server->fresh()->status,
            'snapshot_id' => $snapshot->id,
            'recorded_at' => $snapshot->recorded_at->toIso8601String(),
        ], 201);
    }
}
