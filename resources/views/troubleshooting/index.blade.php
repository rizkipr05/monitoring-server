@extends('layouts.app')

@section('title', 'Troubleshooting Center')

@section('content')
<div class="space-y-6">
    <div>
        <h1 class="text-2xl font-bold text-white">Troubleshooting Center</h1>
        <p class="mt-1 text-sm text-slate-400">Automated diagnostics for server resources, Docker/Podman containers, network connectivity, and error logs.</p>
    </div>

    <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
        <h2 class="mb-3 text-sm font-semibold text-white">Run Diagnostic Suite</h2>
        <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
            @forelse ($servers as $server)
                <div class="flex items-center justify-between rounded-xl border border-slate-800 bg-slate-950/70 p-4">
                    <div>
                        <div class="font-medium text-white">{{ $server->name }}</div>
                        <div class="text-xs text-slate-400">{{ $server->hostname ?? 'Pending host' }} • {{ $server->effectiveStatus() }}</div>
                    </div>
                    @if (auth()->user()->isOperatorOrAbove())
                        <form method="POST" action="{{ route('troubleshooting.run', $server) }}">
                            @csrf
                            <button type="submit" class="rounded-lg bg-sky-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400">
                                Diagnose
                            </button>
                        </form>
                    @endif
                </div>
            @empty
                <p class="text-xs text-slate-500">No servers registered.</p>
            @endforelse
        </div>
    </div>

    <div class="space-y-4">
        <h2 class="text-sm font-semibold uppercase tracking-wider text-slate-400">Diagnostic Reports</h2>
        @forelse ($reports as $report)
            <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
                <div class="flex flex-wrap items-center justify-between gap-2">
                    <div class="flex items-center gap-3">
                        <span class="rounded-full px-2.5 py-0.5 text-xs font-semibold uppercase {{ $report->overall_status === 'pass' ? 'bg-emerald-500/15 text-emerald-300' : ($report->overall_status === 'warn' ? 'bg-amber-500/15 text-amber-300' : 'bg-rose-500/15 text-rose-300') }}">
                            {{ $report->overall_status }}
                        </span>
                        <span class="font-semibold text-white">{{ $report->summary }}</span>
                    </div>
                    <span class="text-xs text-slate-400">{{ $report->created_at->diffForHumans() }} by {{ $report->user?->name ?? 'System' }}</span>
                </div>
                <div class="mt-4 grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                    @foreach ($report->checks ?? [] as $check)
                        <div class="rounded-xl border border-slate-800 bg-slate-950/60 p-3 text-xs">
                            <div class="flex items-center justify-between font-medium">
                                <span class="text-slate-200">{{ $check['name'] ?? '' }}</span>
                                <span class="uppercase {{ ($check['status'] ?? '') === 'pass' ? 'text-emerald-400' : (($check['status'] ?? '') === 'warn' ? 'text-amber-400' : 'text-rose-400') }}">{{ $check['status'] ?? '' }}</span>
                            </div>
                            <p class="mt-1 text-slate-400">{{ $check['detail'] ?? '' }}</p>
                        </div>
                    @endforeach
                </div>
            </div>
        @empty
            <div class="rounded-2xl border border-dashed border-slate-800 p-8 text-center text-sm text-slate-500">
                No diagnostic reports yet. Click "Diagnose" on any server above.
            </div>
        @endforelse
    </div>
</div>
@endsection
