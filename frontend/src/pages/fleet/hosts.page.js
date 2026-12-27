import { isAdmin, isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
import { FleetService } from '../../services/fleet.service.js';

export function renderHostsPage(root, { onAddHost }) {
    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Hosts</h1>
                <p id="h-sub" class="mt-1 font-mono text-xs text-slate-400">loading host inventory...</p>
            </div>
            ${isAdmin() ? `<button type="button" id="h-add-btn" class="rounded-md border border-cyan-500/30 bg-cyan-500/15 px-3 py-1.5 font-mono text-xs font-medium text-cyan-300 hover:bg-cyan-500/25">+ Register Host</button>` : ''}
        </div>

        <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Hosts</div><div id="h-total" class="mt-1.5 font-mono text-2xl font-semibold text-white">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">registered nodes</div></div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Online</div><div id="h-online" class="mt-1.5 font-mono text-2xl font-semibold text-emerald-400">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">heartbeat &lt; 30s</div></div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Warning</div><div id="h-warn" class="mt-1.5 font-mono text-2xl font-semibold text-amber-400">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">threshold alerts</div></div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Offline</div><div id="h-off" class="mt-1.5 font-mono text-2xl font-semibold text-slate-300">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">disconnected</div></div>
        </div>

        <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
            <table class="w-full text-left text-xs">
                <thead class="border-b border-[#162035] bg-[#0b1222] font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">
                    <tr><th class="px-4 py-3">Host · Name</th><th class="px-4 py-3">State</th><th class="px-4 py-3">OS · Arch</th><th class="px-4 py-3">IP Address</th><th class="px-4 py-3">CPU</th><th class="px-4 py-3">Last Seen</th><th class="px-4 py-3 text-right">Actions</th></tr>
                </thead>
                <tbody id="h-body" class="divide-y divide-[#131d31]"></tbody>
            </table>
        </div>
    </div>`;

    root.querySelector('#h-add-btn')?.addEventListener('click', () => onAddHost?.(load));

    async function load() {
        try {
            const data = await FleetService.overview();
            root.querySelector('#h-sub').textContent = `${data.summary.total_servers} hosts · ${data.summary.online_servers} online`;
            root.querySelector('#h-total').textContent = data.summary.total_servers;
            root.querySelector('#h-online').textContent = data.summary.online_servers;
            root.querySelector('#h-warn').textContent = data.summary.warning_servers;
            root.querySelector('#h-off').textContent = data.summary.offline_servers;

            root.querySelector('#h-body').innerHTML = data.servers.length
                ? data.servers.map((s) => {
                    const dot = s.status === 'online' ? 'bg-emerald-400' : (s.status === 'warning' ? 'bg-amber-400' : 'bg-slate-600');
                    const txt = s.status === 'online' ? 'text-emerald-400' : (s.status === 'warning' ? 'text-amber-400' : 'text-slate-400');
                    return `<tr class="hover:bg-[#0f182c]/70">
                        <td class="px-4 py-3"><a href="/hosts/${s.id}" data-link class="font-medium text-white hover:text-cyan-300">${escapeHtml(s.name)}</a><div class="font-mono text-[11px] text-cyan-400/80">${escapeHtml(s.hostname || 'pending agent')}</div></td>
                        <td class="px-4 py-3 font-mono text-[11px] ${txt}"><span class="inline-flex items-center gap-1.5"><span class="h-1.5 w-1.5 rounded-full ${dot}"></span>${escapeHtml(s.status)}</span></td>
                        <td class="px-4 py-3 font-mono text-[11px] text-slate-300">${escapeHtml(s.os)} ${s.arch ? '· ' + escapeHtml(s.arch) : ''}</td>
                        <td class="px-4 py-3 font-mono text-[11px] text-slate-400">${escapeHtml(s.ip_address || '-')}</td>
                        <td class="px-4 py-3 font-mono text-[11px] text-slate-300 tabular-nums">${Number(s.cpu_percent || 0).toFixed(1)}%</td>
                        <td class="px-4 py-3 font-mono text-[11px] text-slate-500">${escapeHtml(s.last_seen_human)}</td>
                        <td class="px-4 py-3 text-right font-mono text-[11px] space-x-1 whitespace-nowrap">
                            <a href="/hosts/${s.id}" data-link class="rounded border border-[#1a2640] bg-[#0a101d] px-2 py-1 text-cyan-300 hover:bg-[#131f38]">Inspect</a>
                            ${isOperatorOrAbove() ? `<a href="/terminal?host=${s.id}" data-link class="rounded border border-[#1a2640] bg-[#0a101d] px-2 py-1 text-emerald-300 hover:bg-[#131f38]">Terminal</a>` : ''}
                        </td>
                    </tr>`;
                }).join('')
                : `<tr><td colspan="7" class="px-4 py-12 text-center font-mono text-xs text-slate-500">No hosts registered.</td></tr>`;
        } catch {}
    }

    load();
    return () => {};
}
