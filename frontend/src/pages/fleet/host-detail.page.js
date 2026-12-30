import { isAdmin, isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml, formatBytes, formatDuration } from '../../core/format.js';
import { confirmAction, toastError, toastSuccess } from '../../core/notify.js';
import { FleetService } from '../../services/fleet.service.js';
import { ContainersService } from '../../services/containers.service.js';
import { AutomationService } from '../../services/automation.service.js';
import { WsService } from '../../services/ws.service.js';
import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';

export function renderHostDetailPage(root, serverId, { navigate, newToken }) {
    let termWs = null;
    let liveWs = null;
    let reconnectTimer = null;
    let timer = null;
    let destroyed = false;
    let historyList = [];

    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div>
                <div class="flex items-center gap-2 font-mono text-xs text-slate-500">
                    <a href="/hosts" data-link class="hover:text-cyan-400">&larr; hosts</a>
                    <span>/</span>
                    <span id="hd-status" class="rounded-full border border-[#1a253c] bg-[#0a101d] px-2.5 py-0.5 text-[10px] uppercase text-slate-300">loading</span>
                </div>
                <h1 id="hd-name" class="mt-1.5 text-2xl font-semibold tracking-tight text-white">Host #${escapeHtml(serverId)}</h1>
                <p id="hd-meta" class="mt-1 font-mono text-xs text-slate-400"></p>
            </div>
            <div class="flex items-center gap-2">
                ${isOperatorOrAbove() ? `<button type="button" id="hd-diag-btn" class="rounded-md border border-cyan-500/30 bg-cyan-500/15 px-3 py-1.5 font-mono text-xs text-cyan-300 hover:bg-cyan-500/25">Run Diagnostics</button>` : ''}
                ${isAdmin() ? `<button type="button" id="hd-del-btn" class="rounded-md border border-rose-500/30 bg-rose-500/10 px-3 py-1.5 font-mono text-xs text-rose-300 hover:bg-rose-500/20">Delete</button>` : ''}
            </div>
        </div>

        ${newToken ? `
        <div class="rounded-lg border border-emerald-500/35 bg-emerald-500/10 p-4">
            <div class="font-mono text-xs font-semibold text-emerald-300">Agent Token Generated (shown once)</div>
            <pre class="mt-2 overflow-x-auto rounded border border-[#162035] bg-[#060a14] p-3 font-mono text-xs text-emerald-300">cargo run -p monitoring-agent -- --server-url ${window.location.origin} --token ${escapeHtml(newToken)} --interval 1</pre>
        </div>` : ''}

        <div class="flex gap-6 border-b border-[#162035] font-mono text-xs">
            <button type="button" data-tab="metrics" class="hd-tab -mb-px border-b-2 border-cyan-400 pb-2.5 text-white">System Monitoring</button>
            <button type="button" data-tab="containers" class="hd-tab -mb-px border-b-2 border-transparent pb-2.5 text-slate-500 hover:text-slate-200">Containers</button>
            ${isOperatorOrAbove() ? `<button type="button" data-tab="terminal" class="hd-tab -mb-px border-b-2 border-transparent pb-2.5 text-slate-500 hover:text-slate-200">Web Terminal</button>` : ''}
        </div>

        <div id="hd-tab-metrics" class="hd-panel space-y-5">
            <div class="grid grid-cols-2 gap-3 lg:grid-cols-5">
                <div class="rounded-lg border border-dashed border-fuchsia-500/30 bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">GPU</div><div id="hd-gpu" class="mt-1.5 font-mono text-2xl font-semibold text-fuchsia-400 tabular-nums">N/A</div><div id="hd-gpu-sub" class="mt-1 truncate font-mono text-[11px] text-slate-500">-</div></div>
                <div class="rounded-lg border border-dashed border-cyan-500/30 bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">CPU</div><div id="hd-cpu" class="mt-1.5 font-mono text-2xl font-semibold text-cyan-400 tabular-nums">0%</div><div id="hd-load" class="mt-1 font-mono text-[11px] text-slate-500">-</div></div>
                <div class="rounded-lg border border-dashed border-violet-500/30 bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">RAM / Memory</div><div id="hd-mem" class="mt-1.5 font-mono text-2xl font-semibold text-emerald-400 tabular-nums">0%</div><div id="hd-mem-b" class="mt-1 font-mono text-[11px] text-slate-500">-</div></div>
                <div class="rounded-lg border border-dashed border-amber-500/30 bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Storage</div><div id="hd-disk" class="mt-1.5 font-mono text-2xl font-semibold text-amber-300 tabular-nums">0%</div><div id="hd-up" class="mt-1 font-mono text-[11px] text-slate-500">Uptime: -</div></div>
                <div class="rounded-lg border border-dashed border-emerald-500/30 bg-[#0a101d] px-4 py-3.5"><div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Network I/O</div><div id="hd-net" class="mt-1.5 font-mono text-base font-semibold text-white tabular-nums">↓ 0 / ↑ 0</div><div id="hd-seen" class="mt-1.5 font-mono text-[11px] text-slate-500">WS Live · 1s</div></div>
            </div>

            <div class="grid gap-5 lg:grid-cols-12">
                <div class="rounded-lg border border-[#172238] bg-[#090f1d] p-5 lg:col-span-7">
                    <div class="mb-3 flex items-center justify-between font-mono text-[11px] text-slate-400">
                        <span class="font-semibold uppercase tracking-widest">Real-Time GPU, CPU &amp; RAM History</span>
                        <span class="space-x-3"><span class="text-fuchsia-400">● GPU</span><span class="text-cyan-400">● CPU</span><span class="text-emerald-400">● RAM</span></span>
                    </div>
                    <svg id="hd-chart" viewBox="0 0 600 180" class="h-44 w-full"></svg>
                </div>
                <div class="rounded-lg border border-[#172238] bg-[#090f1d] p-5 lg:col-span-5">
                    <div class="mb-3 font-mono text-[11px] font-semibold uppercase tracking-widest text-slate-400">Disk Partitions</div>
                    <div id="hd-disks" class="space-y-3 text-xs"></div>
                </div>
            </div>

            <div class="grid gap-5 lg:grid-cols-2">
                <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
                    <div class="border-b border-[#162035] bg-[#0b1222] px-4 py-3 font-mono text-[10px] uppercase tracking-widest text-slate-500">Top Processes</div>
                    <table class="w-full text-left text-xs"><tbody id="hd-procs" class="divide-y divide-[#131d31] font-mono"></tbody></table>
                </div>
                <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
                    <div class="border-b border-[#162035] bg-[#0b1222] px-4 py-3 font-mono text-[10px] uppercase tracking-widest text-slate-500">Services</div>
                    <div id="hd-services" class="space-y-1.5 p-4 text-xs"></div>
                </div>
            </div>
        </div>

        <div id="hd-tab-containers" class="hd-panel hidden overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
            <table class="w-full text-left text-xs">
                <thead class="border-b border-[#162035] bg-[#0b1222] font-mono text-[10px] uppercase text-slate-500">
                    <tr><th class="px-4 py-3">Name</th><th class="px-4 py-3">State</th><th class="px-4 py-3">Image</th><th class="px-4 py-3 text-right">Actions</th></tr>
                </thead>
                <tbody id="hd-containers" class="divide-y divide-[#131d31]"></tbody>
            </table>
        </div>

        <div id="hd-tab-terminal" class="hd-panel hidden rounded-lg border border-[#172238] bg-[#090f1d] p-4">
            <div id="hd-xterm" class="h-96 w-full overflow-hidden rounded border border-[#162035] bg-[#020617] p-2"></div>
        </div>
    </div>`;

    root.querySelectorAll('.hd-tab').forEach((btn) => {
        btn.addEventListener('click', () => {
            const tab = btn.dataset.tab;
            root.querySelectorAll('.hd-tab').forEach((b) => {
                b.className = b === btn
                    ? 'hd-tab -mb-px border-b-2 border-cyan-400 pb-2.5 text-white'
                    : 'hd-tab -mb-px border-b-2 border-transparent pb-2.5 text-slate-500 hover:text-slate-200';
            });
            root.querySelectorAll('.hd-panel').forEach((p) => p.classList.add('hidden'));
            root.querySelector(`#hd-tab-${tab}`).classList.remove('hidden');
            if (tab === 'containers') loadContainers();
            if (tab === 'terminal' && !termWs) mountTerm();
        });
    });

    function mountTerm() {
        const el = root.querySelector('#hd-xterm');
        const term = new Terminal({ cursorBlink: true, fontSize: 13, fontFamily: 'JetBrains Mono, monospace', theme: { background: '#020617', foreground: '#e2e8f0', cursor: '#22d3ee' } });
        const fit = new FitAddon();
        term.loadAddon(fit);
        term.open(el);
        fit.fit();
        termWs = WsService.connectTerminal(serverId, { onData: (d) => term.write(d) });
        term.onData((d) => termWs.readyState === WebSocket.OPEN && termWs.send(d));
    }

    async function loadContainers() {
        const data = await ContainersService.listByServer(serverId);
        const body = root.querySelector('#hd-containers');
        body.innerHTML = (data.containers || []).map((c) => `
            <tr class="hover:bg-[#0f182c]/70">
                <td class="px-4 py-3 font-medium text-white">${escapeHtml(c.name)}</td>
                <td class="px-4 py-3 font-mono text-[11px] ${c.state === 'running' ? 'text-emerald-400' : 'text-slate-400'}">● ${escapeHtml(c.state)}</td>
                <td class="px-4 py-3 font-mono text-[11px] text-cyan-400">${escapeHtml(c.image)}</td>
                <td class="px-4 py-3 text-right font-mono text-[11px]">
                    ${isOperatorOrAbove() ? `<button type="button" data-a="restart" data-cid="${escapeHtml(c.id)}" data-rt="${escapeHtml(c.runtime)}" class="hc-act rounded border border-[#1a2640] px-2 py-1 text-amber-300">Restart</button>` : ''}
                </td>
            </tr>`).join('') || '<tr><td colspan="4" class="px-4 py-8 text-center font-mono text-slate-500">No containers on this host.</td></tr>';
        body.querySelectorAll('.hc-act').forEach((b) => b.addEventListener('click', async () => {
            const res = await ContainersService.action(serverId, b.dataset.cid, b.dataset.a, b.dataset.rt);
            if (res && res.ok === false) toastError(res.message || 'Aksi container gagal');
            else toastSuccess(`Container berhasil di-${b.dataset.a}.`);
            loadContainers();
        }));
    }

    function drawChart(hist) {
        const svg = root.querySelector('#hd-chart');
        if (!hist.length) {
            svg.innerHTML = `<text x="300" y="95" text-anchor="middle" fill="#64748b" font-size="12" font-family="monospace">Waiting for telemetry snapshots...</text>`;
            return;
        }
        const pts = (key) => hist.map((p, i) => {
            const x = hist.length === 1 ? 300 : 20 + (i / (hist.length - 1)) * 560;
            const y = 165 - (Math.min(100, Math.max(0, Number(p[key] || 0))) / 100) * 145;
            return `${x.toFixed(1)},${y.toFixed(1)}`;
        }).join(' ');
        svg.innerHTML = `
            <polyline fill="none" stroke="#e879f9" stroke-width="2" points="${pts('gpu_percent')}" />
            <polyline fill="none" stroke="#22d3ee" stroke-width="2" points="${pts('cpu_percent')}" />
            <polyline fill="none" stroke="#34d399" stroke-width="2" points="${pts('memory_percent')}" />`;
    }

    async function load() {
        try {
            const d = await FleetService.serverDetail(serverId);
            const s = d.server;
            const m = s.latest_metrics || {};
            const gpu0 = (m.gpus && m.gpus[0]) || null;
            root.querySelector('#hd-name').textContent = s.name;
            root.querySelector('#hd-status').textContent = s.status;
            root.querySelector('#hd-meta').textContent = [s.hostname || 'pending', s.ip_address || 'no ip', s.os_name, s.arch].filter(Boolean).join(' · ');
            root.querySelector('#hd-gpu').textContent = gpu0 ? `${Number(gpu0.usage_percent || 0).toFixed(0)}%` : 'N/A';
            root.querySelector('#hd-gpu-sub').textContent = gpu0 ? `${gpu0.name}${gpu0.temperature_c != null ? ' · ' + gpu0.temperature_c + '°C' : ''}` : 'no GPU';
            root.querySelector('#hd-cpu').textContent = `${Number(m.cpu_percent || 0).toFixed(1)}%`;
            root.querySelector('#hd-load').textContent = m.load_avg ? `Load: ${m.load_avg.one.toFixed(2)}, ${m.load_avg.five.toFixed(2)}` : 'Load: n/a';
            root.querySelector('#hd-mem').textContent = `${Number(m.memory_percent || 0).toFixed(1)}%`;
            root.querySelector('#hd-mem-b').textContent = m.memory_total_bytes ? `${formatBytes(m.memory_used_bytes)} / ${formatBytes(m.memory_total_bytes)}` : '-';
            root.querySelector('#hd-disk').textContent = `${Number(m.disk_percent || 0).toFixed(1)}%`;
            root.querySelector('#hd-up').textContent = `Uptime: ${formatDuration(s.uptime_seconds)}`;
            root.querySelector('#hd-net').textContent = `↓ ${formatBytes(m.net_rx_bps || 0)}/s · ↑ ${formatBytes(m.net_tx_bps || 0)}/s`;
            root.querySelector('#hd-seen').textContent = `WS Live · ${s.last_seen_human}`;

            const gPct = gpu0 ? Number(gpu0.usage_percent || 0) : 0;
            historyList = (d.history || []).map((pt) => ({ ...pt, gpu_percent: pt.gpu_percent ?? gPct }));
            drawChart(historyList);

            root.querySelector('#hd-disks').innerHTML = (m.disks || []).map((dk) => `
                <div>
                    <div class="mb-1 flex justify-between font-mono text-[11px]"><span class="text-slate-200">${escapeHtml(dk.mount_point)}</span><span class="text-slate-400">${formatBytes(dk.used_bytes)} / ${formatBytes(dk.total_bytes)} (${Number(dk.usage_percent || 0).toFixed(1)}%)</span></div>
                    <div class="h-1.5 overflow-hidden rounded-full bg-[#152036]"><div class="h-full bg-amber-400" style="width:${dk.usage_percent || 0}%"></div></div>
                </div>`).join('') || '<p class="font-mono text-slate-500">No disks reported.</p>';

            root.querySelector('#hd-procs').innerHTML = (m.top_processes || []).map((p) => `
                <tr><td class="px-4 py-2 text-slate-500">${p.pid}</td><td class="px-4 py-2 text-white">${escapeHtml(p.name)}</td><td class="px-4 py-2 text-right text-cyan-400">${Number(p.cpu_percent || 0).toFixed(1)}%</td></tr>`).join('') || '<tr><td class="px-4 py-4 text-slate-500">No process snapshot.</td></tr>';

            root.querySelector('#hd-services').innerHTML = (m.services || []).map((sv) => `
                <div class="flex justify-between rounded border border-[#162035] bg-[#060a14] px-3 py-1.5 font-mono"><span>${escapeHtml(sv.name)}</span><span class="${sv.status === 'running' ? 'text-emerald-400' : 'text-slate-500'}">${escapeHtml(sv.status)}</span></div>`).join('') || '<p class="font-mono text-slate-500">No service telemetry.</p>';
        } catch {}
    }

    function connectLiveWs() {
        if (destroyed) return;
        try {
            liveWs = WsService.connectTelemetry((evt) => {
                try {
                    const msg = JSON.parse(evt.data);
                    if (msg.type === 'telemetry' && String(msg.server_id) === String(serverId)) {
                        const gpu0 = (msg.gpus && msg.gpus[0]) || null;
                        const gPct = gpu0 ? Number(gpu0.usage_percent || 0) : 0;
                        root.querySelector('#hd-status').textContent = msg.status;
                        root.querySelector('#hd-gpu').textContent = gpu0 ? `${gPct.toFixed(0)}%` : 'N/A';
                        root.querySelector('#hd-gpu-sub').textContent = gpu0 ? `${gpu0.name}${gpu0.temperature_c != null ? ' · ' + gpu0.temperature_c + '°C' : ''}` : 'no GPU';
                        root.querySelector('#hd-cpu').textContent = `${Number(msg.cpu_percent || 0).toFixed(1)}%`;
                        root.querySelector('#hd-load').textContent = `Load: ${Number(msg.load_one || 0).toFixed(2)}`;
                        root.querySelector('#hd-mem').textContent = `${Number(msg.memory_percent || 0).toFixed(1)}%`;
                        root.querySelector('#hd-mem-b').textContent = msg.memory_total_bytes ? `${formatBytes(msg.memory_used_bytes)} / ${formatBytes(msg.memory_total_bytes)}` : '-';
                        root.querySelector('#hd-disk').textContent = `${Number(msg.disk_percent || 0).toFixed(1)}%`;
                        root.querySelector('#hd-up').textContent = `Uptime: ${formatDuration(msg.uptime_seconds)}`;
                        root.querySelector('#hd-net').textContent = `↓ ${formatBytes(msg.net_rx_bps || 0)}/s · ↑ ${formatBytes(msg.net_tx_bps || 0)}/s`;
                        root.querySelector('#hd-seen').textContent = `WS Live · ${msg.time || 'now'}`;

                        historyList.push({
                            time: msg.time,
                            cpu_percent: msg.cpu_percent,
                            memory_percent: msg.memory_percent,
                            disk_percent: msg.disk_percent,
                            gpu_percent: gPct,
                        });
                        if (historyList.length > 40) historyList.shift();
                        drawChart(historyList);
                    }
                } catch {}
            });
            liveWs.onclose = () => { if (!destroyed) reconnectTimer = setTimeout(connectLiveWs, 1500); };
        } catch {}
    }

    root.querySelector('#hd-diag-btn')?.addEventListener('click', async () => {
        await AutomationService.runDiagnostics(serverId);
        toastSuccess('Diagnostik server selesai dijalankan.');
        navigate('/diagnostics');
    });

    root.querySelector('#hd-del-btn')?.addEventListener('click', async () => {
        const ok = await confirmAction({
            title: 'Hapus Server Node?',
            message: 'Server node beserta riwayat snapshot dan alert terkait akan dihapus permanen.',
            confirmText: 'Hapus Server',
            danger: true,
        });
        if (!ok) return;
        await FleetService.deleteServer(serverId);
        toastSuccess('Server node berhasil dihapus.');
        navigate('/hosts');
    });

    load();
    connectLiveWs();
    timer = setInterval(load, 15000);
    return () => {
        destroyed = true;
        if (termWs) termWs.close();
        if (liveWs) liveWs.close();
        if (reconnectTimer) clearTimeout(reconnectTimer);
        if (timer) clearInterval(timer);
    };
}
