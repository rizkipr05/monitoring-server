import { isAdmin, isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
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
    let feedback = null;
    let ws = null;

    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Alerts &amp; WhatsApp Notifications</h1>
                <p id="al-sub" class="mt-1 font-mono text-xs text-slate-400">loading channels &amp; alert rules...</p>
            </div>
            <div class="inline-flex items-center gap-2 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-3 py-1 font-mono text-[11px] text-emerald-300">
                <span class="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                <span>container down · auto-notify</span>
            </div>
        </div>

        <div id="al-feedback" class="hidden rounded-lg border px-4 py-2.5 font-mono text-xs"></div>

        <div class="grid gap-5 lg:grid-cols-12">
            ${isAdmin() ? `
            <div class="lg:col-span-4 rounded-xl border border-[#172238] bg-[#090f1d] p-5 self-start">
                <h2 class="mb-4 font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-400">Tambah Channel Notifikasi</h2>
                <form id="al-form" class="space-y-3">
                    <div>
                        <label class="mb-1 block text-xs text-slate-300">Nama Channel</label>
                        <input name="name" required placeholder="WA Group Ops / Admin" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white focus:border-emerald-500/50 focus:outline-none">
                    </div>
                    <div>
                        <label class="mb-1 block text-xs text-slate-300">Tipe Channel</label>
                        <select id="al-type" name="type" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white focus:border-emerald-500/50 focus:outline-none">
                            <option value="whatsapp">WhatsApp (WA Gateway)</option>
                            <option value="webhook">JSON Webhook</option>
                            <option value="slack">Slack</option>
                            <option value="discord">Discord</option>
                        </select>
                    </div>

                    <div id="al-wa-fields" class="space-y-3 rounded-lg border border-emerald-500/20 bg-emerald-500/5 p-3">
                        <div>
                            <label class="mb-1 block text-[11px] text-emerald-300">Preset WA Gateway</label>
                            <select id="al-wa-preset" name="wa_preset" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-2.5 py-1.5 text-xs text-white">
                                <option value="generic">Generic WA Bot / Custom JSON</option>
                                <option value="fonnte">Fonnte API</option>
                                <option value="waha">WAHA (WhatsApp HTTP API)</option>
                                <option value="wablas">Wablas</option>
                                <option value="evolution">Evolution API</option>
                                <option value="callmebot">CallMeBot</option>
                            </select>
                        </div>
                        <div>
                            <label class="mb-1 block text-[11px] text-slate-300">No. WhatsApp / ID Grup Tujuan</label>
                            <input name="target" placeholder="6281234567890 atau 120363xxx@g.us" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-1.5 font-mono text-xs text-white">
                        </div>
                        <div>
                            <label class="mb-1 block text-[11px] text-slate-300">API Key / Token Gateway (opsional)</label>
                            <input name="api_key" type="password" placeholder="Token / X-Api-Key..." class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-1.5 font-mono text-xs text-white">
                        </div>
                    </div>

                    <div>
                        <label class="mb-1 block text-xs text-slate-300">Endpoint URL</label>
                        <input id="al-url" name="url" type="url" required placeholder="http://127.0.0.1:3001/send-message" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 font-mono text-xs text-white focus:border-emerald-500/50 focus:outline-none">
                    </div>

                    <div class="space-y-1.5 rounded-lg border border-[#162035] bg-[#060a14] p-3 text-xs text-slate-300">
                        <div class="font-mono text-[10px] uppercase tracking-wider text-slate-500 mb-1">Kirim Notifikasi Saat:</div>
                        <label class="flex items-center gap-2 cursor-pointer">
                            <input type="checkbox" name="on_container_down" checked class="rounded border-[#243454] bg-[#080d19] text-emerald-500 focus:ring-0">
                            <span>Container mati / berhenti / unhealthy</span>
                        </label>
                        <label class="flex items-center gap-2 cursor-pointer">
                            <input type="checkbox" name="on_resource_high" checked class="rounded border-[#243454] bg-[#080d19] text-emerald-500 focus:ring-0">
                            <span>CPU / RAM / Disk melebihi threshold</span>
                        </label>
                        <label class="flex items-center gap-2 cursor-pointer">
                            <input type="checkbox" name="on_recovery" checked class="rounded border-[#243454] bg-[#080d19] text-emerald-500 focus:ring-0">
                            <span>Container / server pulih kembali (Recovery)</span>
                        </label>
                    </div>

                    <button type="submit" class="w-full rounded-md bg-emerald-500 px-4 py-2 text-xs font-semibold text-slate-950 transition hover:bg-emerald-400">Simpan Channel Notifikasi</button>
                </form>
            </div>` : ''}

            <div class="${isAdmin() ? 'lg:col-span-8' : 'lg:col-span-12'} space-y-5">
                <div class="overflow-hidden rounded-xl border border-[#172238] bg-[#090f1d]">
                    <div class="border-b border-[#162035] bg-[#0b1222] px-4 py-3 font-mono text-[10px] uppercase tracking-widest text-slate-400">Channel Aktif (WhatsApp &amp; Webhook)</div>
                    <div id="al-channels" class="divide-y divide-[#131d31]"></div>
                </div>

                <div class="overflow-hidden rounded-xl border border-[#172238] bg-[#090f1d]">
                    <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[#162035] bg-[#0b1222] px-4 py-2.5">
                        <div class="flex flex-wrap items-center gap-2">
                            <span class="font-mono text-[10px] uppercase tracking-widest text-slate-400 mr-1">Riwayat Alert</span>
                            <button type="button" data-af="all" class="al-f-btn rounded px-2 py-0.5 font-mono text-[10px] bg-[#16233d] text-white">Semua</button>
                            <button type="button" data-af="open" class="al-f-btn rounded px-2 py-0.5 font-mono text-[10px] text-slate-400 hover:text-amber-300">Open</button>
                            <button type="button" data-af="container" class="al-f-btn rounded px-2 py-0.5 font-mono text-[10px] text-slate-400 hover:text-rose-300">Container Mati</button>
                            <button type="button" data-af="resolved" class="al-f-btn rounded px-2 py-0.5 font-mono text-[10px] text-slate-400 hover:text-slate-200">Resolved</button>
                        </div>
                        ${isOperatorOrAbove() ? `<button type="button" id="al-clear-res" class="rounded border border-[#1a2640] bg-[#080d19] px-2.5 py-1 font-mono text-[10px] text-slate-400 hover:text-rose-300">Bersihkan Resolved</button>` : ''}
                    </div>
                    <div id="al-history" class="divide-y divide-[#131d31]"></div>
                </div>
            </div>
        </div>
    </div>`;

    function setFeedback(ok, text) {
        feedback = { ok, text };
        const el = root.querySelector('#al-feedback');
        if (!el) return;
        el.className = `rounded-lg border px-4 py-2.5 font-mono text-xs ${ok ? 'border-emerald-500/35 bg-emerald-500/10 text-emerald-300' : 'border-rose-500/35 bg-rose-500/10 text-rose-300'}`;
        el.textContent = text;
    }

    function draw() {
        const channels = cached.channels || [];
        const alerts = cached.alerts || [];
        const openAlerts = alerts.filter((a) => !a.resolved_at);
        const containerAlerts = openAlerts.filter((a) => String(a.metric_type || '').startsWith('container:'));

        root.querySelector('#al-sub').textContent = `${channels.length} channels · ${openAlerts.length} open alerts (${containerAlerts.length} container down)`;

        root.querySelector('#al-channels').innerHTML = channels.map((c) => {
            const isWa = c.type === 'whatsapp';
            const cfg = c.config || {};
            const triggers = [
                cfg.on_container_down !== false ? 'Container Mati' : null,
                cfg.on_resource_high !== false ? 'CPU/RAM/Disk' : null,
                cfg.on_recovery !== false ? 'Recovery' : null,
            ].filter(Boolean);

            return `
            <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3.5 text-xs">
                <div class="min-w-0 space-y-1">
                    <div class="flex flex-wrap items-center gap-2">
                        <span class="font-semibold text-white">${escapeHtml(c.name)}</span>
                        <span class="rounded-full border px-2 py-0.5 font-mono text-[10px] uppercase ${isWa ? 'border-emerald-500/35 bg-emerald-500/10 text-emerald-300' : 'border-[#1a253c] text-cyan-400'}">
                            ${escapeHtml(c.type)}${isWa && cfg.wa_preset ? ` · ${escapeHtml(cfg.wa_preset)}` : ''}
                        </span>
                        ${!c.is_enabled ? `<span class="rounded bg-slate-800 px-1.5 py-0.5 font-mono text-[10px] text-slate-400">nonaktif</span>` : ''}
                    </div>
                    <div class="font-mono text-[11px] text-slate-400 truncate max-w-xl">
                        ${isWa && cfg.target ? `<span class="text-emerald-300 mr-2">WA: ${escapeHtml(cfg.target)}</span>` : ''}
                        <span class="text-slate-500">${escapeHtml(c.url)}</span>
                    </div>
                    <div class="flex flex-wrap items-center gap-1.5 font-mono text-[10px] text-slate-500">
                        ${triggers.map((t) => `<span class="rounded border border-[#1a253c] bg-[#060a14] px-1.5 py-0.5">${escapeHtml(t)}</span>`).join('')}
                        ${c.last_triggered_at ? `<span class="ml-1 text-slate-500">· terakhir kirim: ${escapeHtml(c.last_triggered_at)}</span>` : ''}
                    </div>
                </div>
                <div class="flex gap-1.5 font-mono text-[11px]">
                    ${isOperatorOrAbove() ? `<button type="button" data-id="${c.id}" class="al-test rounded border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-1 text-emerald-300 hover:bg-emerald-500/20">Test Kirim</button>` : ''}
                    ${isAdmin() ? `<button type="button" data-id="${c.id}" class="al-tog rounded border border-[#1a2640] px-2.5 py-1 text-slate-300 hover:text-white">${c.is_enabled ? 'Disable' : 'Enable'}</button><button type="button" data-id="${c.id}" class="al-del rounded border border-rose-500/25 bg-rose-500/10 px-2.5 py-1 text-rose-300">Delete</button>` : ''}
                </div>
            </div>`;
        }).join('') || '<div class="p-6 text-center font-mono text-xs text-slate-500">Belum ada channel WhatsApp atau Webhook. Tambahkan di panel sebelah kiri.</div>';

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
            <div class="flex flex-wrap items-center justify-between gap-4 px-4 py-3 text-xs ${!a.resolved_at && isCont ? 'bg-rose-500/5' : ''}">
                <div class="min-w-0 space-y-0.5">
                    <div class="flex flex-wrap items-center gap-2">
                        <span class="font-medium text-white">${escapeHtml(a.server_name)}</span>
                        ${isCont ? `<span class="rounded border border-rose-500/35 bg-rose-500/15 px-1.5 py-0.5 font-mono text-[9px] font-semibold uppercase text-rose-300">CONTAINER</span>` : `<span class="rounded border border-[#1a253c] px-1.5 py-0.5 font-mono text-[9px] uppercase text-slate-400">${escapeHtml(a.metric_type)}</span>`}
                        <span class="text-slate-300">${escapeHtml(a.message)}</span>
                    </div>
                    <div class="font-mono text-[10px] text-slate-500">${escapeHtml(a.created_at || '')}</div>
                </div>
                <div class="flex items-center gap-2 font-mono text-[10px]">
                    ${!a.resolved_at && isOperatorOrAbove() ? `<button type="button" data-id="${a.id}" class="al-res text-cyan-400 hover:underline">resolve</button>` : ''}
                    <span class="rounded-full border px-2 py-0.5 uppercase ${a.resolved_at ? 'border-[#1a253c] text-slate-500' : (a.severity === 'critical' ? 'border-rose-500/40 bg-rose-500/15 text-rose-300' : 'border-amber-500/30 bg-amber-500/10 text-amber-400')}">${a.resolved_at ? 'resolved' : escapeHtml(a.severity)}</span>
                </div>
            </div>`;
        }).join('') || '<div class="p-6 text-center font-mono text-xs text-slate-500">Tidak ada alert pada filter ini.</div>';

        root.querySelectorAll('.al-test').forEach((b) => b.addEventListener('click', async () => {
            b.disabled = true;
            b.textContent = 'Mengirim...';
            try {
                const res = await AutomationService.testWebhook(b.dataset.id);
                setFeedback(Boolean(res.ok), res.ok ? `Notifikasi test berhasil dikirim: ${res.detail}` : `Gagal mengirim notifikasi: ${res.detail}`);
            } catch (err) {
                setFeedback(false, `Gagal: ${err.message}`);
            } finally {
                load();
            }
        }));
        root.querySelectorAll('.al-tog').forEach((b) => b.addEventListener('click', async () => { await AutomationService.toggleWebhook(b.dataset.id); load(); }));
        root.querySelectorAll('.al-del').forEach((b) => b.addEventListener('click', async () => { await AutomationService.deleteWebhook(b.dataset.id); load(); }));
        root.querySelectorAll('.al-res').forEach((b) => b.addEventListener('click', async () => { await AutomationService.resolveAlert(b.dataset.id); load(); }));
    }

    async function load() {
        try {
            cached = await AutomationService.alerts();
            draw();
        } catch {}
    }

    const typeSel = root.querySelector('#al-type');
    const waFields = root.querySelector('#al-wa-fields');
    const waPreset = root.querySelector('#al-wa-preset');
    const urlInput = root.querySelector('#al-url');

    const syncChannelForm = () => {
        if (!typeSel || !waFields || !urlInput) return;
        const isWa = typeSel.value === 'whatsapp';
        waFields.classList.toggle('hidden', !isWa);
        if (isWa) {
            urlInput.placeholder = WA_PLACEHOLDERS[waPreset?.value || 'generic'] || WA_PLACEHOLDERS.generic;
        } else if (typeSel.value === 'slack') {
            urlInput.placeholder = 'https://hooks.slack.com/services/...';
        } else if (typeSel.value === 'discord') {
            urlInput.placeholder = 'https://discord.com/api/webhooks/...';
        } else {
            urlInput.placeholder = 'https://example.com/webhook';
        }
    };
    typeSel?.addEventListener('change', syncChannelForm);
    waPreset?.addEventListener('change', syncChannelForm);
    syncChannelForm();

    root.querySelectorAll('.al-f-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
            alertFilter = btn.dataset.af;
            root.querySelectorAll('.al-f-btn').forEach((b) => {
                b.className = b === btn
                    ? 'al-f-btn rounded px-2 py-0.5 font-mono text-[10px] bg-[#16233d] text-white'
                    : 'al-f-btn rounded px-2 py-0.5 font-mono text-[10px] text-slate-400 hover:text-slate-200';
            });
            draw();
        });
    });

    root.querySelector('#al-clear-res')?.addEventListener('click', async () => {
        await AutomationService.clearResolvedAlerts();
        load();
    });

    root.querySelector('#al-form')?.addEventListener('submit', async (e) => {
        e.preventDefault();
        const fd = new FormData(e.target);
        const type = fd.get('type');
        if (type === 'whatsapp' && !String(fd.get('target') || '').trim()) {
            setFeedback(false, 'Masukkan Nomor WhatsApp atau ID Grup tujuan terlebih dahulu.');
            return;
        }
        await AutomationService.createWebhook({
            name: fd.get('name'),
            type,
            url: fd.get('url'),
            target: String(fd.get('target') || '').trim(),
            wa_preset: String(fd.get('wa_preset') || 'generic'),
            api_key: String(fd.get('api_key') || ''),
            on_container_down: Boolean(fd.get('on_container_down')),
            on_resource_high: Boolean(fd.get('on_resource_high')),
            on_recovery: Boolean(fd.get('on_recovery')),
        });
        setFeedback(true, 'Channel notifikasi berhasil disimpan ke PostgreSQL.');
        e.target.reset();
        syncChannelForm();
        load();
    });

    ws = WsService.connectTelemetry((ev) => {
        if (ev?.type === 'alert') {
            load();
        }
    });

    load();
    return () => {
        if (ws) ws.close();
    };
}
