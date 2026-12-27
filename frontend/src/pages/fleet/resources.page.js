import { escapeHtml, formatBytes } from '../../core/format.js';
import { FleetService } from '../../services/fleet.service.js';

export function renderResourcesPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Resources</h1>
                <p id="res-sub" class="mt-1 font-mono text-xs text-slate-400">loading compute &amp; storage metrics...</p>
            </div>
            <div class="inline-flex items-center gap-2 rounded-full border border-[#1a253c] bg-[#0a101d] px-3 py-1 font-mono text-[11px] text-slate-400">
                <span class="h-1.5 w-1.5 rounded-full bg-emerald-400"></span>
                <span>metrics · aggregated</span>
            </div>
        </div>

        <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Avg CPU</div><div id="r-cpu" class="mt-1.5 font-mono text-2xl font-semibold text-cyan-400 tabular-nums">0%</div><div id="r-cores" class="mt-1 font-mono text-[11px] text-slate-500">0 cores</div></div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Avg Memory</div><div id="r-mem" class="mt-1.5 font-mono text-2xl font-semibold text-emerald-400 tabular-nums">0%</div><div id="r-mem-total" class="mt-1 font-mono text-[11px] text-slate-500">-</div></div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Peak Disk</div><div id="r-disk" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0%</div><div class="mt-1 font-mono text-[11px] text-slate-500">highest partition</div></div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Online Nodes</div><div id="r-online" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">reporting live</div></div>
        </div>

        <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
            <div class="border-b border-[#162035] bg-[#0b1222] px-4 py-3 font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">Compute &amp; Storage Matrix</div>
            <table class="w-full text-left text-xs">
                <thead class="border-b border-[#162035] font-mono text-[10px] uppercase tracking-widest text-slate-500">
                    <tr><th class="px-4 py-3">Host</th><th class="px-4 py-3">Load Avg</th><th class="px-4 py-3">CPU</th><th class="px-4 py-3">Memory</th><th class="px-4 py-3">Disk</th><th class="px-4 py-3">Top Process</th><th class="px-4 py-3 text-right">Inspect</th></tr>
                </thead>
                <tbody id="r-body" class="divide-y divide-[#131d31]"></tbody>
            </table>
        </div>
    </div>`;

    async function load() {
        try {
            const data = await FleetService.resources();
            root.querySelector('#res-sub').textContent = `${data.nodes.length} nodes · ${data.summary.total_cores} cores · live hardware metrics`;
            root.querySelector('#r-cpu').textContent = `${data.summary.avg_cpu_percent}%`;
            root.querySelector('#r-cores').textContent = `${data.summary.total_cores} logical cores`;
            root.querySelector('#r-mem').textContent = `${data.summary.avg_memory_percent}%`;
            root.querySelector('#r-mem-total').textContent = formatBytes(data.summary.total_memory_bytes);
            root.querySelector('#r-disk').textContent = `${data.summary.peak_disk_percent}%`;
            root.querySelector('#r-online').textContent = data.summary.online_servers;

            root.querySelector('#r-body').innerHTML = data.nodes.length
                ? data.nodes.map((n) => `
                    <tr class="hover:bg-[#0f182c]/70">
                        <td class="px-4 py-3"><div class="font-medium text-white">${escapeHtml(n.name)}</div><div class="font-mono text-[11px] text-slate-500">${escapeHtml(n.hostname || 'pending')}</div></td>
                        <td class="px-4 py-3 font-mono text-[11px] text-slate-400 tabular-nums">${escapeHtml(n.load_avg || '-')}</td>
                        <td class="px-4 py-3 font-mono text-[11px] text-cyan-400 tabular-nums">${Number(n.cpu_percent || 0).toFixed(1)}%</td>
                        <td class="px-4 py-3 font-mono text-[11px] text-emerald-400 tabular-nums">${Number(n.memory_percent || 0).toFixed(1)}%</td>
                        <td class="px-4 py-3 font-mono text-[11px] text-slate-300 tabular-nums">${Number(n.disk_percent || 0).toFixed(1)}%</td>
                        <td class="px-4 py-3 font-mono text-[11px] text-slate-400">${escapeHtml(n.top_process || '-')}</td>
                        <td class="px-4 py-3 text-right font-mono text-[11px]"><a href="/hosts/${n.id}" data-link class="rounded border border-[#1a2640] bg-[#0a101d] px-2.5 py-1 text-cyan-300 hover:bg-[#131f38]">Open</a></td>
                    </tr>`).join('')
                : `<tr><td colspan="7" class="px-4 py-12 text-center font-mono text-xs text-slate-500">No resource telemetry reported yet.</td></tr>`;
        } catch {}
    }

    load();
    const timer = setInterval(load, 5000);
    return () => clearInterval(timer);
}
