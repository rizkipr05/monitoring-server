<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('servers', function (Blueprint $table) {
            $table->id();
            $table->string('name');
            $table->string('hostname')->nullable();
            $table->string('ip_address', 45)->nullable();
            $table->string('os_name')->nullable();
            $table->string('os_version')->nullable();
            $table->string('kernel_version')->nullable();
            $table->string('arch', 32)->nullable();
            $table->unsignedInteger('cpu_cores')->nullable();
            $table->unsignedBigInteger('total_memory_bytes')->nullable();
            $table->string('api_token_hash', 64)->unique();
            $table->string('token_prefix', 16);
            $table->string('status', 20)->default('offline');
            $table->float('cpu_warning_threshold')->default(80.0);
            $table->float('memory_warning_threshold')->default(85.0);
            $table->float('disk_warning_threshold')->default(90.0);
            $table->unsignedBigInteger('uptime_seconds')->nullable();
            $table->timestamp('last_seen_at')->nullable()->index();
            $table->json('latest_metrics')->nullable();
            $table->timestamps();
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('servers');
    }
};
