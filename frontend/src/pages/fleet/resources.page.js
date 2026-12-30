import { escapeHtml, formatBytes } from '../../core/format.js';
import { FleetService } from '../../services/fleet.service.js';
import { WsService } from '../../services/ws.service.js';

export function renderResourcesPage(root) {
    let ws = null;
    let reconnectTimer = null;
    let destroyed = false;
    let nodesState = [];

    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Resources</h1>
                <p id="res-sub" class="mt-1 font-mono text-xs text-slate-400">streaming live GPU, CPU, RAM &amp; storage metrics...</p>
            </div>
            <div class="inline-flex items-center gap-2 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-3 py-1 font-mono text-[11px] text-emerald-400">
                <span class="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                <span>WS Live · 1s</span>
            </div>
        </div>

        <div class="grid grid-cols-2 gap-3 lg:grid-cols-5">
            <div class="rounded-lg border border-dashed border-fuchsia-500/30 bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Peak GPU</div><div id="r-gpu" class="mt-1.5 font-mono text-2xl font-semibold text-fuchsia-400 tabular-nums">0%</div><div id="r-gpu-sub" class="mt-1 font-mono text-[11px] text-slate-500">-</div></div>
            <div class="rounded-lg border border-dashed border-cyan-500/30 bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Avg CPU</div><div id="r-cpu" class="mt-1.5 font-mono text-2xl font-semibold text-cyan-400 tabular-nums">0%</div><div id="r-cores" class="mt-1 font-mono text-[11px] text-slate-500">0 cores</div></div>
            <div class="rounded-lg border border-dashed border-violet-500/30 bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Avg RAM</div><div id="r-mem" class="mt-1.5 font-mono text-2xl font-semibold text-emerald-400 tabular-nums">0%</div><div id="r-mem-total" class="mt-1 font-mono text-[11px] text-slate-500">-</div></div>
            <div class="rounded-lg border border-dashed border-amber-500/30 bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Peak Storage</div><div id="r-disk" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0%</div><div class="mt-1 font-mono text-[11px] text-slate-500">total storage used</div></div>
            <div class="rounded-lg border border-dashed border-emerald-500/30 bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Online Nodes</div><div id="r-online" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">reporting live</div></div>
        </div>

        <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
            <div class="border-b border-[#162035] bg-[#0b1222] px-4 py-3 font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">Compute, GPU &amp; Storage Matrix</div>
            <table class="w-full text-left text-xs">
                <thead class="border-b border-[#162035] font-mono text-[10px] uppercase tracking-widest text-slate-500">
                    <tr><th class="px-4 py-3">Host</th><th class="px-4 py-3">Load Avg</th><th class="px-4 py-3">GPU</th><th class="px-4 py-3">CPU</th><th class="px-4 py-3">RAM / Memory</th><th class="px-4 py-3">Storage</th><th class="px-4 py-3">Top Process</th><th class="px-4 py-3 text-right">Inspect</th></tr>
                </thead>
                <tbody id="r-body" class="divide-y divide-[#131d31]"></tbody>
            </table>
        </div>
    </div>`;

    function drawTable() {
        const body = root.querySelector('#r-body');
        if (!nodesState.length) {
            body.innerHTML = `<tr><td colspan="8" class="px-4 py-12 text-center font-mono text-xs text-slate-500">No resource telemetry reported yet.</td></tr>`;
            return;
        }
        const maxGpu = Math.max(0, ...nodesState.map((n) => Number(n.gpu_percent || 0)));
        const firstGpu = nodesState.find((n) => n.gpus && n.gpus.length)?.gpus[0];
        root.querySelector('#r-gpu').textContent = firstGpu ? `${maxGpu.toFixed(0)}%` : 'N/A';
        root.querySelector('#r-gpu-sub').textContent = firstGpu ? `${firstGpu.name}${firstGpu.temperature_c != null ? ' · ' + firstGpu.temperature_c + '°C' : ''}` : 'no GPU';

        body.innerHTML = nodesState.map((n) => {
            const g0 = (n.gpus && n.gpus[0]) || null;
            const gpuTxt = g0 ? `${Number(g0.usage_percent || 0).toFixed(0)}%${g0.temperature_c != null ? ' · ' + g0.temperature_c + '°C' : ''}` : '-';
            const memTxt = n.memory_total_bytes
                ? `${Number(n.memory_percent || 0).toFixed(1)}% (${formatBytes(n.memory_used_bytes)}/${formatBytes(n.memory_total_bytes)})`
                : `${Number(n.memory_percent || 0).toFixed(1)}%`;
            return `<tr class="hover:bg-[#0f182c]/70">
                <td class="px-4 py-3"><div class="font-medium text-white">${escapeHtml(n.name)}</div><div class="font-mono text-[11px] text-slate-500">${escapeHtml(n.hostname || 'pending')}</div></td>
                <td class="px-4 py-3 font-mono text-[11px] text-slate-400 tabular-nums">${escapeHtml(n.load_avg || '-')}</td>
                <td class="px-4 py-3 font-mono text-[11px] text-fuchsia-400 tabular-nums">${escapeHtml(gpuTxt)}</td>
                <td class="px-4 py-3 font-mono text-[11px] text-cyan-400 tabular-nums">${Number(n.cpu_percent || 0).toFixed(1)}%</td>
                <td class="px-4 py-3 font-mono text-[11px] text-emerald-400 tabular-nums">${escapeHtml(memTxt)}</td>
                <td class="px-4 py-3 font-mono text-[11px] text-amber-300 tabular-nums">${Number(n.disk_percent || 0).toFixed(1)}%</td>
                <td class="px-4 py-3 font-mono text-[11px] text-slate-400">${escapeHtml(n.top_process || '-')}</td>
                <td class="px-4 py-3 text-right font-mono text-[11px]"><a href="/hosts/${n.id}" data-link class="rounded border border-[#1a2640] bg-[#0a101d] px-2.5 py-1 text-cyan-300 hover:bg-[#131f38]">Open</a></td>
            </tr>`;
        }).join('');
    }

    async function load() {
        try {
            const data = await FleetService.resources();
            nodesState = data.nodes || [];
            root.querySelector('#res-sub').textContent = `${nodesState.length} nodes · ${data.summary.total_cores} cores · live PostgreSQL + WebSocket`;
            root.querySelector('#r-cpu').textContent = `${data.summary.avg_cpu_percent}%`;
            root.querySelector('#r-cores').textContent = `${data.summary.total_cores} logical cores`;
            root.querySelector('#r-mem').textContent = `${data.summary.avg_memory_percent}%`;
            root.querySelector('#r-mem-total').textContent = formatBytes(data.summary.total_memory_bytes);
            root.querySelector('#r-disk').textContent = `${data.summary.peak_disk_percent}%`;
            root.querySelector('#r-online').textContent = data.summary.online_servers;
            drawTable();
        } catch {}
    }

    function connectWs() {
        if (destroyed) return;
        try {
            ws = WsService.connectTelemetry((evt) => {
                try {
                    const msg = JSON.parse(evt.data);
                    if (msg.type === 'telemetry') {
                        const idx = nodesState.findIndex((n) => n.id === msg.server_id);
                        const gpus = msg.gpus || [];
                        const gpuPct = gpus[0] ? Number(gpus[0].usage_percent || 0) : 0;
                        if (idx >= 0) {
                            nodesState[idx] = {
                                ...nodesState[idx],
                                hostname: msg.hostname || nodesState[idx].hostname,
                                cpu_percent: msg.cpu_percent,
                                gpu_percent: gpuPct,
                                gpus,
                                memory_percent: msg.memory_percent,
                                memory_used_bytes: msg.memory_used_bytes,
                                memory_total_bytes: msg.memory_total_bytes,
                                disk_percent: msg.disk_percent,
                            };
                            root.querySelector('#r-cpu').textContent = `${Number(msg.cpu_percent || 0).toFixed(1)}%`;
                            root.querySelector('#r-mem').textContent = `${Number(msg.memory_percent || 0).toFixed(1)}%`;
                            root.querySelector('#r-disk').textContent = `${Number(msg.disk_percent || 0).toFixed(1)}%`;
                            drawTable();
                        }
                    }
                } catch {}
            });
            ws.onclose = () => { if (!destroyed) reconnectTimer = setTimeout(connectWs, 1500); };
        } catch {}
    }

    load();
    connectWs();
    const timer = setInterval(load, 15000);
    return () => {
        destroyed = true;
        if (ws) ws.close();
        if (reconnectTimer) clearTimeout(reconnectTimer);
        clearInterval(timer);
    };
}
