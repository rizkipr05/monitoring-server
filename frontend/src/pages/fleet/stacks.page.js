import { isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
import { ROLE_ORDER, getRoleMeta, roleBadgeHtml } from '../../core/service-roles.js';
import { ContainersService } from '../../services/containers.service.js';

export function renderStacksPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Stacks &amp; Projects</h1>
                <p id="st-sub" class="mt-1 font-mono text-xs text-slate-400">loading compose projects &amp; tier architecture...</p>
            </div>
            <button type="button" id="st-refresh" class="rounded-md border border-[#18233a] bg-[#0a101d] px-3 py-1.5 font-mono text-[11px] text-slate-300 hover:text-white">↻ Refresh</button>
        </div>

        <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Projects</div><div id="st-total" class="mt-1.5 font-mono text-2xl font-semibold text-white">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">discovered stacks</div></div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Healthy</div><div id="st-healthy" class="mt-1.5 font-mono text-2xl font-semibold text-emerald-400">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">all containers up</div></div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Degraded</div><div id="st-degraded" class="mt-1.5 font-mono text-2xl font-semibold text-amber-400">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">partial running</div></div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Services</div><div id="st-services" class="mt-1.5 font-mono text-2xl font-semibold text-cyan-400">0</div><div class="mt-1 font-mono text-[11px] text-slate-500">frontend · backend · db</div></div>
        </div>

        <div id="st-grid" class="grid gap-4 md:grid-cols-2"></div>
    </div>`;

    async function load() {
        try {
            const data = await ContainersService.stacks();
            const stacks = data.stacks || [];
            root.querySelector('#st-sub').textContent = `${stacks.length} project stacks · auto-separated by Frontend, Backend, Worker & Database`;
            root.querySelector('#st-total').textContent = stacks.length;
            root.querySelector('#st-healthy').textContent = stacks.filter((s) => s.running === s.total && s.total > 0).length;
            root.querySelector('#st-degraded').textContent = stacks.filter((s) => s.running < s.total).length;
            root.querySelector('#st-services').textContent = stacks.reduce((a, b) => a + b.total, 0);

            root.querySelector('#st-grid').innerHTML = stacks.length
                ? stacks.map((s) => {
                    const ok = s.running === s.total && s.total > 0;
                    const byRole = s.by_role || {};
                    const tierSummary = ROLE_ORDER
                        .filter((r) => (byRole[r] || 0) > 0)
                        .map((r) => {
                            const m = getRoleMeta(r);
                            return `<span class="rounded-full border px-2 py-0.5 font-mono text-[10px] ${m.pill}">${byRole[r]} ${m.label}</span>`;
                        }).join('');

                    const groupedRows = ROLE_ORDER.map((r) => {
                        const list = (s.containers || []).filter((c) => (c.role || 'backend') === r);
                        if (!list.length) return '';
                        return `<div class="rounded-lg border border-[#162035] bg-[#060a14] p-2.5 space-y-1.5">
                            <div class="flex items-center justify-between">${roleBadgeHtml(r)}<span class="font-mono text-[10px] text-slate-500">${list.length} unit</span></div>
                            ${list.map((c) => `
                                <div class="flex items-center justify-between text-xs pl-1">
                                    <div class="flex items-center gap-2 min-w-0">
                                        <span class="h-1.5 w-1.5 rounded-full ${c.state === 'running' ? 'bg-emerald-400' : 'bg-slate-600'}"></span>
                                        <span class="truncate font-mono text-[11px] text-slate-200">${escapeHtml(c.name)}</span>
                                    </div>
                                    <span class="shrink-0 font-mono text-[10px] text-slate-500">${escapeHtml(c.image)}</span>
                                </div>`).join('')}
                        </div>`;
                    }).join('');

                    return `<div class="rounded-xl border border-[#172238] bg-[#0a101d] p-4 space-y-3">
                        <div class="flex items-start justify-between gap-2 border-b border-[#162035] pb-3">
                            <div>
                                <div class="flex items-center gap-2">
                                    <h3 class="text-base font-semibold text-white">${escapeHtml(s.name)}</h3>
                                    <span class="font-mono text-[10px] ${ok ? 'text-emerald-400' : 'text-amber-400'}">● ${s.running}/${s.total}</span>
                                </div>
                                <div class="font-mono text-[11px] text-slate-500">${escapeHtml(s.host_name || 'fleet')}</div>
                            </div>
                            <div class="flex flex-wrap justify-end gap-1">${tierSummary}</div>
                        </div>
                        <div class="space-y-2">${groupedRows}</div>
                        <div class="flex justify-end gap-2 pt-1 font-mono text-[11px]">
                            <a href="/containers" data-link class="rounded border border-[#1a2640] bg-[#070c17] px-2.5 py-1 text-cyan-300 hover:bg-[#131f38]">Manage Tiers</a>
                            ${isOperatorOrAbove() ? `<a href="/terminal" data-link class="rounded border border-[#1a2640] bg-[#070c17] px-2.5 py-1 text-slate-300 hover:bg-[#131f38]">Shell</a>` : ''}
                        </div>
                    </div>`;
                }).join('')
                : `<div class="col-span-full rounded-xl border border-dashed border-[#172238] px-4 py-12 text-center font-mono text-xs text-slate-500">No stacks discovered yet.</div>`;
        } catch {}
    }

    root.querySelector('#st-refresh').addEventListener('click', load);
    load();
    return () => {};
}
