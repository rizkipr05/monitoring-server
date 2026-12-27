<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('metric_snapshots', function (Blueprint $table) {
            $table->id();
            $table->foreignId('server_id')->constrained()->cascadeOnDelete();
            $table->float('cpu_percent');
            $table->float('memory_percent');
            $table->unsignedBigInteger('memory_used_bytes');
            $table->unsignedBigInteger('memory_total_bytes');
            $table->float('disk_percent')->default(0);
            $table->unsignedBigInteger('net_rx_bps')->default(0);
            $table->unsignedBigInteger('net_tx_bps')->default(0);
            $table->float('load_one')->nullable();
            $table->unsignedBigInteger('uptime_seconds')->default(0);
            $table->json('disks')->nullable();
            $table->json('top_processes')->nullable();
            $table->timestamp('recorded_at');
            $table->timestamps();

            $table->index(['server_id', 'recorded_at']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('metric_snapshots');
    }
};
