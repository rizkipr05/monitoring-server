@extends('layouts.app')

@section('title', 'Alerts & Webhooks')

@section('content')
<div class="space-y-6">
    <div>
        <h1 class="text-2xl font-bold text-white">Alert &amp; Notification Center</h1>
        <p class="mt-1 text-sm text-slate-400">Configure Webhook, Slack, or Discord alert endpoints and review recent incidents.</p>
    </div>

    <div class="grid gap-6 lg:grid-cols-3">
        @if (auth()->user()->isAdmin())
        <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
            <h2 class="mb-4 text-sm font-semibold text-white">Add Notification Channel</h2>
            <form method="POST" action="{{ route('notifications.store') }}" class="space-y-4">
                @csrf
                <div>
                    <label class="mb-1 block text-xs text-slate-300">Channel Name</label>
                    <input name="name" type="text" required placeholder="Ops Slack / Discord"
                        class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white">
                </div>
                <div>
                    <label class="mb-1 block text-xs text-slate-300">Type</label>
                    <select name="type" class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white">
                        <option value="webhook">Generic JSON Webhook</option>
                        <option value="slack">Slack Incoming Webhook</option>
                        <option value="discord">Discord Webhook</option>
                    </select>
                </div>
                <div>
                    <label class="mb-1 block text-xs text-slate-300">Webhook URL</label>
                    <input name="url" type="url" required placeholder="https://hooks.slack.com/services/..."
                        class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white">
                </div>
                <button type="submit" class="w-full rounded-xl bg-emerald-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-emerald-400">
                    Save Channel
                </button>
            </form>
        </div>
        @endif

        <div class="space-y-4 {{ auth()->user()->isAdmin() ? 'lg:col-span-2' : 'lg:col-span-3' }}">
            <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
                <h2 class="mb-3 text-sm font-semibold text-white">Configured Channels</h2>
                <div class="space-y-3">
                    @forelse ($channels as $ch)
                        <div class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-800 bg-slate-950/60 p-3 text-xs">
                            <div>
                                <div class="font-semibold text-white">{{ $ch->name }} <span class="rounded bg-slate-800 px-1.5 py-0.5 text-[10px] uppercase text-sky-300">{{ $ch->type }}</span></div>
                                <div class="mt-0.5 truncate text-slate-400 max-w-md">{{ $ch->url }}</div>
                            </div>
                            <div class="flex items-center gap-2">
                                @if (auth()->user()->isOperatorOrAbove())
                                    <form method="POST" action="{{ route('notifications.test', $ch) }}">
                                        @csrf
                                        <button type="submit" class="rounded bg-sky-500/15 px-2.5 py-1 text-sky-300 hover:bg-sky-500/25">Test</button>
                                    </form>
                                @endif
                                @if (auth()->user()->isAdmin())
                                    <form method="POST" action="{{ route('notifications.toggle', $ch) }}">
                                        @csrf
                                        <button type="submit" class="rounded bg-slate-800 px-2.5 py-1 text-slate-300 hover:bg-slate-700">{{ $ch->is_enabled ? 'Disable' : 'Enable' }}</button>
                                    </form>
                                    <form method="POST" action="{{ route('notifications.destroy', $ch) }}">
                                        @csrf
                                        @method('DELETE')
                                        <button type="submit" class="rounded bg-rose-500/15 px-2.5 py-1 text-rose-300 hover:bg-rose-500/25">Delete</button>
                                    </form>
                                @endif
                            </div>
                        </div>
                    @empty
                        <p class="text-xs text-slate-500">No notification channels configured yet.</p>
                    @endforelse
                </div>
            </div>

            <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
                <h2 class="mb-3 text-sm font-semibold text-white">Alert History</h2>
                <div class="space-y-2 text-xs">
                    @forelse ($recentAlerts as $alert)
                        <div class="flex items-center justify-between rounded-xl border border-slate-800 bg-slate-950/50 p-3">
                            <div>
                                <span class="font-semibold text-white">{{ $alert->server?->name ?? 'Server' }}</span>
                                <span class="mx-1 text-slate-500">•</span>
                                <span class="text-slate-300">{{ $alert->message }}</span>
                            </div>
                            <span class="rounded px-2 py-0.5 text-[10px] uppercase {{ $alert->resolved_at ? 'bg-slate-800 text-slate-400' : 'bg-amber-500/20 text-amber-300' }}">
                                {{ $alert->resolved_at ? 'Resolved' : $alert->severity }}
                            </span>
                        </div>
                    @empty
                        <p class="text-slate-500">No alerts recorded yet.</p>
                    @endforelse
                </div>
            </div>
        </div>
    </div>
</div>
@endsection
