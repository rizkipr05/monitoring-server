import { isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
import { ContainersService } from '../../services/containers.service.js';

export function renderStacksPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Stacks</h1>
                <p id="st-sub" class="mt-1 font-mono text-xs text-slate-400">loading compose &amp; service stacks...</p>
            </div>
            <button type="button" id="st-refresh" class="rounded-md border border-[#18233a] bg-[#0a101d] px-3 py-1.5 font-mono text-[11px] text-slate-300 hover:text-white">↻ Refresh</button>
        </div>

        <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Stacks</div><div id="st-total" class="mt-1.5 font-mono text-2xl font-semibold text-white">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">discovered groups</div></div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Healthy</div><div id="st-healthy" class="mt-1.5 font-mono text-2xl font-semibold text-emerald-400">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">all running</div></div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Degraded</div><div id="st-degraded" class="mt-1.5 font-mono text-2xl font-semibold text-amber-400">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">partial</div></div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Services</div><div id="st-services" class="mt-1.5 font-mono text-2xl font-semibold text-cyan-400">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">container units</div></div>
        </div>

        <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
            <table class="w-full text-left text-xs">
                <thead class="border-b border-[#162035] bg-[#0b1222] font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">
                    <tr><th class="px-4 py-3">Stack Name</th><th class="px-4 py-3">State</th><th class="px-4 py-3">Containers</th><th class="px-4 py-3">Images</th><th class="px-4 py-3 text-right">Actions</th></tr>
                </thead>
                <tbody id="st-body" class="divide-y divide-[#131d31]"></tbody>
            </table>
        </div>
    </div>`;

    async function load() {
        try {
            const data = await ContainersService.stacks();
            const stacks = data.stacks || [];
            root.querySelector('#st-sub').textContent = `${stacks.length} stacks · grouped from container fleet`;
            root.querySelector('#st-total').textContent = stacks.length;
            root.querySelector('#st-healthy').textContent = stacks.filter((s) => s.running === s.total && s.total > 0).length;
            root.querySelector('#st-degraded').textContent = stacks.filter((s) => s.running < s.total).length;
            root.querySelector('#st-services').textContent = stacks.reduce((a, b) => a + b.total, 0);

            root.querySelector('#st-body').innerHTML = stacks.length
                ? stacks.map((s) => {
                    const ok = s.running === s.total && s.total > 0;
                    return `<tr class="hover:bg-[#0f182c]/70">
                        <td class="px-4 py-3"><div class="font-medium text-white">${escapeHtml(s.name)}</div><div class="font-mono text-[11px] text-slate-500">${escapeHtml(s.host_name || 'fleet')}</div></td>
                        <td class="px-4 py-3 font-mono text-[11px] ${ok ? 'text-emerald-400' : 'text-amber-400'}">● ${ok ? 'healthy' : 'partial'} (${s.running}/${s.total})</td>
                        <td class="px-4 py-3 font-mono text-[11px] text-slate-300">${s.containers.map((c) => escapeHtml(c.name)).join(', ')}</td>
                        <td class="px-4 py-3 font-mono text-[11px] text-cyan-400">${s.containers.slice(0, 2).map((c) => escapeHtml(c.image)).join(', ')}</td>
                        <td class="px-4 py-3 text-right font-mono text-[11px]">
                            <a href="/containers" data-link class="rounded border border-[#1a2640] bg-[#0a101d] px-2.5 py-1 text-cyan-300 hover:bg-[#131f38]">Inspect</a>
                            ${isOperatorOrAbove() ? `<a href="/terminal" data-link class="ml-1 rounded border border-[#1a2640] bg-[#0a101d] px-2.5 py-1 text-slate-300 hover:bg-[#131f38]">Shell</a>` : ''}
                        </td>
                    </tr>`;
                }).join('')
                : `<tr><td colspan="5" class="px-4 py-12 text-center font-mono text-xs text-slate-500">No stacks discovered yet.</td></tr>`;
        } catch {}
    }

    root.querySelector('#st-refresh').addEventListener('click', load);
    load();
    return () => {};
}
