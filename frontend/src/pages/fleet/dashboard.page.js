import { isAdmin, isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml, formatBps, formatBytes } from '../../core/format.js';
import { FleetService } from '../../services/fleet.service.js';
import { AutomationService } from '../../services/automation.service.js';
import { WsService } from '../../services/ws.service.js';
import { getRoleMeta } from '../../core/service-roles.js';
import { toastSuccess, toastWarning } from '../../core/notify.js';

export function renderDashboardPage(root, { onAddHost }) {
    let ws = null;
    let reconnectTimer = null;
    let reconcileTimer = null;
    let destroyed = false;
    let liveHistory = [];
    let cachedState = null;
    let selectedServerId = localStorage.getItem('pn_dash_srv') || '';

    root.innerHTML = `
    <div class="space-y-6">
        <!-- Page Header -->
        <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Dashboard</h1>
                <p id="d-subtitle" class="mt-1 flex items-center gap-2 font-mono text-xs text-slate-400">
                    <span>connecting live telemetry...</span>
                </p>
            </div>
            <div class="flex flex-wrap items-center gap-2.5">
                <select id="d-srv-select" class="rounded-md border border-[#1d2a44] bg-[#0a101d] px-2.5 py-1.5 font-mono text-xs text-slate-200 focus:border-cyan-500/50 focus:outline-none">
                    <option value="">Loading hosts...</option>
                </select>
                <span id="d-live-badge" class="inline-flex items-center gap-1.5 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-3 py-1 font-mono text-[11px] text-emerald-400">
                    <span class="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                    <span>WS Live · 1s</span>
                </span>
                ${isAdmin() ? `<button type="button" id="d-add-host-btn" class="rounded-md border border-[#1d2a44] bg-[#0a101d] px-3 py-1.5 font-mono text-xs text-slate-200 hover:border-cyan-500/40 hover:text-cyan-300">+ Register Host</button>` : ''}
            </div>
        </div>

        <!-- Top 5 Dashed KPI Cards: GPU, CPU, Memory, Storage, Network -->
        <div class="grid grid-cols-1 gap-3.5 sm:grid-cols-2 lg:grid-cols-5">
            <!-- GPU USAGE -->
            <div class="rounded-xl border border-dashed border-fuchsia-500/30 bg-[#0a101d] p-4">
                <div class="flex items-center justify-between">
                    <span class="font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-400">GPU Usage</span>
                    <span class="flex h-7 w-7 items-center justify-center rounded-md border border-fuchsia-500/25 bg-fuchsia-500/10 text-fuchsia-400">
                        <svg class="h-3.5 w-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z" /></svg>
                    </span>
                </div>
                <div id="kpi-gpu" class="mt-2 font-mono text-2xl font-bold text-white tabular-nums">0%</div>
                <div class="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-[#152036]">
                    <div id="bar-gpu" class="h-full rounded-full bg-gradient-to-r from-fuchsia-500 to-pink-400 transition-all duration-300" style="width: 0%"></div>
                </div>
                <div id="sub-gpu" class="mt-2 truncate font-mono text-[11px] text-slate-500">detecting GPU...</div>
            </div>

            <!-- CPU USAGE -->
            <div class="rounded-xl border border-dashed border-cyan-500/25 bg-[#0a101d] p-4">
                <div class="flex items-center justify-between">
                    <span class="font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-400">CPU Usage</span>
                    <span class="flex h-7 w-7 items-center justify-center rounded-md border border-cyan-500/25 bg-cyan-500/10 text-cyan-400">
                        <svg class="h-3.5 w-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M9 3v2m6-2v2M9 19v2m6-2v2M5 9H3m2 6H3m18-6h-2m2 6h-2M7 19h10a2 2 0 002-2V7a2 2 0 00-2-2H7a2 2 0 00-2 2v10a2 2 0 002 2zM9 9h6v6H9V9z" /></svg>
                    </span>
                </div>
                <div id="kpi-cpu" class="mt-2 font-mono text-2xl font-bold text-white tabular-nums">0%</div>
                <div class="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-[#152036]">
                    <div id="bar-cpu" class="h-full rounded-full bg-gradient-to-r from-indigo-500 to-cyan-400 transition-all duration-300" style="width: 0%"></div>
                </div>
                <div id="sub-cpu" class="mt-2 font-mono text-[11px] text-slate-500">- cores · load -</div>
            </div>

            <!-- MEMORY (RAM) -->
            <div class="rounded-xl border border-dashed border-violet-500/25 bg-[#0a101d] p-4">
                <div class="flex items-center justify-between">
                    <span class="font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-400">RAM / Memory</span>
                    <span class="flex h-7 w-7 items-center justify-center rounded-md border border-violet-500/25 bg-violet-500/10 text-violet-400">
                        <svg class="h-3.5 w-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M19 11H5m14 0a2 2 0 012 2v6a2 2 0 01-2 2H5a2 2 0 01-2-2v-6a2 2 0 012-2m14 0V9a2 2 0 00-2-2M5 11V9a2 2 0 012-2m0 0V5a2 2 0 012-2h6a2 2 0 012 2v2M7 7h10" /></svg>
                    </span>
                </div>
                <div id="kpi-mem" class="mt-2 font-mono text-2xl font-bold text-white tabular-nums">0 GB</div>
                <div class="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-[#152036]">
                    <div id="bar-mem" class="h-full rounded-full bg-gradient-to-r from-violet-500 to-purple-400 transition-all duration-300" style="width: 0%"></div>
                </div>
                <div id="sub-mem" class="mt-2 font-mono text-[11px] text-slate-500">- / - GB</div>
            </div>

            <!-- STORAGE -->
            <div class="rounded-xl border border-dashed border-amber-500/25 bg-[#0a101d] p-4">
                <div class="flex items-center justify-between">
                    <span class="font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-400">Storage</span>
                    <span class="flex h-7 w-7 items-center justify-center rounded-md border border-amber-500/25 bg-amber-500/10 text-amber-400">
                        <svg class="h-3.5 w-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4" /></svg>
                    </span>
                </div>
                <div id="kpi-disk" class="mt-2 font-mono text-2xl font-bold text-white tabular-nums">0%</div>
                <div class="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-[#152036]">
                    <div id="bar-disk" class="h-full rounded-full bg-gradient-to-r from-amber-500 to-orange-400 transition-all duration-300" style="width: 0%"></div>
                </div>
                <div id="sub-disk" class="mt-2 font-mono text-[11px] text-slate-500">- / -</div>
            </div>

            <!-- NETWORK -->
            <div class="rounded-xl border border-dashed border-emerald-500/25 bg-[#0a101d] p-4">
                <div class="flex items-center justify-between">
                    <span class="font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-400">Network</span>
                    <span class="flex h-7 w-7 items-center justify-center rounded-md border border-emerald-500/25 bg-emerald-500/10 text-emerald-400">
                        <svg class="h-3.5 w-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M13 10V3L4 14h7v7l9-11h-7z" /></svg>
                    </span>
                </div>
                <div id="kpi-net" class="mt-2 font-mono text-2xl font-bold text-white tabular-nums">0 B/s</div>
                <div class="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-[#152036]">
                    <div id="bar-net" class="h-full rounded-full bg-gradient-to-r from-emerald-500 to-teal-300 transition-all duration-300" style="width: 45%"></div>
                </div>
                <div id="sub-net" class="mt-2 font-mono text-[11px] text-slate-500">↑ 0 B/s ↓ 0 B/s</div>
            </div>
        </div>

        <!-- Middle Row: Live Telemetry Overview Chart (8 cols) + Workload Distribution Donut (4 cols) -->
        <div class="grid gap-5 lg:grid-cols-12">
            <div class="rounded-xl border border-dashed border-[#1e2c48] bg-[#0a101d] p-5 lg:col-span-8">
                <div class="mb-4 flex flex-wrap items-center justify-between gap-2">
                    <div>
                        <h2 class="text-sm font-semibold text-white">Real-Time Telemetry Overview</h2>
                        <p class="mt-0.5 font-mono text-[11px] text-slate-500">Continuous WebSocket stream · GPU, CPU, RAM &amp; Storage</p>
                    </div>
                    <div class="flex flex-wrap items-center gap-4 font-mono text-[11px] text-slate-300">
                        <span class="inline-flex items-center gap-1.5"><span class="h-2 w-2 rounded-full bg-fuchsia-400"></span>GPU</span>
                        <span class="inline-flex items-center gap-1.5"><span class="h-2 w-2 rounded-full bg-indigo-400"></span>CPU</span>
                        <span class="inline-flex items-center gap-1.5"><span class="h-2 w-2 rounded-full bg-cyan-400"></span>RAM</span>
                        <span class="inline-flex items-center gap-1.5"><span class="h-2 w-2 rounded-full bg-amber-400"></span>Storage</span>
                    </div>
                </div>
                <svg id="d-area-chart" viewBox="0 0 720 220" class="h-56 w-full"></svg>
            </div>

            <div class="flex flex-col justify-between rounded-xl border border-dashed border-[#1e2c48] bg-[#0a101d] p-5 lg:col-span-4">
                <div>
                    <h2 class="text-sm font-semibold text-white">Workload Distribution</h2>
                    <p class="mt-0.5 font-mono text-[11px] text-slate-500">PostgreSQL · Live container &amp; service state</p>
                </div>
                <div class="my-4 flex items-center justify-center">
                    <svg id="d-donut" viewBox="0 0 160 160" class="h-40 w-40"></svg>
                </div>
                <div id="d-donut-legend" class="space-y-2 font-mono text-xs"></div>
            </div>
        </div>

        <!-- Bottom Row: Runtime & Services -->
        <div class="space-y-3">
            <div class="flex items-center justify-between">
                <div class="flex items-center gap-2">
                    <svg class="h-4 w-4 text-indigo-400" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M19 11H5m14 0a2 2 0 012 2v6a2 2 0 01-2 2H5a2 2 0 01-2-2v-6a2 2 0 012-2m14 0V9a2 2 0 00-2-2M5 11V9a2 2 0 012-2m0 0V5a2 2 0 012-2h6a2 2 0 012 2v2M7 7h10" /></svg>
                    <h2 class="text-sm font-semibold text-white">Runtime &amp; Services</h2>
                </div>
                <div class="flex items-center gap-3 font-mono text-[11px]">
                    <a href="/containers" data-link class="text-cyan-400 hover:underline">all containers &rarr;</a>
                    <a href="/resources" data-link class="text-slate-400 hover:text-white">resources &rarr;</a>
                </div>
            </div>
            <div id="d-services-grid" class="grid gap-4 sm:grid-cols-2 lg:grid-cols-4"></div>
        </div>

        <div id="d-alerts-wrap" class="hidden rounded-xl border border-dashed border-amber-500/30 bg-amber-500/5 p-4">
            <div class="mb-2 flex items-center justify-between">
                <span class="font-mono text-xs font-semibold text-amber-300">Active Threshold Alerts</span>
                <a href="/alerts" data-link class="font-mono text-[11px] text-cyan-400 hover:underline">Manage &rarr;</a>
            </div>
            <div id="d-alerts-list" class="grid gap-2 sm:grid-cols-2"></div>
        </div>
    </div>`;

    root.querySelector('#d-add-host-btn')?.addEventListener('click', () => onAddHost?.(loadInitial));

    function updateMetricsCards({
        hostname, os, status, cpu, cpuCores, loadOne,
        memPct, memUsed, memTotal, diskPct, diskUsed, diskTotal, rx, tx, gpus,
    }) {
        const statusTone = status === 'online'
            ? { text: 'text-emerald-400', dot: 'bg-emerald-400' }
            : (status === 'warning'
                ? { text: 'text-amber-400', dot: 'bg-amber-400' }
                : { text: 'text-slate-400', dot: 'bg-slate-600' });
        root.querySelector('#d-subtitle').innerHTML = `
            <span>${escapeHtml(hostname || 'local-host')}</span>
            <span class="text-slate-600">·</span>
            <span>${escapeHtml(os || 'Linux')}</span>
            <span class="text-slate-600">·</span>
            <span class="inline-flex items-center gap-1 ${statusTone.text}">
                <span class="h-1.5 w-1.5 rounded-full ${statusTone.dot}"></span>
                ${escapeHtml(status || 'offline')}
            </span>`;

        const gpu0 = (gpus && gpus[0]) || null;
        const gpuPct = gpu0 ? Number(gpu0.usage_percent || 0) : 0;
        root.querySelector('#kpi-gpu').textContent = gpu0 ? `${gpuPct.toFixed(0)}%` : 'N/A';
        root.querySelector('#bar-gpu').style.width = `${Math.min(100, gpuPct)}%`;
        root.querySelector('#sub-gpu').textContent = gpu0
            ? `${gpu0.name}${gpu0.memory_total_bytes ? ' · ' + formatBytes(gpu0.memory_used_bytes) + '/' + formatBytes(gpu0.memory_total_bytes) : ''}${gpu0.temperature_c != null ? ' · ' + gpu0.temperature_c + '°C' : ''}`
            : 'no GPU detected';

        root.querySelector('#kpi-cpu').textContent = `${cpu.toFixed(1)}%`;
        root.querySelector('#bar-cpu').style.width = `${Math.min(100, cpu)}%`;
        root.querySelector('#sub-cpu').textContent = `${cpuCores || '-'} cores · load ${Number(loadOne || 0).toFixed(2)}`;

        root.querySelector('#kpi-mem').textContent = memUsed ? `${(memUsed / 1073741824).toFixed(1)} GB` : `${memPct.toFixed(1)}%`;
        root.querySelector('#bar-mem').style.width = `${Math.min(100, memPct)}%`;
        root.querySelector('#sub-mem').textContent = memTotal ? `${(memUsed / 1073741824).toFixed(1)} / ${(memTotal / 1073741824).toFixed(1)} GB (${memPct.toFixed(0)}%)` : `${memPct.toFixed(1)}% used`;

        root.querySelector('#kpi-disk').textContent = `${diskPct.toFixed(1)}%`;
        root.querySelector('#bar-disk').style.width = `${Math.min(100, diskPct)}%`;
        root.querySelector('#sub-disk').textContent = diskTotal ? `${formatBytes(diskUsed)} / ${formatBytes(diskTotal)}` : 'root mount';

        const netTotal = rx + tx;
        const netBar = netTotal > 0 ? Math.min(100, Math.max(6, Math.log10(netTotal / 1024 + 1) * 22)) : 0;
        root.querySelector('#kpi-net').textContent = formatBps(netTotal);
        root.querySelector('#bar-net').style.width = `${netBar.toFixed(1)}%`;
        root.querySelector('#sub-net').textContent = `↑ ${formatBps(tx)}  ↓ ${formatBps(rx)}`;
    }

    function renderAreaChart(history) {
        const svg = root.querySelector('#d-area-chart');
        const W = 720, H = 220, padL = 36, padR = 14, padT = 14, padB = 26;
        if (!history || !history.length) {
            svg.innerHTML = `<text x="360" y="110" text-anchor="middle" fill="#64748b" font-size="12" font-family="monospace">Waiting for real-time stream...</text>`;
            return;
        }

        const plotW = W - padL - padR;
        const plotH = H - padT - padB;
        const grid = [0, 25, 50, 75, 100].map((v) => {
            const y = padT + plotH - (v / 100) * plotH;
            return `<line x1="${padL}" y1="${y}" x2="${W - padR}" y2="${y}" stroke="#172238" stroke-width="1" />
                    <text x="${padL - 8}" y="${y + 3}" text-anchor="end" fill="#64748b" font-size="9" font-family="monospace">${v}%</text>`;
        }).join('');

        const coords = (key) => history.map((pt, i) => {
            const x = history.length === 1 ? padL + plotW / 2 : padL + (i / (history.length - 1)) * plotW;
            const val = Math.max(0, Math.min(100, Number(pt[key] || 0)));
            const y = padT + plotH - (val / 100) * plotH;
            return [x, y];
        });

        const toLine = (pts) => pts.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(' ');
        const toArea = (pts) => {
            if (pts.length < 2) return '';
            const base = padT + plotH;
            return `${pts[0][0].toFixed(1)},${base} ${toLine(pts)} ${pts[pts.length - 1][0].toFixed(1)},${base}`;
        };

        const cpuPts = coords('cpu_percent');
        const memPts = coords('memory_percent');
        const diskPts = coords('disk_percent');
        const gpuPts = coords('gpu_percent');

        const step = Math.max(1, Math.floor(history.length / 6));
        const xLabels = history.map((pt, i) => {
            if (i % step !== 0 && i !== history.length - 1) return '';
            const x = history.length === 1 ? padL + plotW / 2 : padL + (i / (history.length - 1)) * plotW;
            const label = i === history.length - 1 ? 'Now' : String(pt.time || '').slice(0, 8);
            return `<text x="${x.toFixed(1)}" y="${H - 6}" text-anchor="middle" fill="#64748b" font-size="9" font-family="monospace">${escapeHtml(label)}</text>`;
        }).join('');

        svg.innerHTML = `
            <defs>
                <linearGradient id="gCpu" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#6366f1" stop-opacity="0.28" />
                    <stop offset="100%" stop-color="#6366f1" stop-opacity="0" />
                </linearGradient>
                <linearGradient id="gMem" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#22d3ee" stop-opacity="0.24" />
                    <stop offset="100%" stop-color="#22d3ee" stop-opacity="0" />
                </linearGradient>
            </defs>
            ${grid}
            ${xLabels}
            <polygon fill="url(#gMem)" points="${toArea(memPts)}" />
            <polygon fill="url(#gCpu)" points="${toArea(cpuPts)}" />
            <polyline fill="none" stroke="#f59e0b" stroke-width="1.5" stroke-dasharray="3 3" points="${toLine(diskPts)}" />
            <polyline fill="none" stroke="#e879f9" stroke-width="2" points="${toLine(gpuPts)}" />
            <polyline fill="none" stroke="#22d3ee" stroke-width="2" points="${toLine(memPts)}" />
            <polyline fill="none" stroke="#6366f1" stroke-width="2" points="${toLine(cpuPts)}" />
        `;
    }

    function renderDonut(containers, services, alertsCount) {
        const running = containers.filter((c) => c.state === 'running').length;
        const stopped = containers.length - running;
        const activeSvc = services.filter((s) => s.status === 'running').length;
        const total = Math.max(1, running + stopped + activeSvc + alertsCount);

        const segments = [
            { label: 'Running Containers', count: running, color: '#10b981', dot: 'bg-emerald-400' },
            { label: 'System Services', count: activeSvc, color: '#3b82f6', dot: 'bg-blue-400' },
            { label: 'Stopped Containers', count: stopped, color: '#f59e0b', dot: 'bg-amber-400' },
            { label: 'Active Alerts', count: alertsCount, color: '#ef4444', dot: 'bg-rose-400' },
        ];

        const R = 56, C = 2 * Math.PI * R;
        let offset = 0;
        const arcs = segments.map((seg) => {
            const len = (seg.count / total) * C;
            const arc = len > 0
                ? `<circle cx="80" cy="80" r="${R}" fill="transparent" stroke="${seg.color}" stroke-width="16" stroke-dasharray="${len.toFixed(2)} ${(C - len).toFixed(2)}" stroke-dashoffset="${(-offset).toFixed(2)}" transform="rotate(-90 80 80)" />`
                : '';
            offset += len;
            return arc;
        }).join('');

        root.querySelector('#d-donut').innerHTML = `
            <circle cx="80" cy="80" r="${R}" fill="transparent" stroke="#152036" stroke-width="16" />
            ${arcs}
            <text x="80" y="77" text-anchor="middle" fill="#ffffff" font-size="20" font-weight="700" font-family="monospace">${running + activeSvc}</text>
            <text x="80" y="95" text-anchor="middle" fill="#64748b" font-size="10" font-family="monospace">active</text>
        `;

        root.querySelector('#d-donut-legend').innerHTML = segments.map((seg) => {
            const pct = Math.round((seg.count / total) * 100);
            return `<div class="flex items-center justify-between text-[11px]">
                <span class="flex items-center gap-2 text-slate-300"><span class="h-2 w-2 rounded-full ${seg.dot}"></span>${seg.label}</span>
                <span class="text-slate-400 tabular-nums"><strong class="text-white">${pct}%</strong> · ${seg.count}</span>
            </div>`;
        }).join('');
    }

    function renderRuntimeCards(containers, services, primaryServer) {
        const cards = [];
        const pickedIds = new Set();
        const ordered = [];
        for (const role of ['frontend', 'backend', 'database', 'worker']) {
            const match = containers.find((c) => (c.role || 'backend') === role && !pickedIds.has(c.id));
            if (match) {
                pickedIds.add(match.id);
                ordered.push(match);
            }
        }
        for (const c of containers) {
            if (ordered.length >= 4) break;
            if (!pickedIds.has(c.id)) {
                pickedIds.add(c.id);
                ordered.push(c);
            }
        }

        ordered.slice(0, 4).forEach((c) => {
            const rm = getRoleMeta(c.role || 'backend');
            cards.push({
                tag: rm.short,
                roleLabel: rm.label,
                theme: { border: rm.laneBorder, badge: rm.pill, line: rm.line },
                title: c.name,
                sub: `${c.project || 'stack'} · ${c.image || 'container'}`,
                active: c.state === 'running',
                k1: 'Layer', v1: rm.label,
                k2: 'State', v2: c.state,
                k3: 'Project', v3: c.project || '-',
                k4: 'Ports', v4: (c.ports && c.ports[0]) ? String(c.ports[0]).replace('0.0.0.0:', '').replace('[::]:', '') : 'internal',
                href: '/containers',
            });
        });

        services.slice(0, Math.max(0, 4 - cards.length)).forEach((sv) => {
            cards.push({
                tag: 'SVC',
                theme: { border: 'border-indigo-500/25', badge: 'bg-indigo-500/15 text-indigo-300 border-indigo-500/30', line: '#818cf8' },
                title: sv.name,
                sub: sv.description || 'systemd unit',
                active: sv.status === 'running',
                k1: 'Status', v1: sv.status,
                k2: 'Host', v2: primaryServer?.name || 'local',
                k3: 'Type', v3: 'daemon',
                k4: 'Scope', v4: 'systemd',
                href: primaryServer ? `/hosts/${primaryServer.id}` : '/hosts',
            });
        });

        const grid = root.querySelector('#d-services-grid');
        if (!cards.length) {
            grid.innerHTML = `<div class="sm:col-span-2 lg:col-span-4 rounded-xl border border-dashed border-[#1e2c48] bg-[#0a101d] p-8 text-center font-mono text-xs text-slate-500">Waiting for containers or systemd services from monitoring-agent...</div>`;
            return;
        }

        grid.innerHTML = cards.map((card, i) => {
            const theme = card.theme;
            const sparkPts = i % 2 === 0
                ? '0,18 25,14 50,16 75,10 100,13 125,7 150,11 175,5 200,8'
                : '0,12 25,16 50,9 75,14 100,7 125,11 150,6 175,12 200,8';
            return `<a href="${card.href}" data-link class="block rounded-xl border border-dashed ${theme.border} bg-[#0a101d] p-4 transition hover:bg-[#0d1526]">
                <div class="flex items-start justify-between gap-2">
                    <div class="flex items-center gap-2.5 min-w-0">
                        <span class="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border font-mono text-[10px] font-bold ${theme.badge}">${escapeHtml(card.tag)}</span>
                        <div class="min-w-0">
                            <div class="truncate text-sm font-semibold text-white">${escapeHtml(card.title)}</div>
                            <div class="truncate font-mono text-[11px] text-slate-500">${escapeHtml(card.sub)}</div>
                        </div>
                    </div>
                    <span class="inline-flex shrink-0 items-center gap-1 font-mono text-[11px] ${card.active ? 'text-emerald-400' : 'text-slate-500'}">
                        <span class="h-1.5 w-1.5 rounded-full ${card.active ? 'bg-emerald-400' : 'bg-slate-600'}"></span>
                        ${card.active ? 'Active' : 'Idle'}
                    </span>
                </div>
                <div class="mt-4 grid grid-cols-2 gap-y-2.5 font-mono text-[11px]">
                    <div><div class="text-slate-500">${card.k1}</div><div class="text-slate-200 truncate">${escapeHtml(card.v1)}</div></div>
                    <div><div class="text-slate-500">${card.k2}</div><div class="text-slate-200 truncate">${escapeHtml(card.v2)}</div></div>
                    <div><div class="text-slate-500">${card.k3}</div><div class="text-amber-300 truncate">${escapeHtml(card.v3)}</div></div>
                    <div><div class="text-slate-500">${card.k4}</div><div class="text-slate-200 truncate">${escapeHtml(card.v4)}</div></div>
                </div>
                <svg viewBox="0 0 200 24" class="mt-3 h-5 w-full overflow-visible">
                    <polyline fill="none" stroke="${theme.line}" stroke-width="1.6" stroke-opacity="0.7" points="${sparkPts}" />
                </svg>
            </a>`;
        }).join('');
    }

    function applyInitialPayload(data) {
        cachedState = data;
        const servers = data.servers || [];
        if (!selectedServerId || !servers.some((s) => String(s.id) === String(selectedServerId))) {
            selectedServerId = servers[0]?.id ? String(servers[0].id) : '';
        }
        const srvSelect = root.querySelector('#d-srv-select');
        if (srvSelect && servers.length) {
            srvSelect.innerHTML = servers.map((s) => `
                <option value="${s.id}" ${String(s.id) === String(selectedServerId) ? 'selected' : ''}>
                    ${escapeHtml(s.name)} (${escapeHtml(s.provider || 'local')}${s.ssh_host ? ' · ' + escapeHtml(s.ssh_host) : ''})
                </option>
            `).join('');
        }

        const primary = servers.find((s) => String(s.id) === String(selectedServerId)) || servers[0] || {};
        const primaryContainers = (data.containers || []).filter((c) => !primary.id || String(c.server_id) === String(primary.id));
        const gpus = primary.gpus || [];
        const gpuPct = gpus[0] ? Number(gpus[0].usage_percent || 0) : 0;

        liveHistory = (data.history || []).map((pt) => ({ ...pt, gpu_percent: pt.gpu_percent ?? gpuPct }));
        if (liveHistory.length > 30) liveHistory = liveHistory.slice(-30);

        updateMetricsCards({
            hostname: primary.hostname || primary.name,
            os: `${primary.os || ''}${primary.provider ? ' · ' + primary.provider.toUpperCase() : ''}`,
            status: primary.status,
            cpu: Number(primary.cpu_percent || 0),
            cpuCores: primary.cpu_cores,
            loadOne: primary.load_one,
            memPct: Number(primary.memory_percent || 0),
            memUsed: Number(primary.memory_used_bytes || 0),
            memTotal: Number(primary.memory_total_bytes || 0),
            diskPct: Number(primary.disk_percent || 0),
            diskUsed: Number(primary.disk_used_bytes || 0),
            diskTotal: Number(primary.disk_total_bytes || 0),
            rx: Number(primary.net_rx_bps || 0),
            tx: Number(primary.net_tx_bps || 0),
            gpus,
        });

        const sbVal = document.getElementById('sb-health-val');
        const sbSub = document.getElementById('sb-health-sub');
        if (sbVal) sbVal.textContent = `${data.summary.online_servers}/${data.summary.total_servers} Online`;
        if (sbSub) sbSub.textContent = data.summary.active_alerts === 0 ? 'PostgreSQL · Nominal' : `${data.summary.active_alerts} active alert(s)`;

        renderAreaChart(liveHistory);
        renderDonut(primaryContainers, primary.services || [], data.alerts.length);
        renderRuntimeCards(primaryContainers, primary.services || [], primary);

        const alertsWrap = root.querySelector('#d-alerts-wrap');
        if (data.alerts && data.alerts.length) {
            alertsWrap.classList.remove('hidden');
            root.querySelector('#d-alerts-list').innerHTML = data.alerts.map((a) => `
                <div class="flex items-center justify-between rounded-md border border-amber-500/20 bg-[#0a101d] px-3 py-2 text-xs">
                    <span class="truncate text-slate-200"><strong class="text-amber-300">${escapeHtml(a.server_name)}:</strong> ${escapeHtml(a.message)}</span>
                    ${isOperatorOrAbove() ? `<button type="button" data-aid="${a.id}" class="d-resolve ml-2 font-mono text-[11px] text-cyan-400 hover:underline">resolve</button>` : ''}
                </div>`).join('');
            alertsWrap.querySelectorAll('.d-resolve').forEach((b) => b.addEventListener('click', async () => {
                await AutomationService.resolveAlert(b.dataset.aid);
                toastSuccess('Alert ditandai resolved.');
                loadInitial();
            }));
        } else {
            alertsWrap.classList.add('hidden');
        }
    }

    function handleLiveWsEvent(evt) {
        try {
            const msg = JSON.parse(evt.data);
            if (msg.type === 'telemetry') {
                if (selectedServerId && String(msg.server_id) !== String(selectedServerId)) {
                    return;
                }
                const badge = root.querySelector('#d-live-badge');
                if (badge) {
                    badge.innerHTML = `<span class="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse"></span><span>WS Live · ${escapeHtml(msg.time || 'now')}</span>`;
                }

                const gpus = msg.gpus || [];
                const gpuPct = gpus[0] ? Number(gpus[0].usage_percent || 0) : 0;

                updateMetricsCards({
                    hostname: msg.hostname || msg.server_name,
                    os: msg.os,
                    status: msg.status,
                    cpu: Number(msg.cpu_percent || 0),
                    cpuCores: msg.cpu_cores,
                    loadOne: msg.load_one,
                    memPct: Number(msg.memory_percent || 0),
                    memUsed: Number(msg.memory_used_bytes || 0),
                    memTotal: Number(msg.memory_total_bytes || 0),
                    diskPct: Number(msg.disk_percent || 0),
                    diskUsed: Number(msg.disk_used_bytes || 0),
                    diskTotal: Number(msg.disk_total_bytes || 0),
                    rx: Number(msg.net_rx_bps || 0),
                    tx: Number(msg.net_tx_bps || 0),
                    gpus,
                });

                liveHistory.push({
                    time: msg.time || new Date().toLocaleTimeString([], { hour12: false }),
                    cpu_percent: Number(msg.cpu_percent || 0),
                    memory_percent: Number(msg.memory_percent || 0),
                    disk_percent: Number(msg.disk_percent || 0),
                    gpu_percent: gpuPct,
                });
                if (liveHistory.length > 30) liveHistory.shift();
                renderAreaChart(liveHistory);
            } else if (msg.type === 'alert') {
                toastWarning(msg.message || 'Alert baru terdeteksi', `${msg.server_name || 'Server'} Alert`);
                loadInitial();
            } else if (msg.type === 'container_event') {
                loadInitial();
            }
        } catch {}
    }

    function connectWs() {
        if (destroyed) return;
        try {
            ws = WsService.connectTelemetry(handleLiveWsEvent);
            ws.onclose = () => {
                if (!destroyed) {
                    const badge = root.querySelector('#d-live-badge');
                    if (badge) badge.innerHTML = `<span class="h-1.5 w-1.5 rounded-full bg-amber-400"></span><span>Reconnecting...</span>`;
                    reconnectTimer = setTimeout(connectWs, 1500);
                }
            };
        } catch {}
    }

    async function loadInitial() {
        try {
            applyInitialPayload(await FleetService.overview(selectedServerId || null));
        } catch {}
    }

    root.querySelector('#d-srv-select')?.addEventListener('change', (e) => {
        selectedServerId = e.target.value;
        localStorage.setItem('pn_dash_srv', selectedServerId);
        loadInitial();
    });

    loadInitial();
    connectWs();
    reconcileTimer = setInterval(loadInitial, 15000);

    return () => {
        destroyed = true;
        if (ws) ws.close();
        if (reconnectTimer) clearTimeout(reconnectTimer);
        if (reconcileTimer) clearInterval(reconcileTimer);
    };
}
