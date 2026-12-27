@extends('layouts.app')

@section('title', 'Dashboard')

@section('content')
<div class="space-y-6">
    <div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div>
            <h1 class="text-2xl font-bold tracking-tight text-white">Infrastructure Overview</h1>
            <p class="mt-1 text-sm text-slate-400">
                Real-time Rust Axum + WebSocket telemetry • <span id="last-updated" class="text-emerald-400">Syncing...</span>
            </p>
        </div>
        @if (auth()->user()->isAdmin())
            <button type="button" onclick="document.getElementById('add-server-modal').classList.remove('hidden')"
                class="inline-flex items-center gap-2 rounded-xl bg-emerald-500 px-4 py-2.5 text-sm font-semibold text-slate-950 transition hover:bg-emerald-400">
                <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                    <path stroke-linecap="round" stroke-linejoin="round" d="M12 4v16m8-8H4" />
                </svg>
                Add Server Node
            </button>
        @endif
    </div>

    <!-- Leptos WASM Live Stream Mount Point -->
    <div id="leptos-live-feed"></div>

    <!-- Summary KPI Cards -->
    <div class="grid grid-cols-2 gap-4 lg:grid-cols-5">
        <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-4">
            <div class="text-xs font-medium text-slate-400">Total Nodes</div>
            <div id="kpi-total" class="mt-2 text-2xl font-bold text-white">{{ $initialOverview['summary']['total_servers'] }}</div>
        </div>
        <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-4">
            <div class="text-xs font-medium text-slate-400">Online</div>
            <div id="kpi-online" class="mt-2 text-2xl font-bold text-emerald-400">{{ $initialOverview['summary']['online_servers'] }}</div>
        </div>
        <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-4">
            <div class="text-xs font-medium text-slate-400">Active Alerts</div>
            <div id="kpi-alerts" class="mt-2 text-2xl font-bold text-amber-400">{{ $initialOverview['summary']['active_alerts'] }}</div>
        </div>
        <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-4">
            <div class="text-xs font-medium text-slate-400">Fleet Avg CPU</div>
            <div id="kpi-cpu" class="mt-2 text-2xl font-bold text-sky-400">{{ $initialOverview['summary']['avg_cpu_percent'] }}%</div>
        </div>
        <div class="col-span-2 rounded-2xl border border-slate-800 bg-slate-900/70 p-4 lg:col-span-1">
            <div class="text-xs font-medium text-slate-400">Fleet Avg Memory</div>
            <div id="kpi-mem" class="mt-2 text-2xl font-bold text-violet-400">{{ $initialOverview['summary']['avg_memory_percent'] }}%</div>
        </div>
    </div>

    <div class="grid gap-6 lg:grid-cols-3">
        <!-- Servers Grid -->
        <div class="space-y-4 lg:col-span-2">
            <div class="flex items-center justify-between">
                <h2 class="text-sm font-semibold uppercase tracking-wider text-slate-400">Monitored Nodes</h2>
                <span class="text-xs text-slate-500">WebSocket push + 3s fallback</span>
            </div>
            <div id="servers-grid" class="grid gap-4 sm:grid-cols-2"></div>
        </div>

        <!-- Active Alerts Panel -->
        <div class="space-y-4">
            <h2 class="text-sm font-semibold uppercase tracking-wider text-slate-400">Active Threshold Alerts</h2>
            <div id="alerts-list" class="space-y-3 rounded-2xl border border-slate-800 bg-slate-900/70 p-4"></div>
        </div>
    </div>
</div>

@if (auth()->user()->isAdmin())
<!-- Add Server Modal -->
<div id="add-server-modal" class="fixed inset-0 z-50 hidden items-center justify-center bg-slate-950/80 p-4 backdrop-blur-sm flex">
    <div class="w-full max-w-md rounded-2xl border border-slate-800 bg-slate-900 p-6 shadow-2xl">
        <div class="mb-4 flex items-center justify-between">
            <h3 class="text-lg font-semibold text-white">Register Server Node</h3>
            <button type="button" onclick="document.getElementById('add-server-modal').classList.add('hidden')" class="text-slate-400 hover:text-white">&times;</button>
        </div>
        <form method="POST" action="{{ route('servers.store') }}" class="space-y-4">
            @csrf
            <div>
                <label class="mb-1 block text-xs font-medium text-slate-300">Server Name</label>
                <input name="name" type="text" required placeholder="e.g. prod-api-01"
                    class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3.5 py-2 text-sm text-white focus:border-emerald-500 focus:outline-none">
            </div>
            <div class="grid grid-cols-3 gap-3">
                <div>
                    <label class="mb-1 block text-xs font-medium text-slate-300">CPU Alert %</label>
                    <input name="cpu_warning_threshold" type="number" value="80" min="10" max="100"
                        class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white focus:border-emerald-500 focus:outline-none">
                </div>
                <div>
                    <label class="mb-1 block text-xs font-medium text-slate-300">RAM Alert %</label>
                    <input name="memory_warning_threshold" type="number" value="85" min="10" max="100"
                        class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white focus:border-emerald-500 focus:outline-none">
                </div>
                <div>
                    <label class="mb-1 block text-xs font-medium text-slate-300">Disk Alert %</label>
                    <input name="disk_warning_threshold" type="number" value="90" min="10" max="100"
                        class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white focus:border-emerald-500 focus:outline-none">
                </div>
            </div>
            <div class="flex justify-end gap-2 pt-2">
                <button type="button" onclick="document.getElementById('add-server-modal').classList.add('hidden')"
                    class="rounded-xl border border-slate-700 px-4 py-2 text-xs font-medium text-slate-300 hover:bg-slate-800">Cancel</button>
                <button type="submit" class="rounded-xl bg-emerald-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-emerald-400">Create &amp; Generate Token</button>
            </div>
        </form>
    </div>
</div>
@endif
@endsection

@push('scripts')
<script type="module">
const wsUrl = @json($axumWsUrl . '/ws/telemetry?token=' . $axumToken);
if (document.getElementById('leptos-live-feed')) {
    import('/wasm/pulsenode_frontend.js')
        .then(async (mod) => {
            await mod.default();
            mod.mount_pulsenode_feed('leptos-live-feed', wsUrl);
        })
        .catch(() => {
            // WASM bundle optional fallback
        });
}
</script>
<script>
(() => {
    const initialData = @json($initialOverview);
    const csrfToken = document.querySelector('meta[name="csrf-token"]').content;
    const canOperate = @json(auth()->user()->isOperatorOrAbove());
    const wsUrl = @json($axumWsUrl . '/ws/telemetry?token=' . $axumToken);

    const escapeHtml = (val) => String(val ?? '').replace(/[&<>"']/g, (c) => ({
        '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
    }[c]));

    const formatBps = (bps) => {
        if (!bps) return '0 B/s';
        const units = ['B/s', 'KB/s', 'MB/s', 'GB/s'];
        const idx = Math.min(units.length - 1, Math.floor(Math.log(bps) / Math.log(1024)));
        return `${(bps / Math.pow(1024, idx)).toFixed(idx === 0 ? 0 : 1)} ${units[idx]}`;
    };

    const statusBadge = (status) => {
        const map = {
            online: 'bg-emerald-500/15 text-emerald-400 ring-emerald-500/30',
            warning: 'bg-amber-500/15 text-amber-400 ring-amber-500/30',
            offline: 'bg-slate-800 text-slate-400 ring-slate-700',
        };
        const dot = status === 'online' ? 'bg-emerald-400 animate-pulse' : (status === 'warning' ? 'bg-amber-400 animate-pulse' : 'bg-slate-500');
        return `<span class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-xs font-medium ring-1 ${map[status] || map.offline}">
            <span class="h-1.5 w-1.5 rounded-full ${dot}"></span>${escapeHtml(status)}
        </span>`;
    };

    const progressBar = (label, value, colorClass) => {
        const clamped = Math.max(0, Math.min(100, Number(value || 0)));
        return `<div>
            <div class="mb-1 flex justify-between text-xs">
                <span class="text-slate-400">${label}</span>
                <span class="font-medium text-slate-200">${clamped.toFixed(1)}%</span>
            </div>
            <div class="h-1.5 w-full overflow-hidden rounded-full bg-slate-800">
                <div class="h-full rounded-full transition-all duration-300 ${colorClass}" style="width: ${clamped}%"></div>
            </div>
        </div>`;
    };

    function render(data) {
        document.getElementById('kpi-total').textContent = data.summary.total_servers;
        document.getElementById('kpi-online').textContent = data.summary.online_servers;
        document.getElementById('kpi-alerts').textContent = data.summary.active_alerts;
        document.getElementById('kpi-cpu').textContent = `${data.summary.avg_cpu_percent}%`;
        document.getElementById('kpi-mem').textContent = `${data.summary.avg_memory_percent}%`;
        document.getElementById('last-updated').textContent = `Updated ${new Date(data.generated_at).toLocaleTimeString()}`;

        const grid = document.getElementById('servers-grid');
        if (!data.servers.length) {
            grid.innerHTML = `<div class="sm:col-span-2 rounded-2xl border border-dashed border-slate-800 p-8 text-center text-sm text-slate-400">No server nodes registered yet.</div>`;
        } else {
            grid.innerHTML = data.servers.map((s) => `
                <a href="${escapeHtml(s.url)}" class="group block rounded-2xl border border-slate-800 bg-slate-900/70 p-5 transition hover:border-emerald-500/40 hover:bg-slate-900">
                    <div class="flex items-start justify-between gap-2">
                        <div class="min-w-0">
                            <h3 class="truncate text-base font-semibold text-white group-hover:text-emerald-300">${escapeHtml(s.name)}</h3>
                            <p class="truncate text-xs text-slate-400">${escapeHtml(s.hostname || 'Awaiting first heartbeat')} • ${escapeHtml(s.os)}</p>
                        </div>
                        ${statusBadge(s.status)}
                    </div>
                    <div class="mt-4 space-y-2.5">
                        ${progressBar('CPU', s.cpu_percent, s.cpu_percent > 80 ? 'bg-amber-400' : 'bg-sky-400')}
                        ${progressBar('Memory', s.memory_percent, s.memory_percent > 85 ? 'bg-rose-400' : 'bg-violet-400')}
                        ${progressBar('Disk (max)', s.disk_percent, s.disk_percent > 90 ? 'bg-rose-400' : 'bg-emerald-400')}
                    </div>
                    <div class="mt-4 flex items-center justify-between border-t border-slate-800/80 pt-3 text-[11px] text-slate-400">
                        <span>Net: ↓ ${formatBps(s.net_rx_bps)} / ↑ ${formatBps(s.net_tx_bps)}</span>
                        <span>${escapeHtml(s.last_seen_human)}</span>
                    </div>
                </a>
            `).join('');
        }

        const alertsEl = document.getElementById('alerts-list');
        if (!data.alerts.length) {
            alertsEl.innerHTML = `<div class="py-6 text-center text-xs text-slate-500">All monitored nodes are within configured thresholds.</div>`;
        } else {
            alertsEl.innerHTML = data.alerts.map((a) => `
                <div class="rounded-xl border border-amber-500/20 bg-amber-500/5 p-3">
                    <div class="flex items-center justify-between gap-2">
                        <span class="text-xs font-semibold text-amber-300">${escapeHtml(a.server_name)}</span>
                        <span class="rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] uppercase text-amber-300">${escapeHtml(a.severity)}</span>
                    </div>
                    <p class="mt-1 text-xs text-slate-300">${escapeHtml(a.message)}</p>
                    <div class="mt-2 flex items-center justify-between text-[11px] text-slate-500">
                        <span>${escapeHtml(a.created_human)}</span>
                        ${canOperate ? `<button type="button" data-resolve="${escapeHtml(a.resolve_url)}" class="resolve-btn text-emerald-400 hover:text-emerald-300">Resolve</button>` : ''}
                    </div>
                </div>
            `).join('');

            alertsEl.querySelectorAll('.resolve-btn').forEach((btn) => {
                btn.addEventListener('click', async () => {
                    await fetch(btn.dataset.resolve, {
                        method: 'POST',
                        headers: { 'X-CSRF-TOKEN': csrfToken, 'Accept': 'application/json' },
                    });
                    refresh();
                });
            });
        }
    }

    async function refresh() {
        try {
            const res = await fetch('{{ route('dashboard.overview') }}', { headers: { 'Accept': 'application/json' } });
            if (res.ok) render(await res.json());
        } catch (err) {
            console.error('Overview poll failed', err);
        }
    }

    try {
        const ws = new WebSocket(wsUrl);
        ws.onmessage = () => refresh();
    } catch (_) {}

    render(initialData);
    setInterval(refresh, 3000);
})();
</script>
@endpush
