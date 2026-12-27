<?php

namespace Database\Seeders;

use App\Models\Server;
use App\Models\User;
use Illuminate\Database\Console\Seeds\WithoutModelEvents;
use Illuminate\Database\Seeder;

class DatabaseSeeder extends Seeder
{
    use WithoutModelEvents;

    /**
     * Seed the application's database.
     */
    public function run(): void
    {
        $admin = User::query()->firstOrCreate(
            ['email' => 'admin@monitoring.local'],
            [
                'name' => 'Admin NOC',
                'password' => 'password',
                'role' => User::ROLE_ADMIN,
                'is_active' => true,
            ]
        );
        if ($admin->role !== User::ROLE_ADMIN) {
            $admin->update(['role' => User::ROLE_ADMIN, 'is_active' => true]);
        }

        User::query()->firstOrCreate(
            ['email' => 'operator@monitoring.local'],
            [
                'name' => 'Site Operator',
                'password' => 'password',
                'role' => User::ROLE_OPERATOR,
                'is_active' => true,
            ]
        );

        $demoToken = Server::generateToken('ms_dev_local_agent_token_0123456789abcdef');

        Server::query()->firstOrCreate(
            ['api_token_hash' => $demoToken['hash']],
            [
                'name' => 'Local Workstation',
                'token_prefix' => $demoToken['prefix'],
                'status' => 'offline',
                'cpu_warning_threshold' => 80.0,
                'memory_warning_threshold' => 85.0,
                'disk_warning_threshold' => 90.0,
            ]
        );
    }
}
