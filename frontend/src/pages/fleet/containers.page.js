import { isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
import { ContainersService } from '../../services/containers.service.js';
import { createLogsModal } from '../../components/logs-modal.js';

export function renderContainersPage(root) {
    let payload = null;
    let stateFilter = 'all';
    let timer = null;

    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Containers</h1>
                <p id="c-subtitle" class="mt-1 font-mono text-xs text-slate-400">loading containers...</p>
            </div>
            <div class="inline-flex items-center gap-2 rounded-full border border-[#1a253c] bg-[#0a101d] px-3 py-1 font-mono text-[11px] text-slate-400">
                <span class="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                <span>docker events · streaming</span>
            </div>
        </div>

        <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Containers</div>
                <div id="kpi-c-total" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0</div>
                <div id="kpi-c-run-sub" class="mt-1 font-mono text-[11px] text-slate-500">0 running</div>
            </div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Unhealthy</div>
                <div id="kpi-c-unhealthy" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0</div>
                <div id="kpi-c-health-sub" class="mt-1 font-mono text-[11px] text-slate-500">all clear</div>
            </div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Stopped</div>
                <div id="kpi-c-stopped" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0</div>
                <div class="mt-1 font-mono text-[11px] text-slate-500">exited · paused · created</div>
            </div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Hosts</div>
                <div id="kpi-c-hosts" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0</div>
                <div class="mt-1 font-mono text-[11px] text-slate-500">fleet scoped</div>
            </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-3">
            <div class="flex flex-wrap items-center gap-2.5">
                <div class="relative">
                    <svg class="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-500" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
                    </svg>
                    <input id="c-search" type="text" placeholder="search name · image · stack · id..."
                        class="w-64 rounded-md border border-[#18233a] bg-[#080d19] py-1.5 pl-8 pr-3 font-mono text-xs text-slate-200 placeholder-slate-600 focus:border-cyan-500/50 focus:outline-none sm:w-72">
                </div>
                <div class="inline-flex rounded-md border border-[#18233a] bg-[#080d19] p-0.5 font-mono text-[11px]">
                    <button type="button" data-filter="all" class="c-filter-btn rounded px-2.5 py-1 bg-[#131f38] text-white">all <span id="cnt-all">0</span></button>
                    <button type="button" data-filter="running" class="c-filter-btn rounded px-2.5 py-1 text-slate-400 hover:text-slate-200">running <span id="cnt-run">0</span></button>
                    <button type="button" data-filter="stopped" class="c-filter-btn rounded px-2.5 py-1 text-slate-400 hover:text-slate-200">stopped <span id="cnt-stop">0</span></button>
                </div>
                <label class="inline-flex cursor-pointer items-center gap-2 font-mono text-[11px] text-slate-400">
                    <input id="c-show-stopped" type="checkbox" checked class="rounded border-[#243454] bg-[#080d19] text-cyan-500 focus:ring-0">
                    <span>show stopped</span>
                </label>
            </div>
            <button type="button" id="c-refresh-btn" class="rounded-md border border-[#18233a] bg-[#0a101d] px-3 py-1.5 font-mono text-[11px] text-slate-300 hover:text-white">↻ Refresh</button>
        </div>

        <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
            <div class="overflow-x-auto">
                <table class="w-full text-left text-xs">
                    <thead class="border-b border-[#162035] bg-[#0b1222] font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">
                        <tr>
                            <th class="px-4 py-3">Name · Stack</th>
                            <th class="px-4 py-3">State</th>
                            <th class="px-4 py-3">Runtime</th>
                            <th class="px-4 py-3">Image</th>
                            <th class="px-4 py-3">Status</th>
                            <th class="px-4 py-3">Ports</th>
                            <th class="px-4 py-3 text-right">Actions</th>
                        </tr>
                    </thead>
                    <tbody id="c-table-body" class="divide-y divide-[#131d31]"></tbody>
                </table>
            </div>
        </div>
    </div>`;

    const logsModal = createLogsModal(root);

    const renderPorts = (ports) => {
        if (!ports || !ports.length) return '<span class="font-mono text-[11px] text-slate-600">-</span>';
        return ports.slice(0, 3).map((p) => {
            const clean = String(p).replace('0.0.0.0:', '').replace(':::', '').replace('->', ':');
            const mapped = clean.includes(':');
            return `<span class="inline-block rounded-full border px-2 py-0.5 font-mono text-[10px] ${mapped ? 'border-emerald-500/30 bg-emerald-500/10 text-emerald-400' : 'border-slate-700/70 bg-slate-800/40 text-slate-400'}">${escapeHtml(clean)}</span>`;
        }).join(' ');
    };

    const renderImage = (image) => {
        if (!image) return '<span class="text-slate-600">-</span>';
        const parts = String(image).split(':');
        return parts.length > 1
            ? `<span class="text-slate-300">${escapeHtml(parts[0])}</span> <span class="text-slate-600">:</span> <span class="text-cyan-400">${escapeHtml(parts.slice(1).join(':'))}</span>`
            : `<span class="text-slate-300">${escapeHtml(image)}</span>`;
    };

    function draw() {
        if (!payload) return;
        const q = (root.querySelector('#c-search').value || '').trim().toLowerCase();
        const showStopped = root.querySelector('#c-show-stopped').checked;
        const list = payload.containers || [];

        root.querySelector('#kpi-c-total').textContent = payload.summary.total;
        root.querySelector('#kpi-c-run-sub').textContent = `${payload.summary.running} running`;
        root.querySelector('#kpi-c-unhealthy').textContent = payload.summary.unhealthy;
        root.querySelector('#kpi-c-health-sub').textContent = payload.summary.unhealthy === 0 ? 'all clear' : 'requires inspection';
        root.querySelector('#kpi-c-stopped').textContent = payload.summary.stopped;
        root.querySelector('#kpi-c-hosts').textContent = payload.hosts_count;
        root.querySelector('#cnt-all').textContent = payload.summary.total;
        root.querySelector('#cnt-run').textContent = payload.summary.running;
        root.querySelector('#cnt-stop').textContent = payload.summary.stopped;
        root.querySelector('#c-subtitle').textContent = `${payload.summary.total} containers · ${payload.summary.running} running · ${payload.source}`;

        const filtered = list.filter((c) => {
            const isRunning = c.state === 'running';
            if (!showStopped && !isRunning) return false;
            if (stateFilter === 'running' && !isRunning) return false;
            if (stateFilter === 'stopped' && isRunning) return false;
            if (q && !`${c.name} ${c.image} ${c.server_name || ''} ${c.id} ${c.runtime}`.toLowerCase().includes(q)) return false;
            return true;
        });

        const tbody = root.querySelector('#c-table-body');
        tbody.innerHTML = filtered.length
            ? filtered.map((c) => {
                const isRunning = c.state === 'running';
                const stackName = c.name.includes('-') ? c.name.split('-')[0] : (c.server_name || 'standalone');
                return `<tr class="transition hover:bg-[#0f182c]/70">
                    <td class="px-4 py-3">
                        <div class="font-medium text-white">${escapeHtml(c.name)}</div>
                        <div class="mt-0.5 font-mono text-[11px] text-slate-500">
                            <span class="text-cyan-400/90">stack: ${escapeHtml(stackName)}</span>
                            <span class="ml-1.5 text-slate-600">${escapeHtml(c.id)}</span>
                        </div>
                    </td>
                    <td class="px-4 py-3 font-mono text-[11px]"><span class="inline-flex items-center gap-1.5 ${isRunning ? 'text-emerald-400' : 'text-slate-400'}"><span class="h-1.5 w-1.5 rounded-full ${isRunning ? 'bg-emerald-400' : 'bg-slate-600'}"></span>${escapeHtml(c.state)}</span></td>
                    <td class="px-4 py-3 font-mono text-[11px] text-slate-400">${escapeHtml(c.runtime)}</td>
                    <td class="px-4 py-3 font-mono text-[11px]">${renderImage(c.image)}</td>
                    <td class="px-4 py-3 font-mono text-[11px] text-slate-400">${escapeHtml(c.status || '-')}</td>
                    <td class="px-4 py-3 space-x-1 whitespace-nowrap">${renderPorts(c.ports)}</td>
                    <td class="px-4 py-3 text-right whitespace-nowrap font-mono">
                        <div class="inline-flex items-center gap-1 text-slate-400">
                            <button type="button" title="Logs" data-lsid="${c.server_id || 1}" data-lcid="${escapeHtml(c.id)}" data-lrt="${escapeHtml(c.runtime)}" data-lname="${escapeHtml(c.name)}" class="c-log-btn rounded p-1.5 hover:bg-[#16233d] hover:text-cyan-300">Logs</button>
                            ${isOperatorOrAbove() ? `
                                <button type="button" title="Start" data-act="start" data-sid="${c.server_id || 1}" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="c-act-btn rounded p-1.5 hover:bg-emerald-500/15 hover:text-emerald-300">▶</button>
                                <button type="button" title="Restart" data-act="restart" data-sid="${c.server_id || 1}" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="c-act-btn rounded p-1.5 hover:bg-amber-500/15 hover:text-amber-300">↻</button>
                                <button type="button" title="Stop" data-act="stop" data-sid="${c.server_id || 1}" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="c-act-btn rounded p-1.5 hover:bg-rose-500/15 hover:text-rose-300">■</button>
                            ` : ''}
                            <a href="/terminal?host=${c.server_id || 1}" data-link title="Troubleshoot Terminal" class="rounded p-1.5 hover:bg-[#16233d] hover:text-white">&gt;_</a>
                        </div>
                    </td>
                </tr>`;
            }).join('')
            : `<tr><td colspan="7" class="px-4 py-12 text-center font-mono text-xs text-slate-500">No containers discovered.</td></tr>`;

        tbody.querySelectorAll('.c-act-btn').forEach((btn) => {
            btn.addEventListener('click', async () => {
                await ContainersService.action(btn.dataset.sid, btn.dataset.cid, btn.dataset.act, btn.dataset.rt);
                refresh();
            });
        });

        tbody.querySelectorAll('.c-log-btn').forEach((btn) => {
            btn.addEventListener('click', () => {
                logsModal.open(btn.dataset.lsid, btn.dataset.lrt, btn.dataset.lcid, btn.dataset.lname);
            });
        });
    }

    async function refresh() {
        try {
            payload = await ContainersService.listAll();
            draw();
        } catch {}
    }

    root.querySelectorAll('.c-filter-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
            stateFilter = btn.dataset.filter;
            root.querySelectorAll('.c-filter-btn').forEach((b) => {
                b.className = b === btn
                    ? 'c-filter-btn rounded px-2.5 py-1 bg-[#131f38] text-white'
                    : 'c-filter-btn rounded px-2.5 py-1 text-slate-400 hover:text-slate-200';
            });
            draw();
        });
    });

    root.querySelector('#c-search').addEventListener('input', draw);
    root.querySelector('#c-show-stopped').addEventListener('change', draw);
    root.querySelector('#c-refresh-btn').addEventListener('click', refresh);

    refresh();
    timer = setInterval(refresh, 5000);
    return () => {
        logsModal.destroy();
        if (timer) clearInterval(timer);
    };
}
