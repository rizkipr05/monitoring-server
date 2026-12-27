<?php

namespace Tests\Feature;

use App\Models\Alert;
use App\Models\NotificationChannel;
use App\Models\Server;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class MonitoringTest extends TestCase
{
    use RefreshDatabase;

    public function test_health_endpoint_returns_ok(): void
    {
        $this->getJson('/api/v1/health')
            ->assertOk()
            ->assertJsonPath('status', 'ok');
    }

    public function test_ingest_rejects_missing_or_invalid_token(): void
    {
        $this->postJson('/api/v1/ingest', [])
            ->assertUnauthorized();

        $this->withToken('invalid-token')
            ->postJson('/api/v1/ingest', [])
            ->assertUnauthorized();
    }

    public function test_ingest_persists_metrics_and_evaluates_alerts(): void
    {
        $token = Server::generateToken('ms_test_token_1234567890');
        $server = Server::create([
            'name' => 'Test Node',
            'api_token_hash' => $token['hash'],
            'token_prefix' => $token['prefix'],
            'cpu_warning_threshold' => 80.0,
            'memory_warning_threshold' => 85.0,
            'disk_warning_threshold' => 90.0,
        ]);

        $highPayload = [
            'hostname' => 'node-01.internal',
            'os_name' => 'Linux',
            'os_version' => '24.04',
            'arch' => 'x86_64',
            'uptime_seconds' => 3600,
            'cpu' => [
                'usage_percent' => 92.5,
                'cores_count' => 8,
                'per_core' => [90.0, 95.0],
                'load_avg' => ['one' => 4.2, 'five' => 3.1, 'fifteen' => 2.0],
            ],
            'memory' => [
                'total_bytes' => 16_000_000_000,
                'used_bytes' => 8_000_000_000,
                'usage_percent' => 50.0,
            ],
            'disks' => [
                ['name' => 'nvme0n1', 'mount_point' => '/', 'file_system' => 'ext4', 'total_bytes' => 1000, 'used_bytes' => 400, 'available_bytes' => 600, 'usage_percent' => 40.0],
            ],
            'network' => [
                'rx_bytes_per_sec' => 10240,
                'tx_bytes_per_sec' => 4096,
            ],
            'top_processes' => [
                ['pid' => 101, 'name' => 'rustc', 'cpu_percent' => 75.0, 'memory_bytes' => 512000000],
            ],
        ];

        $this->withToken($token['plain'])
            ->postJson('/api/v1/ingest', $highPayload)
            ->assertCreated()
            ->assertJsonPath('ok', true)
            ->assertJsonPath('status', 'warning');

        $this->assertDatabaseHas('alerts', [
            'server_id' => $server->id,
            'metric_type' => 'cpu',
            'severity' => 'critical',
            'resolved_at' => null,
        ]);

        // Recovery payload resolves the CPU alert automatically.
        $highPayload['cpu']['usage_percent'] = 25.0;
        $this->withToken($token['plain'])
            ->postJson('/api/v1/ingest', $highPayload)
            ->assertCreated()
            ->assertJsonPath('status', 'online');

        $this->assertNotNull(Alert::where('server_id', $server->id)->first()->resolved_at);
    }

    public function test_rbac_controls_server_creation_troubleshooting_and_user_management(): void
    {
        $admin = User::factory()->create(['role' => User::ROLE_ADMIN, 'is_active' => true]);
        $operator = User::factory()->create(['role' => User::ROLE_OPERATOR, 'is_active' => true]);
        $viewer = User::factory()->create(['role' => User::ROLE_VIEWER, 'is_active' => true]);

        $this->get('/dashboard')->assertRedirect('/login');

        // Viewer cannot create servers or access admin user management
        $this->actingAs($viewer)->post('/servers', ['name' => 'Blocked'])->assertForbidden();
        $this->actingAs($viewer)->get('/admin/users')->assertForbidden();

        // Admin can create server and manage users
        $this->actingAs($admin)
            ->post('/servers', ['name' => 'Edge Node 1'])
            ->assertRedirect();

        $server = Server::where('name', 'Edge Node 1')->firstOrFail();

        $this->actingAs($admin)
            ->get('/admin/users')
            ->assertOk()
            ->assertSee($operator->email);

        // Operator can run troubleshooting diagnostics
        $this->actingAs($operator)
            ->post(route('troubleshooting.run', $server))
            ->assertRedirect();

        $this->assertDatabaseHas('troubleshooting_reports', [
            'server_id' => $server->id,
            'triggered_by' => $operator->id,
        ]);

        // Admin can add notification channels
        $this->actingAs($admin)
            ->post('/notifications', [
                'name' => 'Ops Webhook',
                'type' => 'webhook',
                'url' => 'https://example.com/hook',
            ])
            ->assertRedirect();

        $this->assertSame(1, NotificationChannel::count());

        $this->actingAs($viewer)
            ->get(route('servers.show', $server))
            ->assertOk()
            ->assertSee('Edge Node 1');
    }
}
