import { escapeHtml } from '../../core/format.js';
import { roleBadgeHtml } from '../../core/service-roles.js';
import { NetworkService } from '../../services/network.service.js';

export function renderTopologyPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Topology</h1>
                <p id="top-sub" class="mt-1 font-mono text-xs text-slate-400">loading live host-to-container mesh...</p>
            </div>
            <button type="button" id="top-refresh" class="rounded-md border border-[#18233a] bg-[#0a101d] px-3 py-1.5 font-mono text-[11px] text-slate-300 hover:text-white">↻ Refresh</button>
        </div>
        <div id="top-grid" class="grid gap-5 lg:grid-cols-2"></div>
    </div>`;

    async function load() {
        try {
            const data = await NetworkService.topology();
            const nodes = data.nodes || [];
            root.querySelector('#top-sub').textContent = `${nodes.length} hosts · ${data.total_containers || 0} containers · ${data.total_ports || 0} exposed bindings`;
            root.querySelector('#top-grid').innerHTML = nodes.length
                ? nodes.map((n) => `
                    <div class="rounded-lg border border-[#172238] bg-[#090f1d] p-5">
                        <div class="flex items-center justify-between border-b border-[#162035] pb-3">
                            <div>
                                <a href="/hosts/${n.id}" data-link class="text-sm font-semibold text-white hover:text-cyan-300">${escapeHtml(n.name)}</a>
                                <div class="font-mono text-[11px] text-slate-500">${escapeHtml(n.hostname || 'pending')} · ${escapeHtml(n.ip_address || '127.0.0.1')}</div>
                            </div>
                            <span class="rounded-full border px-2.5 py-0.5 font-mono text-[10px] ${n.status === 'online' ? 'border-emerald-500/30 bg-emerald-500/10 text-emerald-400' : 'border-[#1a253c] bg-[#0a101d] text-slate-400'}">● ${escapeHtml(n.status)}</span>
                        </div>
                        <div class="mt-4 space-y-2">
                            ${(n.containers || []).length ? n.containers.map((c) => `
                                <div class="flex items-center justify-between rounded border border-[#162035] bg-[#060a14] px-3 py-2 text-xs">
                                    <div class="flex items-center gap-2 min-w-0">
                                        <span class="h-1.5 w-1.5 shrink-0 rounded-full ${c.state === 'running' ? 'bg-emerald-400' : 'bg-slate-600'}"></span>
                                        ${roleBadgeHtml(c.role)}
                                        <span class="truncate font-medium text-slate-200">${escapeHtml(c.name)}</span>
                                        <span class="font-mono text-[10px] text-cyan-400">${escapeHtml(c.image)}</span>
                                    </div>
                                    <div class="flex gap-1 font-mono text-[10px]">
                                        ${(c.ports || []).slice(0, 2).map((p) => `<span class="rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2 py-0.5 text-emerald-400">${escapeHtml(p)}</span>`).join('') || '<span class="text-slate-600">internal</span>'}
                                    </div>
                                </div>
                            `).join('') : '<div class="font-mono text-xs text-slate-500 py-3">No active container bindings on this host.</div>'}
                        </div>
                    </div>`).join('')
                : '<div class="col-span-full rounded-lg border border-dashed border-[#172238] p-10 text-center font-mono text-xs text-slate-500">No hosts registered.</div>';
        } catch {}
    }

    root.querySelector('#top-refresh').addEventListener('click', load);
    load();
    return () => {};
}
