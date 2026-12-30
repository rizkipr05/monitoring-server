import { confirmAction, toastError, toastSuccess } from '../../core/notify.js';
import { isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
import {
    ROLE_ORDER,
    extractExposedPortLinks,
    extractHostPortUrl,
    getRoleMeta,
    roleBadgeHtml,
} from '../../core/service-roles.js';
import { ContainersService } from '../../services/containers.service.js';
import { WsService } from '../../services/ws.service.js';
import { createLogsModal } from '../../components/logs-modal.js';

export function renderContainersPage(root) {
    let payload = null;
    let roleFilter = 'all';
    let serverFilter = 'all';
    let viewMode = 'hostinger';
    let openMenuProject = null;
    let showProxyBanner = true;
    const expandedProjects = new Map();
    let timer = null;
    let ws = null;

    root.innerHTML = `
    <div class="space-y-5">
        <!-- Top Bar (Hostinger Docker Manager style) -->
        <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div>
                <div class="flex items-center gap-2.5">
                    <h1 class="text-2xl font-semibold tracking-tight text-white">Docker Manager</h1>
                    <span class="inline-flex items-center gap-1.5 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-0.5 font-mono text-[10px] text-emerald-300">
                        <span class="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                        live stats
                    </span>
                </div>
                <p id="c-subtitle" class="mt-1 font-mono text-xs text-slate-400">memuat project &amp; detail container...</p>
            </div>
            <div class="flex flex-wrap items-center gap-2">
                <div class="inline-flex rounded-md border border-[#18233a] bg-[#080d19] p-0.5 font-mono text-[11px]">
                    <button type="button" data-view="hostinger" class="c-view-btn rounded px-2.5 py-1 bg-indigo-500/20 text-indigo-200 border border-indigo-500/30">Project View</button>
                    <button type="button" data-view="table" class="c-view-btn rounded px-2.5 py-1 text-slate-400 hover:text-slate-200 border border-transparent">Table View</button>
                </div>
                <a href="/terminal" data-link class="inline-flex items-center gap-1.5 rounded-lg border border-indigo-500/35 bg-[#0b1122] px-3.5 py-1.5 text-xs font-medium text-indigo-300 transition hover:border-indigo-400 hover:text-white">
                    <span>Web console</span>
                    <span class="text-[11px]">↗</span>
                </a>
            </div>
        </div>

        <!-- Main Card: Project Docker -->
        <section class="rounded-2xl border border-[#1a253d] bg-[#0a101d] p-4 sm:p-6 space-y-4 shadow-xl shadow-black/20">
            <div class="flex flex-col gap-3 border-b border-[#162035] pb-4 lg:flex-row lg:items-center lg:justify-between">
                <div class="flex flex-wrap items-center gap-3">
                    <h2 class="text-lg font-semibold text-white">Project Docker</h2>
                    <div class="inline-flex flex-wrap rounded-lg border border-[#18233a] bg-[#070b15] p-0.5 font-mono text-[11px]">
                        <button type="button" data-role="all" class="c-role-btn rounded-md px-2.5 py-1 bg-[#131f38] text-white">Semua <span id="rcnt-all" class="text-slate-400">0</span></button>
                        <button type="button" data-role="frontend" class="c-role-btn rounded-md px-2.5 py-1 text-slate-400 hover:text-cyan-300">Frontend <span id="rcnt-frontend" class="text-cyan-400">0</span></button>
                        <button type="button" data-role="backend" class="c-role-btn rounded-md px-2.5 py-1 text-slate-400 hover:text-indigo-300">Backend <span id="rcnt-backend" class="text-indigo-400">0</span></button>
                        <button type="button" data-role="worker" class="c-role-btn rounded-md px-2.5 py-1 text-slate-400 hover:text-emerald-300">Worker <span id="rcnt-worker" class="text-emerald-400">0</span></button>
                        <button type="button" data-role="database" class="c-role-btn rounded-md px-2.5 py-1 text-slate-400 hover:text-amber-300">Database <span id="rcnt-database" class="text-amber-400">0</span></button>
                    </div>
                </div>

                <div class="flex flex-wrap items-center gap-2">
                    <select id="c-srv-filter" class="rounded-lg border border-[#18233a] bg-[#070b15] px-2.5 py-1.5 font-mono text-xs text-slate-200 focus:border-indigo-500/50 focus:outline-none">
                        <option value="all">Semua Server</option>
                    </select>
                    <div class="relative">
                        <svg class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-500" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                            <path stroke-linecap="round" stroke-linejoin="round" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
                        </svg>
                        <input id="c-search" type="text" placeholder="Cari project atau container..."
                            class="w-52 rounded-lg border border-[#18233a] bg-[#070b15] py-1.5 pl-8 pr-3 text-xs text-slate-200 placeholder-slate-500 focus:border-indigo-500/50 focus:outline-none">
                    </div>
                    <button type="button" id="c-refresh-btn" class="rounded-lg border border-[#18233a] bg-[#070b15] px-2.5 py-1.5 font-mono text-[11px] text-slate-300 hover:text-white">↻</button>
                    <a href="/templates" data-link class="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3.5 py-1.5 text-xs font-semibold text-white transition hover:bg-indigo-500">
                        <span>Compose</span>
                        <span class="text-[10px]">▾</span>
                    </a>
                </div>
            </div>

            <!-- Hostinger Accordion Project List -->
            <div id="c-hostinger-view" class="space-y-3"></div>

            <!-- Compact Table View -->
            <div id="c-table-view" class="hidden overflow-hidden rounded-xl border border-[#172238] bg-[#080d19]">
                <div class="overflow-x-auto">
                    <table class="w-full text-left text-xs">
                        <thead class="border-b border-[#162035] bg-[#0b1222] font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">
                            <tr>
                                <th class="px-4 py-3">Container · Project</th>
                                <th class="px-4 py-3">Lapisan</th>
                                <th class="px-4 py-3">Status</th>
                                <th class="px-4 py-3">CPU</th>
                                <th class="px-4 py-3">RAM</th>
                                <th class="px-4 py-3">Traffic Masuk / Keluar</th>
                                <th class="px-4 py-3">Port</th>
                                <th class="px-4 py-3 text-right">Aksi</th>
                            </tr>
                        </thead>
                        <tbody id="c-table-body" class="divide-y divide-[#131d31]"></tbody>
                    </table>
                </div>
            </div>
        </section>

        <!-- Bottom Proxy / HTTPS Banner (Hostinger style) -->
        <div id="c-proxy-banner" class="flex flex-col gap-3 rounded-2xl border border-[#1a253d] bg-[#0a101d] px-5 py-4 sm:flex-row sm:items-center sm:justify-between">
            <div class="space-y-1.5">
                <div class="text-sm font-semibold text-white">Aktifkan HTTPS &amp; Reverse Proxy untuk project Docker Anda</div>
                <div class="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-slate-400">
                    <span class="inline-flex items-center gap-1.5"><span class="text-emerald-400">✓</span> Routing domain otomatis</span>
                    <span class="inline-flex items-center gap-1.5"><span class="text-emerald-400">✓</span> Pengarahan port Frontend &amp; Backend</span>
                    <span class="inline-flex items-center gap-1.5"><span class="text-emerald-400">✓</span> Proteksi HTTPS TLS</span>
                </div>
            </div>
            <div class="flex items-center gap-2 shrink-0">
                <a href="/proxy" data-link class="rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-indigo-500">Kelola Proxy</a>
                <button type="button" id="c-close-banner" class="rounded-lg p-1.5 text-slate-500 hover:bg-[#131f38] hover:text-slate-200" title="Tutup">✕</button>
            </div>
        </div>
    </div>`;

    const logsModal = createLogsModal(root);

    const renderRoleSelector = (c) => {
        const current = c.role || 'backend';
        const meta = getRoleMeta(current);
        if (!isOperatorOrAbove()) return roleBadgeHtml(current);
        return `<select data-cname="${escapeHtml(c.name)}" class="c-role-select cursor-pointer rounded border px-1.5 py-0.5 font-mono text-[10px] font-semibold uppercase tracking-wide focus:outline-none ${meta.pill}" title="Ubah kategori Frontend / Backend / Database / Worker">
            <option value="frontend" ${current === 'frontend' ? 'selected' : ''} class="bg-[#080d1a] text-cyan-300">Frontend</option>
            <option value="backend" ${current === 'backend' ? 'selected' : ''} class="bg-[#080d1a] text-indigo-300">Backend</option>
            <option value="worker" ${current === 'worker' ? 'selected' : ''} class="bg-[#080d1a] text-emerald-300">Worker</option>
            <option value="database" ${current === 'database' ? 'selected' : ''} class="bg-[#080d1a] text-amber-300">Database</option>
            <option value="auto" class="bg-[#080d1a] text-slate-400">↺ Auto</option>
        </select>`;
    };

    const sortContainersByTier = (items) => {
        const rank = { frontend: 0, backend: 1, database: 2, worker: 3 };
        return [...items].sort((a, b) => {
            const ra = rank[a.role] ?? 9;
            const rb = rank[b.role] ?? 9;
            if (ra !== rb) return ra - rb;
            return String(a.name).localeCompare(String(b.name));
        });
    };

    function bindInteractiveHandlers(containerEl) {
        containerEl.querySelectorAll('.c-proj-toggle').forEach((btn) => {
            btn.addEventListener('click', () => {
                const proj = btn.dataset.proj;
                const curr = expandedProjects.has(proj) ? expandedProjects.get(proj) : true;
                expandedProjects.set(proj, !curr);
                draw();
            });
        });

        containerEl.querySelectorAll('.c-menu-btn').forEach((btn) => {
            btn.addEventListener('click', (e) => {
                e.stopPropagation();
                const proj = btn.dataset.proj;
                openMenuProject = openMenuProject === proj ? null : proj;
                draw();
            });
        });

        containerEl.querySelectorAll('.c-proj-act').forEach((btn) => {
            btn.addEventListener('click', async () => {
                const projKey = btn.dataset.proj;
                const act = btn.dataset.act;
                openMenuProject = null;
                const items = (payload?.containers || []).filter(
                    (c) => `${c.server_id || 1}::${c.project || (c.name.includes('-') ? c.name.split('-')[0] : 'standalone')}` === projKey,
                );
                const projLabel = items[0]?.project || projKey;
                if (act === 'remove') {
                    const ok = await confirmAction({
                        title: `Hapus Project "${projLabel}"?`,
                        message: `Semua ${items.length} container di project "${projLabel}" akan dihentikan dan dihapus permanen (docker rm -f).`,
                        confirmText: 'Ya, Hapus Semua',
                        danger: true,
                    });
                    if (!ok) {
                        draw();
                        return;
                    }
                }
                const results = await Promise.all(
                    items.map((c) => ContainersService.action(c.server_id || 1, c.id, act, c.runtime)),
                );
                const failed = results.filter((r) => r && r.ok === false);
                if (failed.length) {
                    toastError(failed[0].message || 'Sebagian aksi project gagal');
                } else {
                    const verb = act === 'remove' ? 'dihapus' : `di-${act}`;
                    toastSuccess(`${items.length} container pada project "${projLabel}" berhasil ${verb}.`);
                }
                await refresh();
            });
        });

        containerEl.querySelectorAll('.c-act-btn').forEach((btn) => {
            btn.addEventListener('click', async () => {
                const act = btn.dataset.act;
                const cname = btn.dataset.cname || btn.dataset.cid;
                if (act === 'remove') {
                    const ok = await confirmAction({
                        title: 'Hapus Container?',
                        message: `Container "${cname}" akan dihentikan dan dihapus permanen (docker rm -f).`,
                        confirmText: 'Hapus Container',
                        danger: true,
                    });
                    if (!ok) return;
                }
                btn.disabled = true;
                try {
                    const res = await ContainersService.action(btn.dataset.sid, btn.dataset.cid, act, btn.dataset.rt);
                    if (res && res.ok === false) {
                        toastError(res.message || `Gagal ${act} container ${cname}`);
                    } else {
                        const verb = act === 'remove' ? 'berhasil dihapus' : (act === 'start' ? 'berhasil dijalankan' : (act === 'stop' ? 'berhasil dihentikan' : 'berhasil di-restart'));
                        toastSuccess(`Container "${cname}" ${verb}.`);
                    }
                } finally {
                    await refresh();
                }
            });
        });

        containerEl.querySelectorAll('.c-log-btn').forEach((btn) => {
            btn.addEventListener('click', () => {
                logsModal.open(btn.dataset.lsid, btn.dataset.lrt, btn.dataset.lcid, btn.dataset.lname);
            });
        });

        containerEl.querySelectorAll('.c-role-select').forEach((sel) => {
            sel.addEventListener('change', async () => {
                sel.disabled = true;
                try {
                    await ContainersService.setRole(sel.dataset.cname, sel.value);
                    const lbl = sel.value === 'auto' ? 'Auto Detect' : sel.value.toUpperCase();
                    toastSuccess(`Layer "${sel.dataset.cname}" berhasil diubah ke ${lbl}.`, 'Layer Diperbarui');
                    await refresh();
                } catch {
                    sel.disabled = false;
                }
            });
        });
    }

    function renderDetailContainerCard(c) {
        const isRunning = c.state === 'running';
        const role = c.role || 'backend';
        const meta = getRoleMeta(role);
        const portLinks = extractExposedPortLinks(c.ports, role);
        const cpuStr = typeof c.cpu_percent === 'number' ? `${c.cpu_percent.toFixed(c.cpu_percent >= 10 ? 1 : 2).replace(/\.00$/, '')}%` : (isRunning ? '0%' : '-');
        const ramStr = c.memory_usage || (isRunning ? '0 MB' : '-');
        const rxStr = c.net_rx || (isRunning ? '0 B' : '-');
        const txStr = c.net_tx || (isRunning ? '0 B' : '-');

        const portsHtml = portLinks.map((p) => p.clickable
            ? `<a href="${escapeHtml(p.url)}" target="_blank" rel="noopener" class="inline-flex items-center gap-1 text-indigo-300 hover:text-cyan-300 hover:underline">${escapeHtml(p.label)} <span>↗</span></a>`
            : `<span class="text-slate-400">${escapeHtml(p.label)}</span>`
        ).join('');

        return `
        <div class="rounded-xl border ${meta.laneBorder} bg-[#0b1222] p-4 flex flex-col justify-between transition hover:border-slate-500/50">
            <div>
                <!-- Card Top: Name + Running pill -->
                <div class="flex items-start justify-between gap-2">
                    <div class="min-w-0">
                        <div class="truncate text-sm font-semibold text-white" title="${escapeHtml(c.name)}">${escapeHtml(c.name)}</div>
                        <div class="mt-1 flex flex-wrap items-center gap-1.5">
                            ${renderRoleSelector(c)}
                            <span class="truncate font-mono text-[10px] text-slate-500">${escapeHtml(c.image)}</span>
                        </div>
                    </div>
                    <span class="shrink-0 rounded-full border px-2.5 py-0.5 font-mono text-[10px] font-medium ${isRunning ? 'border-emerald-500/45 bg-emerald-500/10 text-emerald-400' : 'border-slate-600/50 bg-slate-800/40 text-slate-400'}">
                        ${isRunning ? 'Running' : escapeHtml(c.state)}
                    </span>
                </div>

                <!-- Card Action Links: Ports + Terminal + Logs + Controls -->
                <div class="mt-3 flex flex-wrap items-center justify-between gap-2 font-mono text-[11px]">
                    <div class="flex flex-wrap items-center gap-3">
                        ${portsHtml}
                        <a href="/terminal?host=${c.server_id || 1}" data-link class="inline-flex items-center gap-1 text-indigo-300 hover:text-white hover:underline">
                            <span>Terminal</span><span>↗</span>
                        </a>
                        <button type="button" data-lsid="${c.server_id || 1}" data-lcid="${escapeHtml(c.id)}" data-lrt="${escapeHtml(c.runtime)}" data-lname="${escapeHtml(c.name)}" class="c-log-btn text-cyan-400 hover:text-cyan-200 hover:underline">
                            Logs
                        </button>
                    </div>
                    ${isOperatorOrAbove() ? `
                        <div class="inline-flex items-center gap-0.5 text-slate-500">
                            <button type="button" title="Start" data-act="start" data-cname="${escapeHtml(c.name)}" data-sid="${c.server_id || 1}" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="c-act-btn rounded p-1 hover:bg-emerald-500/15 hover:text-emerald-300">▶</button>
                            <button type="button" title="Restart" data-act="restart" data-cname="${escapeHtml(c.name)}" data-sid="${c.server_id || 1}" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="c-act-btn rounded p-1 hover:bg-amber-500/15 hover:text-amber-300">↻</button>
                            <button type="button" title="Stop" data-act="stop" data-cname="${escapeHtml(c.name)}" data-sid="${c.server_id || 1}" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="c-act-btn rounded p-1 hover:bg-rose-500/15 hover:text-rose-300">■</button>
                            <button type="button" title="Hapus Container" data-act="remove" data-cname="${escapeHtml(c.name)}" data-sid="${c.server_id || 1}" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="c-act-btn rounded p-1 hover:bg-rose-500/20 hover:text-rose-400">🗑</button>
                        </div>
                    ` : ''}
                </div>
            </div>

            <!-- 4-Row Hostinger Resource Metrics -->
            <div class="mt-4 space-y-2 border-t border-[#162035] pt-3 text-xs">
                <div class="flex items-center justify-between">
                    <span class="text-slate-400">CPU</span>
                    <span class="font-mono font-medium text-slate-100 tabular-nums">${escapeHtml(cpuStr)}</span>
                </div>
                <div class="flex items-center justify-between">
                    <span class="text-slate-400">RAM</span>
                    <span class="font-mono font-medium text-slate-100 tabular-nums">${escapeHtml(ramStr)}</span>
                </div>
                <div class="flex items-center justify-between">
                    <span class="text-slate-400">Traffic masuk</span>
                    <span class="font-mono font-medium text-slate-100 tabular-nums">${escapeHtml(rxStr)}</span>
                </div>
                <div class="flex items-center justify-between">
                    <span class="text-slate-400">Traffic keluar</span>
                    <span class="font-mono font-medium text-slate-100 tabular-nums">${escapeHtml(txStr)}</span>
                </div>
            </div>
        </div>`;
    }

    function renderHostingerView(filtered) {
        const host = root.querySelector('#c-hostinger-view');
        if (!filtered.length) {
            host.innerHTML = `<div class="rounded-xl border border-dashed border-[#172238] bg-[#080d19] px-4 py-12 text-center font-mono text-xs text-slate-500">Tidak ada project atau container yang sesuai filter.</div>`;
            return;
        }

        const groups = new Map();
        for (const c of filtered) {
            const proj = c.project || (c.name.includes('-') ? c.name.split('-')[0] : 'standalone');
            const key = `${c.server_id || 1}::${proj}`;
            if (!groups.has(key)) groups.set(key, { proj, serverName: c.server_name || `Host #${c.server_id || 1}`, items: [] });
            groups.get(key).items.push(c);
        }

        const colHeader = `
        <div class="hidden md:grid md:grid-cols-12 items-center px-3 py-2 text-[11px] font-medium text-slate-400 border-b border-[#162035]">
            <div class="col-span-3">Nama project</div>
            <div class="col-span-2">Status</div>
            <div class="col-span-2">Akses</div>
            <div class="col-span-3">Lapisan Service</div>
            <div class="col-span-2 text-right">Aksi</div>
        </div>`;

        const rowsHtml = Array.from(groups.entries()).map(([projKey, grp]) => {
            const proj = grp.proj;
            const items = sortContainersByTier(grp.items);
            const running = items.filter((i) => i.state === 'running').length;
            const isExpanded = expandedProjects.has(projKey) ? expandedProjects.get(projKey) : true;
            const allActive = running === items.length && items.length > 0;

            const webApp = items.find((i) => i.role === 'frontend' && extractHostPortUrl(i.ports, i.role))
                || items.find((i) => extractHostPortUrl(i.ports, i.role));
            const openUrl = webApp ? extractHostPortUrl(webApp.ports, webApp.role) : null;
            const hostId = items[0]?.server_id || 1;

            const byRole = { frontend: 0, backend: 0, database: 0, worker: 0 };
            for (const i of items) byRole[i.role] = (byRole[i.role] || 0) + 1;
            const tierPills = ROLE_ORDER
                .filter((r) => byRole[r] > 0)
                .map((r) => {
                    const m = getRoleMeta(r);
                    return `<span class="inline-flex items-center gap-1 rounded border px-1.5 py-0.5 font-mono text-[10px] ${m.pill}">${byRole[r]} ${m.label}</span>`;
                }).join(' ');

            return `
            <div class="rounded-xl border border-[#18243d] bg-[#080d19]/70">
                <!-- Project Row -->
                <div class="grid grid-cols-1 gap-3 px-3.5 py-3.5 md:grid-cols-12 md:items-center">
                    <div class="md:col-span-3 flex items-center gap-3">
                        <button type="button" data-proj="${escapeHtml(projKey)}" class="c-proj-toggle flex h-7 w-7 items-center justify-center rounded-md text-slate-400 hover:bg-[#131f38] hover:text-white" title="Expand / Collapse Detail Container">
                            <svg class="h-4 w-4 transition-transform ${isExpanded ? '' : 'rotate-180'}" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                                <path stroke-linecap="round" stroke-linejoin="round" d="M5 15l7-7 7 7" />
                            </svg>
                        </button>
                        <div>
                            <div class="text-sm font-semibold text-white">${escapeHtml(proj)}</div>
                            <div class="text-[11px] text-slate-500">${items.length} container · <span class="text-cyan-400/90">${escapeHtml(grp.serverName)}</span></div>
                        </div>
                    </div>

                    <div class="md:col-span-2 flex items-center gap-2 text-xs">
                        <span class="inline-flex h-4 w-4 items-center justify-center rounded-full text-[10px] ${allActive ? 'bg-emerald-500 text-slate-950 font-bold' : (running > 0 ? 'bg-amber-500 text-slate-950 font-bold' : 'bg-slate-700 text-slate-300')}">
                            ${allActive ? '✓' : '•'}
                        </span>
                        <span class="${allActive ? 'text-slate-200' : (running > 0 ? 'text-amber-300' : 'text-slate-400')}">
                            ${allActive ? 'Aktif' : (running > 0 ? `Sebagian (${running}/${items.length})` : 'Berhenti')}
                        </span>
                    </div>

                    <div class="md:col-span-2 flex flex-col items-start gap-0.5 font-mono text-xs">
                        ${openUrl
                            ? `<a href="${escapeHtml(openUrl.url)}" target="_blank" rel="noopener" class="inline-flex items-center gap-1 text-indigo-300 hover:text-cyan-300 hover:underline">Buka <span class="text-[10px]">↗</span></a>`
                            : '<span class="text-slate-600 text-[11px]">internal only</span>'}
                        <a href="/terminal?host=${hostId}" data-link class="inline-flex items-center gap-1 text-indigo-300 hover:text-white hover:underline">Terminal <span class="text-[10px]">⌄</span></a>
                    </div>

                    <div class="md:col-span-3 flex flex-wrap items-center gap-1">
                        ${tierPills}
                    </div>

                    <div class="md:col-span-2 relative flex items-center justify-end gap-2">
                        <button type="button" data-proj="${escapeHtml(projKey)}" class="c-proj-toggle rounded-lg border border-[#22314f] bg-[#0c1426] px-3.5 py-1.5 text-xs font-medium text-slate-200 transition hover:border-indigo-500/50 hover:text-white">
                            ${isExpanded ? 'Tutup' : 'Kelola'}
                        </button>
                        ${isOperatorOrAbove() ? `
                            <button type="button" data-proj="${escapeHtml(projKey)}" class="c-menu-btn flex h-8 w-8 items-center justify-center rounded-lg border border-[#22314f] bg-[#0c1426] text-slate-300 hover:border-slate-500 hover:text-white" title="Opsi Project">⋮</button>
                            ${openMenuProject === projKey ? `
                                <div class="absolute right-0 top-10 z-20 w-44 rounded-lg border border-[#22314f] bg-[#0c1426] p-1 font-mono text-[11px] shadow-xl">
                                    <button type="button" data-proj="${escapeHtml(projKey)}" data-act="start" class="c-proj-act w-full rounded px-2.5 py-1.5 text-left text-emerald-300 hover:bg-[#16233d]">▶ Start All</button>
                                    <button type="button" data-proj="${escapeHtml(projKey)}" data-act="restart" class="c-proj-act w-full rounded px-2.5 py-1.5 text-left text-amber-300 hover:bg-[#16233d]">↻ Restart All</button>
                                    <button type="button" data-proj="${escapeHtml(projKey)}" data-act="stop" class="c-proj-act w-full rounded px-2.5 py-1.5 text-left text-rose-300 hover:bg-[#16233d]">■ Stop All</button>
                                    <div class="my-1 border-t border-[#1b2944]"></div>
                                    <button type="button" data-proj="${escapeHtml(projKey)}" data-act="remove" class="c-proj-act w-full rounded px-2.5 py-1.5 text-left text-rose-400 hover:bg-rose-500/15">🗑 Hapus Project</button>
                                </div>
                            ` : ''}
                        ` : ''}
                    </div>
                </div>

                <!-- Expanded Detail Container Drawer -->
                ${isExpanded ? `
                    <div class="border-t border-[#162035] bg-[#070b15] p-4 sm:p-5 rounded-b-xl space-y-3.5">
                        <div class="flex flex-wrap items-center justify-between gap-2">
                            <span class="text-xs font-medium text-slate-400">Detail Container</span>
                            <span class="font-mono text-[11px] text-slate-500">Diurutkan: Frontend → Backend → Database → Worker</span>
                        </div>
                        <div class="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
                            ${items.map((c) => renderDetailContainerCard(c)).join('')}
                        </div>
                    </div>
                ` : ''}
            </div>`;
        }).join('');

        host.innerHTML = `${colHeader}${rowsHtml}`;
        bindInteractiveHandlers(host);
    }

    function renderTableView(filtered) {
        const tbody = root.querySelector('#c-table-body');
        const ordered = sortContainersByTier(filtered);
        tbody.innerHTML = ordered.length
            ? ordered.map((c) => {
                const isRunning = c.state === 'running';
                const proj = c.project || (c.name.includes('-') ? c.name.split('-')[0] : 'standalone');
                const cpuStr = typeof c.cpu_percent === 'number' ? `${c.cpu_percent.toFixed(2)}%` : '-';
                const ramStr = c.memory_usage || '-';
                const trafficStr = (c.net_rx || c.net_tx) ? `${c.net_rx || '0 B'} / ${c.net_tx || '0 B'}` : '-';
                const portLinks = extractExposedPortLinks(c.ports, c.role);
                const portHtml = portLinks.length
                    ? portLinks.map((p) => p.clickable
                        ? `<a href="${escapeHtml(p.url)}" target="_blank" rel="noopener" class="text-indigo-300 hover:underline">${escapeHtml(p.label)} ↗</a>`
                        : `<span class="text-slate-400">${escapeHtml(p.label)}</span>`).join(' ')
                    : '<span class="text-slate-600">-</span>';

                return `<tr class="transition hover:bg-[#0f182c]/70">
                    <td class="px-4 py-3">
                        <div class="font-medium text-white">${escapeHtml(c.name)}</div>
                        <div class="mt-0.5 font-mono text-[11px] text-slate-500">${escapeHtml(proj)} · ${escapeHtml(c.image)}</div>
                    </td>
                    <td class="px-4 py-3 whitespace-nowrap">${renderRoleSelector(c)}</td>
                    <td class="px-4 py-3 whitespace-nowrap font-mono text-[11px]">
                        <span class="rounded-full border px-2 py-0.5 ${isRunning ? 'border-emerald-500/40 bg-emerald-500/10 text-emerald-400' : 'border-slate-600/50 text-slate-400'}">${isRunning ? 'Running' : escapeHtml(c.state)}</span>
                    </td>
                    <td class="px-4 py-3 font-mono text-[11px] text-slate-200 tabular-nums">${escapeHtml(cpuStr)}</td>
                    <td class="px-4 py-3 font-mono text-[11px] text-slate-200 tabular-nums">${escapeHtml(ramStr)}</td>
                    <td class="px-4 py-3 font-mono text-[11px] text-slate-300 tabular-nums">${escapeHtml(trafficStr)}</td>
                    <td class="px-4 py-3 font-mono text-[11px] whitespace-nowrap">${portHtml}</td>
                    <td class="px-4 py-3 text-right whitespace-nowrap font-mono">
                        <button type="button" data-lsid="${c.server_id || 1}" data-lcid="${escapeHtml(c.id)}" data-lrt="${escapeHtml(c.runtime)}" data-lname="${escapeHtml(c.name)}" class="c-log-btn rounded px-2 py-1 text-cyan-400 hover:bg-[#16233d]">Logs</button>
                        ${isOperatorOrAbove() ? `
                            <button type="button" title="Restart" data-act="restart" data-cname="${escapeHtml(c.name)}" data-sid="${c.server_id || 1}" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="c-act-btn rounded p-1 text-amber-300 hover:bg-[#16233d]">↻</button>
                            <button type="button" title="${isRunning ? 'Stop' : 'Start'}" data-act="${isRunning ? 'stop' : 'start'}" data-cname="${escapeHtml(c.name)}" data-sid="${c.server_id || 1}" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="c-act-btn rounded p-1 ${isRunning ? 'text-rose-300' : 'text-emerald-300'} hover:bg-[#16233d]">${isRunning ? '■' : '▶'}</button>
                            <button type="button" title="Hapus Container" data-act="remove" data-cname="${escapeHtml(c.name)}" data-sid="${c.server_id || 1}" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="c-act-btn rounded p-1 text-rose-400 hover:bg-rose-500/15">🗑</button>
                        ` : ''}
                    </td>
                </tr>`;
            }).join('')
            : `<tr><td colspan="8" class="px-4 py-12 text-center font-mono text-xs text-slate-500">Tidak ada container ditemukan.</td></tr>`;

        bindInteractiveHandlers(tbody);
    }

    function draw() {
        if (!payload) return;
        const q = (root.querySelector('#c-search').value || '').trim().toLowerCase();
        const list = payload.containers || [];
        const srvSelect = root.querySelector('#c-srv-filter');
        if (srvSelect) {
            const seenSrvs = new Map();
            for (const c of list) {
                const sid = String(c.server_id || 1);
                if (!seenSrvs.has(sid)) seenSrvs.set(sid, c.server_name || `Host #${sid}`);
            }
            const opts = ['<option value="all">Semua Server (' + seenSrvs.size + ')</option>'];
            for (const [sid, sname] of seenSrvs.entries()) {
                opts.push(`<option value="${escapeHtml(sid)}" ${serverFilter === sid ? 'selected' : ''}>${escapeHtml(sname)}</option>`);
            }
            srvSelect.innerHTML = opts.join('');
        }

        const serverScoped = serverFilter === 'all' ? list : list.filter((c) => String(c.server_id || 1) === serverFilter);
        const byRole = {
            frontend: serverScoped.filter((c) => c.role === 'frontend').length,
            backend: serverScoped.filter((c) => c.role === 'backend').length,
            worker: serverScoped.filter((c) => c.role === 'worker').length,
            database: serverScoped.filter((c) => c.role === 'database').length,
        };
        const projectCount = new Set(serverScoped.map((c) => `${c.server_id || 1}::${c.project || 'standalone'}`)).size;
        const runningCount = serverScoped.filter((c) => c.state === 'running').length;

        root.querySelector('#c-subtitle').textContent = `${projectCount} project docker · ${runningCount}/${serverScoped.length} container running · ${byRole.frontend || 0} frontend · ${(byRole.backend || 0) + (byRole.worker || 0)} backend/worker · ${byRole.database || 0} database`;
        root.querySelector('#rcnt-all').textContent = serverScoped.length;
        root.querySelector('#rcnt-frontend').textContent = byRole.frontend || 0;
        root.querySelector('#rcnt-backend').textContent = byRole.backend || 0;
        root.querySelector('#rcnt-worker').textContent = byRole.worker || 0;
        root.querySelector('#rcnt-database').textContent = byRole.database || 0;

        const filtered = serverScoped.filter((c) => {
            if (roleFilter !== 'all' && (c.role || 'backend') !== roleFilter) return false;
            if (q && !`${c.name} ${c.server_name || ''} ${c.image} ${c.project || ''} ${c.role || ''} ${c.compose_service || ''} ${(c.ports || []).join(' ')}`.toLowerCase().includes(q)) {
                return false;
            }
            return true;
        });

        const hostView = root.querySelector('#c-hostinger-view');
        const tableView = root.querySelector('#c-table-view');
        if (viewMode === 'hostinger') {
            hostView.classList.remove('hidden');
            tableView.classList.add('hidden');
            renderHostingerView(filtered);
        } else {
            hostView.classList.add('hidden');
            tableView.classList.remove('hidden');
            renderTableView(filtered);
        }

        const banner = root.querySelector('#c-proxy-banner');
        if (banner) banner.classList.toggle('hidden', !showProxyBanner);
    }

    async function refresh() {
        try {
            payload = await ContainersService.listAll();
            draw();
        } catch {}
    }

    root.querySelectorAll('.c-view-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
            viewMode = btn.dataset.view;
            root.querySelectorAll('.c-view-btn').forEach((b) => {
                b.className = b === btn
                    ? 'c-view-btn rounded px-2.5 py-1 bg-indigo-500/20 text-indigo-200 border border-indigo-500/30'
                    : 'c-view-btn rounded px-2.5 py-1 text-slate-400 hover:text-slate-200 border border-transparent';
            });
            draw();
        });
    });

    root.querySelectorAll('.c-role-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
            roleFilter = btn.dataset.role;
            root.querySelectorAll('.c-role-btn').forEach((b) => {
                b.className = b === btn
                    ? 'c-role-btn rounded-md px-2.5 py-1 bg-[#131f38] text-white'
                    : 'c-role-btn rounded-md px-2.5 py-1 text-slate-400 hover:text-slate-200';
            });
            draw();
        });
    });

    const onDocClick = () => {
        if (openMenuProject !== null) {
            openMenuProject = null;
            draw();
        }
    };
    document.addEventListener('click', onDocClick);

    root.querySelector('#c-srv-filter')?.addEventListener('change', (e) => {
        serverFilter = e.target.value;
        draw();
    });
    root.querySelector('#c-search').addEventListener('input', draw);
    root.querySelector('#c-refresh-btn').addEventListener('click', refresh);
    root.querySelector('#c-close-banner').addEventListener('click', () => {
        showProxyBanner = false;
        draw();
    });

    let lastWsRefresh = 0;
    ws = WsService.connectTelemetry((evt) => {
        try {
            const msg = JSON.parse(evt.data);
            if (msg?.type === 'telemetry') {
                const now = Date.now();
                if (now - lastWsRefresh > 2000) {
                    lastWsRefresh = now;
                    refresh();
                }
            } else if (msg?.type === 'container_event') {
                refresh();
            }
        } catch {}
    });

    refresh();
    timer = setInterval(refresh, 3000);
    return () => {
        document.removeEventListener('click', onDocClick);
        logsModal.destroy();
        if (timer) clearInterval(timer);
        if (ws) ws.close();
    };
}
