<?php

namespace App\Http\Controllers;

use App\Models\Alert;
use App\Models\NotificationChannel;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Http;
use Illuminate\Validation\Rule;
use Illuminate\View\View;

class NotificationChannelController extends Controller
{
    public function index(): View
    {
        return view('notifications.index', [
            'channels' => NotificationChannel::query()->latest()->get(),
            'recentAlerts' => Alert::query()->with('server:id,name')->latest()->limit(25)->get(),
        ]);
    }

    public function store(Request $request): RedirectResponse
    {
        $validated = $request->validate([
            'name' => ['required', 'string', 'max:120'],
            'type' => ['required', Rule::in(['webhook', 'slack', 'discord'])],
            'url' => ['required', 'url', 'max:500'],
        ]);

        NotificationChannel::create([
            ...$validated,
            'is_enabled' => true,
            'events' => ['cpu', 'memory', 'disk', 'container', 'offline'],
        ]);

        return back()->with('status', 'Notification channel added.');
    }

    public function toggle(NotificationChannel $channel): RedirectResponse
    {
        $channel->update(['is_enabled' => ! $channel->is_enabled]);

        return back()->with('status', 'Notification channel updated.');
    }

    public function test(NotificationChannel $channel): RedirectResponse
    {
        try {
            $payload = match ($channel->type) {
                'slack' => ['text' => "[PulseNode] Test alert notification for channel {$channel->name}"],
                'discord' => ['content' => "[PulseNode] Test alert notification for channel {$channel->name}"],
                default => [
                    'source' => 'PulseNode',
                    'event' => 'test_notification',
                    'channel' => $channel->name,
                    'timestamp' => now()->toIso8601String(),
                ],
            };

            $response = Http::timeout(5)->post($channel->url, $payload);
            $channel->update(['last_triggered_at' => now()]);

            return back()->with('status', "Webhook dispatched (HTTP {$response->status()}).");
        } catch (\Throwable $e) {
            return back()->withErrors(['webhook' => "Failed to reach webhook: {$e->getMessage()}"]);
        }
    }

    public function destroy(NotificationChannel $channel): RedirectResponse
    {
        $channel->delete();

        return back()->with('status', 'Notification channel removed.');
    }
}
