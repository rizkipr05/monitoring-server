import { isAdmin, isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml, formatBps } from '../../core/format.js';
import { FleetService } from '../../services/fleet.service.js';
import { AutomationService } from '../../services/automation.service.js';
import { WsService } from '../../services/ws.service.js';

export function renderDashboardPage(root, { onAddHost }) {
    let latestData = null;
    let stateFilter = 'all';
    let ws = null;
    let timer = null;

    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Dashboard</h1>
                <p id="d-subtitle" class="mt-1 font-mono text-xs text-slate-400">loading fleet telemetry...</p>
            </div>
            <div class="flex flex-wrap items-center gap-2.5">
                <div class="inline-flex items-center gap-2 rounded-full border border-[#1a253c] bg-[#0a101d] px-3 py-1 font-mono text-[11px] text-slate-400">
                    <span class="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                    <span id="d-stream">rust axum · streaming</span>
                </div>
                ${isAdmin() ? `<button type="button" id="d-add-host-btn" class="rounded-md border border-cyan-500/30 bg-cyan-500/15 px-3 py-1.5 font-mono text-xs font-medium text-cyan-300 transition hover:bg-cyan-500/25">+ Register Host</button>` : ''}
            </div>
        </div>

        <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Nodes</div>
                <div id="kpi-total" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0</div>
                <div class="mt-1 font-mono text-[11px] text-slate-500"><span id="kpi-online">0</span> online</div>
            </div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Active Alerts</div>
                <div id="kpi-alerts" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0</div>
                <div id="kpi-alerts-sub" class="mt-1 font-mono text-[11px] text-slate-500">all clear</div>
            </div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Fleet Avg CPU</div>
                <div id="kpi-cpu" class="mt-1.5 font-mono text-2xl font-semibold text-cyan-400 tabular-nums">0%</div>
                <div class="mt-1 font-mono text-[11px] text-slate-500">across active nodes</div>
            </div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Fleet Avg Memory</div>
                <div id="kpi-mem" class="mt-1.5 font-mono text-2xl font-semibold text-emerald-400 tabular-nums">0%</div>
                <div class="mt-1 font-mono text-[11px] text-slate-500">resident utilization</div>
            </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-3">
            <div class="flex flex-wrap items-center gap-2.5">
                <div class="relative">
                    <svg class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-500" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
                    </svg>
                    <input id="d-search" type="text" placeholder="search name · host · ip · os..."
                        class="w-64 rounded-md border border-[#18233a] bg-[#080d19] py-1.5 pl-8 pr-3 font-mono text-xs text-slate-200 placeholder-slate-600 focus:border-cyan-500/50 focus:outline-none sm:w-72">
                </div>
                <div class="inline-flex rounded-md border border-[#18233a] bg-[#080d19] p-0.5 font-mono text-[11px]">
                    <button type="button" data-filter="all" class="d-filter-btn rounded px-2.5 py-1 bg-[#131f38] text-white">all <span id="d-cnt-all">0</span></button>
                    <button type="button" data-filter="online" class="d-filter-btn rounded px-2.5 py-1 text-slate-400 hover:text-slate-200">online <span id="d-cnt-on">0</span></button>
                    <button type="button" data-filter="offline" class="d-filter-btn rounded px-2.5 py-1 text-slate-400 hover:text-slate-200">offline <span id="d-cnt-off">0</span></button>
                </div>
                <label class="inline-flex cursor-pointer items-center gap-2 font-mono text-[11px] text-slate-400">
                    <input id="d-show-offline" type="checkbox" checked class="rounded border-[#243454] bg-[#080d19] text-cyan-500 focus:ring-0">
                    <span>show offline</span>
                </label>
            </div>
            <button type="button" id="d-refresh-btn" class="rounded-md border border-[#18233a] bg-[#0a101d] px-3 py-1.5 font-mono text-[11px] text-slate-300 hover:text-white">↻ Refresh</button>
        </div>

        <div class="grid gap-5 lg:grid-cols-12">
            <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d] lg:col-span-9">
                <div class="overflow-x-auto">
                    <table class="w-full text-left text-xs">
                        <thead class="border-b border-[#162035] bg-[#0b1222] font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">
                            <tr>
                                <th class="px-4 py-3">Node · Host</th>
                                <th class="px-4 py-3">State</th>
                                <th class="px-4 py-3">CPU</th>
                                <th class="px-4 py-3">Memory</th>
                                <th class="px-4 py-3">Disk</th>
                                <th class="px-4 py-3">Network</th>
                                <th class="px-4 py-3 text-right">Actions</th>
                            </tr>
                        </thead>
                        <tbody id="d-table-body" class="divide-y divide-[#131d31]"></tbody>
                    </table>
                </div>
            </div>

            <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d] lg:col-span-3">
                <div class="flex items-center justify-between border-b border-[#162035] bg-[#0b1222] px-4 py-3">
                    <span class="font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">Threshold Alerts</span>
                    <a href="/alerts" data-link class="font-mono text-[10px] text-cyan-400 hover:underline">all &rarr;</a>
                </div>
                <div id="d-alerts-list" class="divide-y divide-[#131d31]"></div>
            </div>
        </div>
    </div>`;

    root.querySelector('#d-add-host-btn')?.addEventListener('click', () => onAddHost?.(refresh));

    const miniBar = (val, color) => {
        const v = Math.max(0, Math.min(100, Number(val || 0)));
        return `<div class="flex items-center gap-2 font-mono text-[11px] tabular-nums">
            <div class="h-1.5 w-14 overflow-hidden rounded-full bg-[#152036]"><div class="h-full rounded-full ${color}" style="width:${v}%"></div></div>
            <span class="text-slate-300">${v.toFixed(0)}%</span>
        </div>`;
    };

    function draw(data) {
        latestData = data;
        root.querySelector('#kpi-total').textContent = data.summary.total_servers;
        root.querySelector('#kpi-online').textContent = data.summary.online_servers;
        root.querySelector('#kpi-alerts').textContent = data.summary.active_alerts;
        root.querySelector('#kpi-alerts-sub').textContent = data.summary.active_alerts === 0 ? 'all clear' : 'threshold breached';
        root.querySelector('#kpi-cpu').textContent = `${data.summary.avg_cpu_percent}%`;
        root.querySelector('#kpi-mem').textContent = `${data.summary.avg_memory_percent}%`;
        root.querySelector('#d-cnt-all').textContent = data.summary.total_servers;
        root.querySelector('#d-cnt-on').textContent = data.summary.online_servers;
        root.querySelector('#d-cnt-off').textContent = data.summary.offline_servers;
        root.querySelector('#d-subtitle').textContent = `${data.summary.total_servers} hosts · ${data.summary.online_servers} online · rust-axum`;
        root.querySelector('#d-stream').textContent = `synced ${new Date(data.generated_at).toLocaleTimeString([], { hour12: false })}`;

        const q = (root.querySelector('#d-search').value || '').trim().toLowerCase();
        const showOffline = root.querySelector('#d-show-offline').checked;
        const filtered = (data.servers || []).filter((s) => {
            if (!showOffline && s.status === 'offline') return false;
            if (stateFilter === 'online' && s.status === 'offline') return false;
            if (stateFilter === 'offline' && s.status !== 'offline') return false;
            if (q && !`${s.name} ${s.hostname || ''} ${s.ip_address || ''} ${s.os || ''}`.toLowerCase().includes(q)) return false;
            return true;
        });

        const tbody = root.querySelector('#d-table-body');
        tbody.innerHTML = filtered.length
            ? filtered.map((s) => {
                const dot = s.status === 'online' ? 'bg-emerald-400' : (s.status === 'warning' ? 'bg-amber-400' : 'bg-slate-600');
                const txt = s.status === 'online' ? 'text-emerald-400' : (s.status === 'warning' ? 'text-amber-400' : 'text-slate-400');
                return `<tr class="transition hover:bg-[#0f182c]/70">
                    <td class="px-4 py-3">
                        <a href="/hosts/${s.id}" data-link class="font-medium text-white hover:text-cyan-300">${escapeHtml(s.name)}</a>
                        <div class="mt-0.5 font-mono text-[11px] text-slate-500">
                            <span class="text-cyan-400/90">${escapeHtml(s.hostname || 'awaiting agent')}</span>
                            <span class="ml-1.5 text-slate-600">${escapeHtml(s.ip_address || s.os)}</span>
                        </div>
                    </td>
                    <td class="px-4 py-3 font-mono text-[11px]"><span class="inline-flex items-center gap-1.5 ${txt}"><span class="h-1.5 w-1.5 rounded-full ${dot}"></span>${escapeHtml(s.status)}</span></td>
                    <td class="px-4 py-3">${miniBar(s.cpu_percent, s.cpu_percent > 80 ? 'bg-amber-400' : 'bg-cyan-400')}</td>
                    <td class="px-4 py-3">${miniBar(s.memory_percent, s.memory_percent > 85 ? 'bg-rose-400' : 'bg-emerald-400')}</td>
                    <td class="px-4 py-3">${miniBar(s.disk_percent, s.disk_percent > 90 ? 'bg-rose-400' : 'bg-sky-400')}</td>
                    <td class="px-4 py-3 font-mono text-[11px] text-slate-400 tabular-nums">↓ ${formatBps(s.net_rx_bps)} · ↑ ${formatBps(s.net_tx_bps)}</td>
                    <td class="px-4 py-3 text-right font-mono text-[11px] space-x-1 whitespace-nowrap">
                        <a href="/hosts/${s.id}" data-link class="rounded border border-[#1a2640] bg-[#0a101d] px-2 py-1 text-cyan-300 hover:bg-[#131f38]">Inspect</a>
                        ${isOperatorOrAbove() ? `<a href="/terminal?host=${s.id}" data-link class="rounded border border-[#1a2640] bg-[#0a101d] px-2 py-1 text-emerald-300 hover:bg-[#131f38]">Terminal</a>` : ''}
                    </td>
                </tr>`;
            }).join('')
            : `<tr><td colspan="7" class="px-4 py-12 text-center font-mono text-xs text-slate-500">No hosts match current filter.</td></tr>`;

        const alertsEl = root.querySelector('#d-alerts-list');
        alertsEl.innerHTML = data.alerts.length
            ? data.alerts.map((a) => `
                <div class="p-3.5 hover:bg-[#0f182c]/50">
                    <div class="flex items-center justify-between gap-2">
                        <span class="truncate text-xs font-medium text-white">${escapeHtml(a.server_name)}</span>
                        <span class="rounded-full border border-amber-500/30 bg-amber-500/10 px-2 py-0.5 font-mono text-[10px] text-amber-400">${escapeHtml(a.severity)}</span>
                    </div>
                    <p class="mt-1 text-[11px] text-slate-400">${escapeHtml(a.message)}</p>
                    <div class="mt-2 flex items-center justify-between font-mono text-[10px] text-slate-500">
                        <span>${escapeHtml(a.created_human)}</span>
                        ${isOperatorOrAbove() ? `<button type="button" data-aid="${a.id}" class="d-resolve-btn text-cyan-400 hover:underline">resolve</button>` : ''}
                    </div>
                </div>`).join('')
            : `<div class="px-4 py-10 text-center font-mono text-[11px] text-slate-500">all thresholds nominal</div>`;

        alertsEl.querySelectorAll('.d-resolve-btn').forEach((btn) => {
            btn.addEventListener('click', async () => {
                await AutomationService.resolveAlert(btn.dataset.aid);
                refresh();
            });
        });
    }

    async function refresh() {
        try {
            draw(await FleetService.overview());
        } catch {}
    }

    root.querySelectorAll('.d-filter-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
            stateFilter = btn.dataset.filter;
            root.querySelectorAll('.d-filter-btn').forEach((b) => {
                b.className = b === btn
                    ? 'd-filter-btn rounded px-2.5 py-1 bg-[#131f38] text-white'
                    : 'd-filter-btn rounded px-2.5 py-1 text-slate-400 hover:text-slate-200';
            });
            if (latestData) draw(latestData);
        });
    });

    root.querySelector('#d-search').addEventListener('input', () => latestData && draw(latestData));
    root.querySelector('#d-show-offline').addEventListener('change', () => latestData && draw(latestData));
    root.querySelector('#d-refresh-btn').addEventListener('click', refresh);

    try { ws = WsService.connectTelemetry(() => refresh()); } catch {}
    refresh();
    timer = setInterval(refresh, 3000);

    return () => {
        if (ws) ws.close();
        if (timer) clearInterval(timer);
    };
}
