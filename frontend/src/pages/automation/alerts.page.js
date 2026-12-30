import { isAdmin, isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
import { confirmAction, toastError, toastSuccess, toastWarning } from '../../core/notify.js';
import { AutomationService } from '../../services/automation.service.js';
import { WsService } from '../../services/ws.service.js';

const WA_PLACEHOLDERS = {
    generic: 'http://127.0.0.1:3001/send-message',
    fonnte: 'https://api.fonnte.com/send',
    waha: 'http://127.0.0.1:3000/api/sendText',
    wablas: 'https://solo.wablas.com/api/send-message',
    evolution: 'http://127.0.0.1:8080/message/sendText/default',
    callmebot: 'https://api.callmebot.com/whatsapp.php',
};

export function renderAlertsPage(root) {
    let cached = { channels: [], alerts: [] };
    let alertFilter = 'all';
    let ws = null;

    root.innerHTML = `
    <div class="space-y-5">
        <!-- Minimal Header -->
        <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Alerts &amp; Notifikasi</h1>
                <p id="al-sub" class="mt-1 font-mono text-xs text-slate-400">memuat status alert &amp; channel WhatsApp...</p>
            </div>
            <div class="flex flex-wrap items-center gap-2">
                <span class="inline-flex items-center gap-1.5 rounded-full border border-emerald-500/25 bg-emerald-500/10 px-2.5 py-1 font-mono text-[10px] text-emerald-300">
                    <span class="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                    auto-alert aktif
                </span>
                ${isAdmin() ? `<button type="button" id="al-open-modal" class="rounded-lg border border-cyan-500/35 bg-cyan-500/15 px-3.5 py-1.5 font-mono text-xs font-semibold text-cyan-300 transition hover:bg-cyan-500/25">+ Tambah Channel</button>` : ''}
            </div>
        </div>

        <!-- 3 Minimal KPI Cards -->
        <div class="grid grid-cols-3 gap-3">
            <div class="rounded-xl border border-[#172238] bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Alert Aktif</div>
                <div id="al-kpi-open" class="mt-1.5 font-mono text-2xl font-semibold text-amber-300 tabular-nums">0</div>
            </div>
            <div class="rounded-xl border border-rose-500/20 bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-rose-400">Container Mati</div>
                <div id="al-kpi-cont" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0</div>
            </div>
            <div class="rounded-xl border border-emerald-500/20 bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-emerald-400">Channel Aktif</div>
                <div id="al-kpi-ch" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0</div>
            </div>
        </div>

        <!-- Channels Section (Clean Cards Grid) -->
        <section class="space-y-2.5">
            <div class="flex items-center justify-between">
                <h2 class="font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-400">Channel Notifikasi (WhatsApp &amp; Webhook)</h2>
            </div>
            <div id="al-channels" class="grid gap-3 md:grid-cols-2 lg:grid-cols-3"></div>
        </section>

        <!-- Minimal Alert History -->
        <section class="overflow-hidden rounded-xl border border-[#172238] bg-[#090f1d]">
            <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[#162035] bg-[#0b1222] px-4 py-2.5">
                <div class="flex flex-wrap items-center gap-1.5">
                    <span class="font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-400 mr-2">Riwayat</span>
                    <button type="button" data-af="all" class="al-f-btn rounded-md px-2.5 py-1 font-mono text-[11px] bg-[#16233d] text-white">Semua</button>
                    <button type="button" data-af="open" class="al-f-btn rounded-md px-2.5 py-1 font-mono text-[11px] text-slate-400 hover:text-amber-300">Open</button>
                    <button type="button" data-af="container" class="al-f-btn rounded-md px-2.5 py-1 font-mono text-[11px] text-slate-400 hover:text-rose-300">Container</button>
                    <button type="button" data-af="resolved" class="al-f-btn rounded-md px-2.5 py-1 font-mono text-[11px] text-slate-400 hover:text-slate-200">Resolved</button>
                </div>
                ${isOperatorOrAbove() ? `<button type="button" id="al-clear-res" class="rounded-md border border-[#1a2640] bg-[#070b15] px-2.5 py-1 font-mono text-[10px] text-slate-400 hover:border-rose-500/30 hover:text-rose-300">Bersihkan Resolved</button>` : ''}
            </div>
            <div id="al-history" class="divide-y divide-[#131d31]"></div>
        </section>
    </div>`;

    function openAddChannelModal() {
        const prev = document.getElementById('al-add-modal');
        if (prev) prev.remove();

        const wrap = document.createElement('div');
        wrap.id = 'al-add-modal';
        wrap.className = 'fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4 backdrop-blur-xs';
        wrap.innerHTML = `
        <div class="w-full max-w-md rounded-2xl border border-[#1c2944] bg-[#0a101d] p-6 shadow-2xl">
            <div class="mb-4 flex items-center justify-between">
                <div>
                    <h3 class="text-base font-semibold text-white">Tambah Channel Notifikasi</h3>
                    <p class="mt-0.5 font-mono text-[11px] text-slate-400">Kirim alert otomatis ke WhatsApp atau Webhook</p>
                </div>
                <button type="button" id="am-close" class="rounded p-1 text-slate-400 hover:text-white">&times;</button>
            </div>
            <form id="am-form" class="space-y-3">
                <div class="grid grid-cols-2 gap-3">
                    <div>
                        <label class="mb-1 block text-xs text-slate-300">Nama</label>
                        <input name="name" required placeholder="WA Ops Group" class="w-full rounded-lg border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white focus:border-cyan-500/60 focus:outline-none">
                    </div>
                    <div>
                        <label class="mb-1 block text-xs text-slate-300">Tipe</label>
                        <select id="am-type" name="type" class="w-full rounded-lg border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white focus:border-cyan-500/60 focus:outline-none">
                            <option value="whatsapp">WhatsApp (WA)</option>
                            <option value="webhook">JSON Webhook</option>
                            <option value="slack">Slack</option>
                            <option value="discord">Discord</option>
                        </select>
                    </div>
                </div>

                <div id="am-wa-box" class="space-y-2.5 rounded-xl border border-emerald-500/20 bg-emerald-500/5 p-3">
                    <div class="grid grid-cols-2 gap-2.5">
                        <div>
                            <label class="mb-1 block text-[11px] text-emerald-300">Gateway Preset</label>
                            <select id="am-wa-preset" name="wa_preset" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-2.5 py-1.5 text-xs text-white">
                                <option value="generic">Generic WA JSON</option>
                                <option value="fonnte">Fonnte</option>
                                <option value="waha">WAHA</option>
                                <option value="wablas">Wablas</option>
                                <option value="evolution">Evolution API</option>
                                <option value="callmebot">CallMeBot</option>
                            </select>
                        </div>
                        <div>
                            <label class="mb-1 block text-[11px] text-slate-300">No. WA / ID Grup</label>
                            <input name="target" placeholder="6281234567890" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-2.5 py-1.5 font-mono text-xs text-white">
                        </div>
                    </div>
                    <div>
                        <label class="mb-1 block text-[11px] text-slate-300">API Key / Token (opsional)</label>
                        <input name="api_key" type="password" placeholder="Token / X-Api-Key..." class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-2.5 py-1.5 font-mono text-xs text-white">
                    </div>
                </div>

                <div>
                    <label class="mb-1 block text-xs text-slate-300">Endpoint URL</label>
                    <input id="am-url" name="url" type="url" required placeholder="http://127.0.0.1:3001/send-message" class="w-full rounded-lg border border-[#1a2640] bg-[#060a14] px-3 py-2 font-mono text-xs text-white focus:border-cyan-500/60 focus:outline-none">
                </div>

                <div class="flex flex-wrap gap-x-4 gap-y-1.5 pt-1 text-[11px] text-slate-300">
                    <label class="inline-flex items-center gap-1.5 cursor-pointer"><input type="checkbox" name="on_container_down" checked class="rounded border-[#243454] bg-[#060a14] text-emerald-500"> Container Mati</label>
                    <label class="inline-flex items-center gap-1.5 cursor-pointer"><input type="checkbox" name="on_resource_high" checked class="rounded border-[#243454] bg-[#060a14] text-emerald-500"> CPU/RAM/Disk</label>
                    <label class="inline-flex items-center gap-1.5 cursor-pointer"><input type="checkbox" name="on_recovery" checked class="rounded border-[#243454] bg-[#060a14] text-emerald-500"> Recovery</label>
                </div>

                <div class="flex justify-end gap-2 border-t border-[#162035] pt-4">
                    <button type="button" id="am-cancel" class="rounded-lg border border-[#1a2640] px-3.5 py-2 text-xs text-slate-400 hover:text-white">Batal</button>
                    <button type="submit" class="rounded-lg bg-emerald-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-emerald-400">Simpan Channel</button>
                </div>
            </form>
        </div>`;

        document.body.appendChild(wrap);
        wrap.querySelector('#am-close').onclick = () => wrap.remove();
        wrap.querySelector('#am-cancel').onclick = () => wrap.remove();
        wrap.addEventListener('click', (e) => {
            if (e.target === wrap) wrap.remove();
        });

        const typeSel = wrap.querySelector('#am-type');
        const waBox = wrap.querySelector('#am-wa-box');
        const waPreset = wrap.querySelector('#am-wa-preset');
        const urlIn = wrap.querySelector('#am-url');
        const sync = () => {
            const isWa = typeSel.value === 'whatsapp';
            waBox.classList.toggle('hidden', !isWa);
            urlIn.placeholder = isWa
                ? (WA_PLACEHOLDERS[waPreset.value] || WA_PLACEHOLDERS.generic)
                : (typeSel.value === 'slack' ? 'https://hooks.slack.com/services/...' : 'https://example.com/webhook');
        };
        typeSel.onchange = sync;
        waPreset.onchange = sync;
        sync();

        wrap.querySelector('#am-form').onsubmit = async (e) => {
            e.preventDefault();
            const fd = new FormData(e.target);
            const type = fd.get('type');
            const name = String(fd.get('name') || '').trim();
            if (type === 'whatsapp' && !String(fd.get('target') || '').trim()) {
                toastError('Masukkan Nomor WhatsApp atau ID Grup tujuan.');
                return;
            }
            await AutomationService.createWebhook({
                name,
                type,
                url: fd.get('url'),
                target: String(fd.get('target') || '').trim(),
                wa_preset: String(fd.get('wa_preset') || 'generic'),
                api_key: String(fd.get('api_key') || ''),
                on_container_down: Boolean(fd.get('on_container_down')),
                on_resource_high: Boolean(fd.get('on_resource_high')),
                on_recovery: Boolean(fd.get('on_recovery')),
            });
            toastSuccess(`Channel "${name}" berhasil ditambahkan.`, 'Channel Ditambahkan');
            wrap.remove();
            load();
        };
    }

    function draw() {
        const channels = cached.channels || [];
        const alerts = cached.alerts || [];
        const openAlerts = alerts.filter((a) => !a.resolved_at);
        const contAlerts = openAlerts.filter((a) => String(a.metric_type || '').startsWith('container:'));
        const enabledCh = channels.filter((c) => c.is_enabled).length;

        root.querySelector('#al-kpi-open').textContent = openAlerts.length;
        root.querySelector('#al-kpi-cont').textContent = contAlerts.length;
        root.querySelector('#al-kpi-ch').textContent = enabledCh;
        root.querySelector('#al-sub').textContent = `${channels.length} channel · ${openAlerts.length} alert aktif`;

        root.querySelector('#al-channels').innerHTML = channels.length
            ? channels.map((c) => {
                const isWa = c.type === 'whatsapp';
                const cfg = c.config || {};
                return `
                <div class="rounded-xl border border-[#172238] bg-[#0a101d] p-4 flex flex-col justify-between gap-3">
                    <div class="space-y-1">
                        <div class="flex items-center justify-between gap-2">
                            <div class="flex items-center gap-2 min-w-0">
                                <span class="h-2 w-2 shrink-0 rounded-full ${c.is_enabled ? 'bg-emerald-400' : 'bg-slate-600'}"></span>
                                <span class="truncate text-sm font-semibold text-white">${escapeHtml(c.name)}</span>
                            </div>
                            <span class="shrink-0 rounded border px-1.5 py-0.5 font-mono text-[10px] uppercase ${isWa ? 'border-emerald-500/35 bg-emerald-500/10 text-emerald-300' : 'border-cyan-500/30 bg-cyan-500/10 text-cyan-300'}">${escapeHtml(c.type)}</span>
                        </div>
                        <div class="truncate font-mono text-[11px] text-slate-400">
                            ${isWa && cfg.target ? `WA: ${escapeHtml(cfg.target)}` : escapeHtml(c.url)}
                        </div>
                        ${c.last_triggered_at ? `<div class="font-mono text-[10px] text-slate-500">terkirim: ${escapeHtml(c.last_triggered_at)}</div>` : ''}
                    </div>
                    <div class="flex items-center justify-end gap-1.5 border-t border-[#162035] pt-2.5 font-mono text-[11px]">
                        ${isOperatorOrAbove() ? `<button type="button" data-id="${c.id}" class="al-test rounded border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-1 text-emerald-300 hover:bg-emerald-500/20">Test</button>` : ''}
                        ${isAdmin() ? `<button type="button" data-id="${c.id}" class="al-tog rounded border border-[#1a2640] px-2.5 py-1 text-slate-300 hover:text-white">${c.is_enabled ? 'Off' : 'On'}</button><button type="button" data-id="${c.id}" class="al-del rounded border border-rose-500/25 px-2.5 py-1 text-rose-400 hover:bg-rose-500/15">Hapus</button>` : ''}
                    </div>
                </div>`;
            }).join('')
            : `<div class="col-span-full rounded-xl border border-dashed border-[#172238] bg-[#0a101d] px-4 py-6 text-center font-mono text-xs text-slate-500">Belum ada channel notifikasi. Klik "+ Tambah Channel" untuk menghubungkan WhatsApp / Webhook.</div>`;

        const filteredAlerts = alerts.filter((a) => {
            const isCont = String(a.metric_type || '').startsWith('container:');
            if (alertFilter === 'open') return !a.resolved_at;
            if (alertFilter === 'container') return isCont;
            if (alertFilter === 'resolved') return Boolean(a.resolved_at);
            return true;
        });

        root.querySelector('#al-history').innerHTML = filteredAlerts.map((a) => {
            const isCont = String(a.metric_type || '').startsWith('container:');
            return `
            <div class="flex items-center justify-between gap-4 px-4 py-3 text-xs hover:bg-[#0f182c]/50">
                <div class="min-w-0 flex-1 space-y-0.5">
                    <div class="flex flex-wrap items-center gap-2">
                        <span class="h-1.5 w-1.5 shrink-0 rounded-full ${a.resolved_at ? 'bg-slate-600' : (a.severity === 'critical' ? 'bg-rose-400' : 'bg-amber-400')}"></span>
                        <span class="font-medium text-white">${escapeHtml(a.server_name)}</span>
                        <span class="rounded border px-1.5 py-0.5 font-mono text-[9px] uppercase ${isCont ? 'border-rose-500/35 bg-rose-500/10 text-rose-300' : 'border-[#1a253c] text-slate-400'}">${isCont ? 'CONTAINER' : escapeHtml(a.metric_type)}</span>
                        <span class="text-slate-300">${escapeHtml(a.message)}</span>
                    </div>
                    <div class="pl-3.5 font-mono text-[10px] text-slate-500">${escapeHtml(a.created_at || '')}</div>
                </div>
                <div class="flex shrink-0 items-center gap-2 font-mono text-[10px]">
                    ${!a.resolved_at && isOperatorOrAbove() ? `<button type="button" data-id="${a.id}" class="al-res text-cyan-400 hover:underline">resolve</button>` : ''}
                    <span class="rounded-full border px-2 py-0.5 uppercase ${a.resolved_at ? 'border-[#1a253c] text-slate-500' : (a.severity === 'critical' ? 'border-rose-500/40 bg-rose-500/15 text-rose-300' : 'border-amber-500/30 bg-amber-500/10 text-amber-400')}">${a.resolved_at ? 'resolved' : escapeHtml(a.severity)}</span>
                </div>
            </div>`;
        }).join('') || '<div class="p-8 text-center font-mono text-xs text-slate-500">Tidak ada riwayat alert.</div>';

        root.querySelectorAll('.al-test').forEach((b) => b.addEventListener('click', async () => {
            b.disabled = true;
            b.textContent = '...';
            try {
                const res = await AutomationService.testWebhook(b.dataset.id);
                if (res.ok) toastSuccess(`Terkirim: ${res.detail}`, 'Test Channel Berhasil');
                else toastError(res.detail || 'Gagal menghubungi gateway', 'Test Channel Gagal');
            } finally {
                load();
            }
        }));
        root.querySelectorAll('.al-tog').forEach((b) => b.addEventListener('click', async () => {
            await AutomationService.toggleWebhook(b.dataset.id);
            toastSuccess('Status channel diperbarui.');
            load();
        }));
        root.querySelectorAll('.al-del').forEach((b) => b.addEventListener('click', async () => {
            const ok = await confirmAction({
                title: 'Hapus Channel Notifikasi?',
                message: 'Channel WhatsApp / Webhook ini akan dihapus permanen.',
                confirmText: 'Hapus Channel',
                danger: true,
            });
            if (!ok) return;
            await AutomationService.deleteWebhook(b.dataset.id);
            toastSuccess('Channel berhasil dihapus.');
            load();
        }));
        root.querySelectorAll('.al-res').forEach((b) => b.addEventListener('click', async () => {
            await AutomationService.resolveAlert(b.dataset.id);
            toastSuccess('Alert ditandai resolved.');
            load();
        }));
    }

    async function load() {
        try {
            cached = await AutomationService.alerts();
            draw();
        } catch {}
    }

    root.querySelector('#al-open-modal')?.addEventListener('click', openAddChannelModal);
    root.querySelectorAll('.al-f-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
            alertFilter = btn.dataset.af;
            root.querySelectorAll('.al-f-btn').forEach((b) => {
                b.className = b === btn
                    ? 'al-f-btn rounded-md px-2.5 py-1 font-mono text-[11px] bg-[#16233d] text-white'
                    : 'al-f-btn rounded-md px-2.5 py-1 font-mono text-[11px] text-slate-400 hover:text-slate-200';
            });
            draw();
        });
    });

    root.querySelector('#al-clear-res')?.addEventListener('click', async () => {
        const ok = await confirmAction({
            title: 'Bersihkan Alert Resolved?',
            message: 'Semua riwayat alert yang sudah berstatus resolved akan dihapus.',
            confirmText: 'Bersihkan',
            danger: true,
        });
        if (!ok) return;
        const res = await AutomationService.clearResolvedAlerts();
        toastSuccess(`${res.deleted ?? 0} alert resolved dibersihkan.`);
        load();
    });

    ws = WsService.connectTelemetry((evt) => {
        try {
            const msg = JSON.parse(evt.data);
            if (msg?.type === 'alert') {
                toastWarning(msg.message || 'Alert baru terdeteksi', `${msg.server_name || 'Server'} Alert`);
                load();
            }
        } catch {}
    });

    load();
    return () => {
        if (ws) ws.close();
    };
}
