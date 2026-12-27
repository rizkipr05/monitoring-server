@extends('layouts.app')

@section('title', $server->name)

@section('content')
<div class="space-y-6">
    <div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div>
            <a href="{{ route('dashboard') }}" class="text-xs text-slate-400 hover:text-emerald-400">&larr; Back to Overview</a>
            <div class="mt-1 flex items-center gap-3">
                <h1 class="text-2xl font-bold text-white">{{ $server->name }}</h1>
                <span id="srv-status-badge" class="rounded-full bg-slate-800 px-2.5 py-0.5 text-xs text-slate-300">{{ $initialDetail['server']['status'] }}</span>
            </div>
            <p id="srv-meta" class="mt-1 text-xs text-slate-400"></p>
        </div>
        <div class="flex items-center gap-2">
            @if (auth()->user()->isOperatorOrAbove())
                <form method="POST" action="{{ route('troubleshooting.run', $server) }}">
                    @csrf
                    <button type="submit" class="rounded-xl border border-sky-500/30 bg-sky-500/10 px-3.5 py-2 text-xs font-medium text-sky-300 hover:bg-sky-500/20">
                        Run Diagnostics
                    </button>
                </form>
            @endif
            @if (auth()->user()->isAdmin())
                <form method="POST" action="{{ route('servers.destroy', $server) }}" onsubmit="return confirm('Delete this server and all telemetry history?')">
                    @csrf
                    @method('DELETE')
                    <button type="submit" class="rounded-xl border border-rose-500/30 bg-rose-500/10 px-3.5 py-2 text-xs font-medium text-rose-300 hover:bg-rose-500/20">
                        Delete Server
                    </button>
                </form>
            @endif
        </div>
    </div>

    @if (session('new_agent_token'))
        <div class="rounded-2xl border border-emerald-500/40 bg-emerald-500/10 p-5">
            <div class="text-sm font-semibold text-emerald-300">Agent Token Generated (shown once)</div>
            <p class="mt-1 text-xs text-slate-300">Run the Rust agent on the target host pointing at the Axum backend:</p>
            <pre class="mt-3 overflow-x-auto rounded-xl border border-slate-800 bg-slate-950 p-3 text-xs text-emerald-300">cargo run -p monitoring-agent -- --server-url {{ $axumUrl }} --token {{ session('new_agent_token') }} --interval 5</pre>
        </div>
    @else
        <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-4">
            <div class="flex flex-wrap items-center justify-between gap-2 text-xs text-slate-400">
                <span>Token prefix: <code class="text-slate-200">{{ $server->token_prefix }}...</code></span>
                <span>CLI: <code class="text-emerald-400">cargo run -p monitoring-agent -- --server-url {{ $axumUrl }} --token &lt;TOKEN&gt;</code></span>
            </div>
        </div>
    @endif

    <!-- Navigation Tabs -->
    <div class="flex gap-2 border-b border-slate-800 pb-3 text-xs font-medium">
        <button type="button" data-tab="metrics" class="tab-btn rounded-lg bg-emerald-500/15 px-3.5 py-2 text-emerald-300">System Monitoring</button>
        <button type="button" data-tab="containers" class="tab-btn rounded-lg bg-slate-900 px-3.5 py-2 text-slate-400 hover:text-white">Containers &amp; Logs</button>
        @if (auth()->user()->isOperatorOrAbove())
            <button type="button" data-tab="terminal" class="tab-btn rounded-lg bg-slate-900 px-3.5 py-2 text-slate-400 hover:text-white">Web Terminal (xterm.js)</button>
        @endif
    </div>

    <!-- Tab 1: System Monitoring -->
    <div id="tab-metrics" class="tab-panel space-y-6">
        <div class="grid grid-cols-2 gap-4 lg:grid-cols-4">
            <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-4">
                <div class="text-xs text-slate-400">CPU Usage</div>
                <div id="m-cpu" class="mt-1 text-2xl font-bold text-sky-400">0%</div>
                <div id="m-load" class="mt-1 text-[11px] text-slate-500">Load avg: -</div>
            </div>
            <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-4">
                <div class="text-xs text-slate-400">Memory</div>
                <div id="m-mem" class="mt-1 text-2xl font-bold text-violet-400">0%</div>
                <div id="m-mem-bytes" class="mt-1 text-[11px] text-slate-500">-</div>
            </div>
            <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-4">
                <div class="text-xs text-slate-400">Network Throughput</div>
                <div id="m-net" class="mt-1 text-lg font-bold text-emerald-400">↓ 0 / ↑ 0</div>
                <div id="m-uptime" class="mt-1 text-[11px] text-slate-500">Uptime: -</div>
            </div>
            <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-4">
                <div class="text-xs text-slate-400">Last Heartbeat</div>
                <div id="m-seen" class="mt-1 text-lg font-bold text-white">-</div>
                <div class="mt-1 text-[11px] text-slate-500">Axum WS + 3s sync</div>
            </div>
        </div>

        <div class="grid gap-6 lg:grid-cols-2">
            <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
                <h2 class="mb-3 text-sm font-semibold text-white">CPU &amp; Memory History (%)</h2>
                <svg id="chart-cpu-mem" viewBox="0 0 600 180" class="h-44 w-full"></svg>
            </div>
            <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
                <h2 class="mb-3 text-sm font-semibold text-white">Disk Partitions</h2>
                <div id="disks-list" class="space-y-3 text-xs"></div>
            </div>
        </div>

        <div class="grid gap-6 lg:grid-cols-3">
            <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
                <h2 class="mb-3 text-sm font-semibold text-white">Top Processes</h2>
                <div class="overflow-x-auto">
                    <table class="w-full text-left text-xs">
                        <thead class="border-b border-slate-800 text-slate-400">
                            <tr><th class="pb-2">PID</th><th class="pb-2">Name</th><th class="pb-2 text-right">CPU</th><th class="pb-2 text-right">RAM</th></tr>
                        </thead>
                        <tbody id="processes-body" class="divide-y divide-slate-800/60"></tbody>
                    </table>
                </div>
            </div>
            <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
                <h2 class="mb-3 text-sm font-semibold text-white">System Services</h2>
                <div id="services-list" class="space-y-2 text-xs"></div>
            </div>
            <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
                <h2 class="mb-3 text-sm font-semibold text-white">Recent Alerts</h2>
                <div id="srv-alerts" class="space-y-2.5 text-xs"></div>
            </div>
        </div>
    </div>

    <!-- Tab 2: Containers & Logs -->
    <div id="tab-containers" class="tab-panel hidden space-y-6">
        <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
            <div class="mb-4 flex items-center justify-between">
                <div>
                    <h2 class="text-sm font-semibold text-white">Docker &amp; Podman Containers</h2>
                    <p id="container-runtime-note" class="text-xs text-slate-400">Querying Rust Axum / Agent runtime...</p>
                </div>
                <button type="button" id="refresh-containers-btn" class="rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-xs text-slate-300 hover:bg-slate-800">Refresh</button>
            </div>
            <div class="overflow-x-auto">
                <table class="w-full text-left text-xs">
                    <thead class="border-b border-slate-800 text-slate-400">
                        <tr>
                            <th class="pb-2">Name / ID</th>
                            <th class="pb-2">Runtime</th>
                            <th class="pb-2">Image</th>
                            <th class="pb-2">State</th>
                            <th class="pb-2">Ports</th>
                            <th class="pb-2 text-right">Actions</th>
                        </tr>
                    </thead>
                    <tbody id="containers-body" class="divide-y divide-slate-800/60"></tbody>
                </table>
            </div>
        </div>

        <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
            <div class="mb-3 flex flex-wrap items-center justify-between gap-3">
                <h3 class="text-sm font-semibold text-white">Live Container Logs <span id="logs-target" class="text-emerald-400"></span></h3>
                <div class="flex items-center gap-2">
                    <input id="log-search-input" type="text" placeholder="Filter logs (e.g. error, warn)..."
                        class="rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-xs text-white focus:border-emerald-500 focus:outline-none">
                </div>
            </div>
            <pre id="container-logs-output" class="h-72 overflow-y-auto rounded-xl border border-slate-800 bg-slate-950 p-4 font-mono text-xs text-slate-300">Select a container and click "Logs" to stream real-time output over WebSocket.</pre>
        </div>
    </div>

    @if (auth()->user()->isOperatorOrAbove())
    <!-- Tab 3: Web Terminal -->
    <div id="tab-terminal" class="tab-panel hidden space-y-4">
        <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
            <div class="mb-3 flex items-center justify-between">
                <div>
                    <h2 class="text-sm font-semibold text-white">Interactive Server Terminal</h2>
                    <p class="text-xs text-slate-400">Powered by xterm.js + Rust Axum WebSocket RPC</p>
                </div>
                <button type="button" id="connect-terminal-btn" class="rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400">Connect / Reconnect</button>
            </div>
            <div id="xterm-container" class="h-96 w-full overflow-hidden rounded-xl border border-slate-800 bg-slate-950 p-2"></div>
        </div>
    </div>
    @endif
</div>
@endsection

@push('scripts')
<script>
(() => {
    const initial = @json($initialDetail);
    const serverId = {{ $server->id }};
    const axumUrl = @json(rtrim($axumUrl, '/'));
    const axumWsUrl = @json(rtrim($axumWsUrl, '/'));
    const axumToken = @json($axumToken);
    const canOperate = @json(auth()->user()->isOperatorOrAbove());

    let terminalMounted = null;
    let logsWs = null;
    let activeLogContainer = null;

    const escapeHtml = (val) => String(val ?? '').replace(/[&<>"']/g, (c) => ({
        '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
    }[c]));

    const formatBytes = (bytes) => {
        if (!bytes) return '0 B';
        const units = ['B', 'KB', 'MB', 'GB', 'TB'];
        const idx = Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)));
        return `${(bytes / Math.pow(1024, idx)).toFixed(idx === 0 ? 0 : 1)} ${units[idx]}`;
    };

    const formatDuration = (secs) => {
        if (!secs) return '-';
        const d = Math.floor(secs / 86400);
        const h = Math.floor((secs % 86400) / 3600);
        const m = Math.floor((secs % 3600) / 60);
        return d > 0 ? `${d}d ${h}h ${m}m` : `${h}h ${m}m`;
    };

    // Tab switching
    document.querySelectorAll('.tab-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
            const tab = btn.dataset.tab;
            document.querySelectorAll('.tab-btn').forEach((b) => {
                b.className = b === btn
                    ? 'tab-btn rounded-lg bg-emerald-500/15 px-3.5 py-2 text-emerald-300'
                    : 'tab-btn rounded-lg bg-slate-900 px-3.5 py-2 text-slate-400 hover:text-white';
            });
            document.querySelectorAll('.tab-panel').forEach((p) => p.classList.add('hidden'));
            document.getElementById(`tab-${tab}`).classList.remove('hidden');

            if (tab === 'containers') loadContainers();
            if (tab === 'terminal' && !terminalMounted) mountTerminal();
        });
    });

    function mountTerminal() {
        const el = document.getElementById('xterm-container');
        if (!el || !window.PulseTerminal) return;
        if (terminalMounted?.ws) terminalMounted.ws.close();
        el.innerHTML = '';
        terminalMounted = window.PulseTerminal.mount(el, `${axumWsUrl}/ws/terminal/${serverId}?token=${encodeURIComponent(axumToken)}`);
    }

    document.getElementById('connect-terminal-btn')?.addEventListener('click', mountTerminal);

    async function loadContainers() {
        const note = document.getElementById('container-runtime-note');
        const body = document.getElementById('containers-body');
        try {
            const res = await fetch(`${axumUrl}/api/v1/servers/${serverId}/containers`, {
                headers: { 'Authorization': `Bearer ${axumToken}` }
            });
            if (!res.ok) throw new Error(`HTTP ${res.status}`);
            const data = await res.json();
            note.textContent = data.agent_ws_connected
                ? 'Connected via Agent WebSocket RPC'
                : 'Showing reported snapshot / local Docker & Podman daemon';

            const list = data.containers || [];
            if (!list.length) {
                body.innerHTML = '<tr><td colspan="6" class="py-6 text-center text-slate-500">No Docker/Podman containers discovered on this host.</td></tr>';
                return;
            }

            body.innerHTML = list.map((c) => `
                <tr>
                    <td class="py-2.5"><div class="font-medium text-white">${escapeHtml(c.name)}</div><div class="text-[10px] text-slate-500">${escapeHtml(c.id)}</div></td>
                    <td class="py-2.5 uppercase text-slate-300">${escapeHtml(c.runtime)}</td>
                    <td class="py-2.5 text-slate-300">${escapeHtml(c.image)}</td>
                    <td class="py-2.5"><span class="rounded px-2 py-0.5 text-[10px] uppercase ${c.state === 'running' ? 'bg-emerald-500/15 text-emerald-300' : 'bg-slate-800 text-slate-400'}">${escapeHtml(c.state)}</span></td>
                    <td class="py-2.5 text-slate-400">${escapeHtml((c.ports || []).join(', ') || '-')}</td>
                    <td class="py-2.5 text-right space-x-1">
                        <button type="button" data-log="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="log-btn rounded bg-slate-800 px-2 py-1 text-[11px] text-sky-300 hover:bg-slate-700">Logs</button>
                        ${canOperate ? `
                            <button type="button" data-act="start" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="c-act rounded bg-emerald-500/15 px-2 py-1 text-[11px] text-emerald-300 hover:bg-emerald-500/25">Start</button>
                            <button type="button" data-act="stop" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="c-act rounded bg-rose-500/15 px-2 py-1 text-[11px] text-rose-300 hover:bg-rose-500/25">Stop</button>
                            <button type="button" data-act="restart" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="c-act rounded bg-amber-500/15 px-2 py-1 text-[11px] text-amber-300 hover:bg-amber-500/25">Restart</button>
                        ` : ''}
                    </td>
                </tr>
            `).join('');

            body.querySelectorAll('.c-act').forEach((btn) => {
                btn.addEventListener('click', async () => {
                    const r = await fetch(`${axumUrl}/api/v1/servers/${serverId}/containers/${btn.dataset.cid}/${btn.dataset.act}?runtime=${encodeURIComponent(btn.dataset.rt)}`, {
                        method: 'POST',
                        headers: { 'Authorization': `Bearer ${axumToken}` }
                    });
                    const out = await r.json();
                    note.textContent = out.message || (out.ok ? 'Action completed' : 'Action failed');
                    loadContainers();
                });
            });

            body.querySelectorAll('.log-btn').forEach((btn) => {
                btn.addEventListener('click', () => streamLogs(btn.dataset.rt, btn.dataset.log));
            });
        } catch (err) {
            note.textContent = `Rust Axum backend unavailable at ${axumUrl} (start pulsenode-backend to manage containers live).`;
        }
    }

    function streamLogs(runtime, cid) {
        activeLogContainer = { runtime, cid };
        const q = document.getElementById('log-search-input').value.trim();
        document.getElementById('logs-target').textContent = `(${runtime}:${cid})`;
        const outEl = document.getElementById('container-logs-output');
        if (logsWs) logsWs.close();

        const url = `${axumWsUrl}/ws/containers/${serverId}/${encodeURIComponent(cid)}/logs?token=${encodeURIComponent(axumToken)}&runtime=${encodeURIComponent(runtime)}&q=${encodeURIComponent(q)}`;
        logsWs = new WebSocket(url);
        logsWs.onmessage = (evt) => {
            try {
                const payload = JSON.parse(evt.data);
                outEl.textContent = (payload.lines || []).join('\n') || '(no matching log lines)';
                outEl.scrollTop = outEl.scrollHeight;
            } catch (_) {}
        };
    }

    document.getElementById('refresh-containers-btn')?.addEventListener('click', loadContainers);
    document.getElementById('log-search-input')?.addEventListener('input', () => {
        if (activeLogContainer) streamLogs(activeLogContainer.runtime, activeLogContainer.cid);
    });

    function renderSvgChart(history) {
        const svg = document.getElementById('chart-cpu-mem');
        const W = 600, H = 180, pad = 12;
        if (!history.length) {
            svg.innerHTML = `<text x="300" y="95" text-anchor="middle" fill="#64748b" font-size="13">Waiting for telemetry snapshots...</text>`;
            return;
        }
        const gridLines = [0, 25, 50, 75, 100].map((pct) => {
            const y = H - pad - ((pct / 100) * (H - pad * 2));
            return `<line x1="${pad}" y1="${y}" x2="${W - pad}" y2="${y}" stroke="#1e293b" stroke-width="1" />`;
        }).join('');
        const toPoints = (key) => history.map((pt, i) => {
            const x = history.length === 1 ? W / 2 : pad + (i / (history.length - 1)) * (W - pad * 2);
            const v = Math.max(0, Math.min(100, Number(pt[key] || 0)));
            const y = H - pad - ((v / 100) * (H - pad * 2));
            return `${x.toFixed(1)},${y.toFixed(1)}`;
        }).join(' ');
        svg.innerHTML = `${gridLines}<polyline fill="none" stroke="#38bdf8" stroke-width="2.5" points="${toPoints('cpu_percent')}" /><polyline fill="none" stroke="#a78bfa" stroke-width="2.5" points="${toPoints('memory_percent')}" />`;
    }

    function render(data) {
        const s = data.server;
        const m = s.latest_metrics || {};

        document.getElementById('srv-status-badge').textContent = s.status;
        document.getElementById('srv-meta').textContent = [
            s.hostname || 'pending host', s.ip_address || 'no ip',
            [s.os_name, s.os_version].filter(Boolean).join(' '), s.arch,
            s.cpu_cores ? `${s.cpu_cores} cores` : null,
        ].filter(Boolean).join(' • ');

        document.getElementById('m-cpu').textContent = `${Number(m.cpu_percent || 0).toFixed(1)}%`;
        const load = m.load_avg;
        document.getElementById('m-load').textContent = load ? `Load: ${load.one.toFixed(2)}, ${load.five.toFixed(2)}, ${load.fifteen.toFixed(2)}` : 'Load: n/a';

        document.getElementById('m-mem').textContent = `${Number(m.memory_percent || 0).toFixed(1)}%`;
        document.getElementById('m-mem-bytes').textContent = m.memory_total_bytes ? `${formatBytes(m.memory_used_bytes)} / ${formatBytes(m.memory_total_bytes)}` : '-';

        document.getElementById('m-net').textContent = `↓ ${formatBytes(m.net_rx_bps || 0)}/s • ↑ ${formatBytes(m.net_tx_bps || 0)}/s`;
        document.getElementById('m-uptime').textContent = `Uptime: ${formatDuration(s.uptime_seconds)}`;
        document.getElementById('m-seen').textContent = s.last_seen_human;

        renderSvgChart(data.history || []);

        const disks = m.disks || [];
        document.getElementById('disks-list').innerHTML = disks.length
            ? disks.map((d) => {
                const pct = Math.max(0, Math.min(100, Number(d.usage_percent || 0)));
                return `<div>
                    <div class="mb-1 flex justify-between">
                        <span class="font-medium text-slate-200">${escapeHtml(d.mount_point)} <span class="text-slate-500">(${escapeHtml(d.file_system)})</span></span>
                        <span class="text-slate-400">${formatBytes(d.used_bytes)} / ${formatBytes(d.total_bytes)} (${pct.toFixed(1)}%)</span>
                    </div>
                    <div class="h-1.5 overflow-hidden rounded-full bg-slate-800"><div class="h-full rounded-full ${pct > 90 ? 'bg-rose-400' : 'bg-emerald-400'}" style="width: ${pct}%"></div></div>
                </div>`;
            }).join('')
            : '<p class="text-slate-500">No disk telemetry received yet.</p>';

        const procs = m.top_processes || [];
        document.getElementById('processes-body').innerHTML = procs.length
            ? procs.map((p) => `<tr><td class="py-1.5 text-slate-400">${escapeHtml(p.pid)}</td><td class="py-1.5 font-medium text-slate-200">${escapeHtml(p.name)}</td><td class="py-1.5 text-right text-sky-400">${Number(p.cpu_percent || 0).toFixed(1)}%</td><td class="py-1.5 text-right text-slate-300">${formatBytes(p.memory_bytes)}</td></tr>`).join('')
            : '<tr><td colspan="4" class="py-4 text-center text-slate-500">Waiting for process snapshot...</td></tr>';

        const services = m.services || [];
        document.getElementById('services-list').innerHTML = services.length
            ? services.map((sv) => `<div class="flex items-center justify-between rounded-lg bg-slate-950/60 px-3 py-2"><span class="truncate font-medium text-slate-200">${escapeHtml(sv.name)}</span><span class="rounded px-1.5 py-0.5 text-[10px] uppercase ${sv.status === 'running' ? 'bg-emerald-500/15 text-emerald-300' : 'bg-slate-800 text-slate-400'}">${escapeHtml(sv.status)}</span></div>`).join('')
            : '<p class="text-slate-500">No service telemetry reported yet.</p>';

        const alerts = data.alerts || [];
        document.getElementById('srv-alerts').innerHTML = alerts.length
            ? alerts.map((a) => `<div class="rounded-xl border ${a.resolved_at ? 'border-slate-800 bg-slate-950/50 text-slate-500' : 'border-amber-500/30 bg-amber-500/10 text-amber-200'} p-3"><div class="flex justify-between font-medium"><span class="uppercase">${escapeHtml(a.metric_type)} • ${escapeHtml(a.severity)}</span><span>${a.resolved_at ? 'Resolved' : 'Active'}</span></div><p class="mt-1">${escapeHtml(a.message)}</p></div>`).join('')
            : '<p class="text-slate-500">No alerts recorded.</p>';
    }

    async function refresh() {
        try {
            const res = await fetch('{{ route('servers.metrics', $server) }}', { headers: { 'Accept': 'application/json' } });
            if (res.ok) render(await res.json());
        } catch (err) {}
    }

    render(initial);
    setInterval(refresh, 3000);
})();
</script>
@endpush
