<?php

use App\Http\Controllers\Admin\UserManagementController;
use App\Http\Controllers\Auth\AuthenticatedSessionController;
use App\Http\Controllers\Auth\RegisteredUserController;
use App\Http\Controllers\DashboardController;
use App\Http\Controllers\NotificationChannelController;
use App\Http\Controllers\TroubleshootingController;
use Illuminate\Support\Facades\Route;

Route::get('/', function () {
    return auth()->check()
        ? redirect()->route('dashboard')
        : redirect()->route('login');
});

Route::middleware('guest')->group(function (): void {
    Route::get('/login', [AuthenticatedSessionController::class, 'create'])->name('login');
    Route::post('/login', [AuthenticatedSessionController::class, 'store']);
    Route::get('/register', [RegisteredUserController::class, 'create'])->name('register');
    Route::post('/register', [RegisteredUserController::class, 'store']);
});

Route::middleware(['auth', 'role'])->group(function (): void {
    Route::post('/logout', [AuthenticatedSessionController::class, 'destroy'])->name('logout');

    Route::get('/dashboard', [DashboardController::class, 'index'])->name('dashboard');
    Route::get('/dashboard/overview.json', [DashboardController::class, 'overview'])->name('dashboard.overview');

    Route::get('/servers/{server}', [DashboardController::class, 'show'])->name('servers.show');
    Route::get('/dashboard/servers/{server}.json', [DashboardController::class, 'serverMetrics'])->name('servers.metrics');

    Route::get('/troubleshooting', [TroubleshootingController::class, 'index'])->name('troubleshooting.index');
    Route::get('/notifications', [NotificationChannelController::class, 'index'])->name('notifications.index');

    Route::middleware('role:admin,operator')->group(function (): void {
        Route::post('/alerts/{alert}/resolve', [DashboardController::class, 'resolveAlert'])->name('alerts.resolve');
        Route::post('/troubleshooting/{server}/run', [TroubleshootingController::class, 'run'])->name('troubleshooting.run');
        Route::post('/notifications/{channel}/test', [NotificationChannelController::class, 'test'])->name('notifications.test');
    });

    Route::middleware('role:admin')->group(function (): void {
        Route::post('/servers', [DashboardController::class, 'storeServer'])->name('servers.store');
        Route::delete('/servers/{server}', [DashboardController::class, 'destroyServer'])->name('servers.destroy');

        Route::post('/notifications', [NotificationChannelController::class, 'store'])->name('notifications.store');
        Route::post('/notifications/{channel}/toggle', [NotificationChannelController::class, 'toggle'])->name('notifications.toggle');
        Route::delete('/notifications/{channel}', [NotificationChannelController::class, 'destroy'])->name('notifications.destroy');

        Route::get('/admin/users', [UserManagementController::class, 'index'])->name('admin.users');
        Route::post('/admin/users', [UserManagementController::class, 'store'])->name('admin.users.store');
        Route::patch('/admin/users/{user}', [UserManagementController::class, 'updateRole'])->name('admin.users.update');
    });
});
