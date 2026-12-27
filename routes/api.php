<?php

use App\Http\Controllers\Api\IngestController;
use Illuminate\Support\Facades\Route;

Route::prefix('v1')->group(function (): void {
    Route::get('/health', [IngestController::class, 'health']);
    Route::post('/ingest', [IngestController::class, 'store']);
});
