import { isAdmin, isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
import { AutomationService } from '../../services/automation.service.js';

export function renderAlertsPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight text-white">Alerts &amp; Webhooks</h1>
            <p id="al-sub" class="mt-1 font-mono text-xs text-slate-400">loading alerts and webhook channels...</p>
        </div>
        <div class="grid gap-5 lg:grid-cols-12">
            ${isAdmin() ? `
            <div class="lg:col-span-4 rounded-lg border border-[#172238] bg-[#090f1d] p-5">
                <h2 class="mb-4 font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">Add Channel</h2>
                <form id="al-form" class="space-y-3">
                    <div><label class="mb-1 block text-xs text-slate-300">Name</label><input name="name" required placeholder="Ops Slack" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white"></div>
                    <div><label class="mb-1 block text-xs text-slate-300">Type</label><select name="type" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white"><option value="webhook">JSON Webhook</option><option value="slack">Slack</option><option value="discord">Discord</option></select></div>
                    <div><label class="mb-1 block text-xs text-slate-300">URL</label><input name="url" type="url" required placeholder="https://hooks.slack.com/..." class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 font-mono text-xs text-white"></div>
                    <button type="submit" class="w-full rounded-md bg-cyan-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-cyan-400">Save Channel</button>
                </form>
            </div>` : ''}
            <div class="${isAdmin() ? 'lg:col-span-8' : 'lg:col-span-12'} space-y-5">
                <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
                    <div class="border-b border-[#162035] bg-[#0b1222] px-4 py-3 font-mono text-[10px] uppercase tracking-widest text-slate-500">Webhook Channels</div>
                    <div id="al-channels" class="divide-y divide-[#131d31]"></div>
                </div>
                <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
                    <div class="border-b border-[#162035] bg-[#0b1222] px-4 py-3 font-mono text-[10px] uppercase tracking-widest text-slate-500">Alert History</div>
                    <div id="al-history" class="divide-y divide-[#131d31]"></div>
                </div>
            </div>
        </div>
    </div>`;

    async function load() {
        try {
            const data = await AutomationService.alerts();
            const channels = data.channels || [];
            const alerts = data.alerts || [];
            root.querySelector('#al-sub').textContent = `${channels.length} channels · ${alerts.filter((a) => !a.resolved_at).length} open alerts`;

            root.querySelector('#al-channels').innerHTML = channels.map((c) => `
                <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3 text-xs">
                    <div>
                        <span class="font-medium text-white">${escapeHtml(c.name)}</span>
                        <span class="ml-2 rounded-full border border-[#1a253c] px-2 py-0.5 font-mono text-[10px] text-cyan-400">${escapeHtml(c.type)}</span>
                        <div class="mt-0.5 font-mono text-[11px] text-slate-500 truncate max-w-md">${escapeHtml(c.url)}</div>
                    </div>
                    <div class="flex gap-1.5 font-mono text-[11px]">
                        ${isOperatorOrAbove() ? `<button type="button" data-id="${c.id}" class="al-test rounded border border-cyan-500/25 bg-cyan-500/10 px-2.5 py-1 text-cyan-300">Test</button>` : ''}
                        ${isAdmin() ? `<button type="button" data-id="${c.id}" class="al-tog rounded border border-[#1a2640] px-2.5 py-1 text-slate-300">${c.is_enabled ? 'Disable' : 'Enable'}</button><button type="button" data-id="${c.id}" class="al-del rounded border border-rose-500/25 bg-rose-500/10 px-2.5 py-1 text-rose-300">Delete</button>` : ''}
                    </div>
                </div>`).join('') || '<div class="p-6 text-center font-mono text-xs text-slate-500">No channels configured.</div>';

            root.querySelector('#al-history').innerHTML = alerts.map((a) => `
                <div class="flex items-center justify-between gap-4 px-4 py-3 text-xs">
                    <div><span class="font-medium text-white">${escapeHtml(a.server_name)}</span> · <span class="text-slate-400">${escapeHtml(a.message)}</span></div>
                    <div class="flex items-center gap-2 font-mono text-[10px]">
                        ${!a.resolved_at && isOperatorOrAbove() ? `<button type="button" data-id="${a.id}" class="al-res text-cyan-400 hover:underline">resolve</button>` : ''}
                        <span class="rounded-full border px-2 py-0.5 uppercase ${a.resolved_at ? 'border-[#1a253c] text-slate-500' : 'border-amber-500/30 bg-amber-500/10 text-amber-400'}">${a.resolved_at ? 'resolved' : escapeHtml(a.severity)}</span>
                    </div>
                </div>`).join('') || '<div class="p-6 text-center font-mono text-xs text-slate-500">No alerts recorded.</div>';

            root.querySelectorAll('.al-test').forEach((b) => b.addEventListener('click', async () => { await AutomationService.testWebhook(b.dataset.id); load(); }));
            root.querySelectorAll('.al-tog').forEach((b) => b.addEventListener('click', async () => { await AutomationService.toggleWebhook(b.dataset.id); load(); }));
            root.querySelectorAll('.al-del').forEach((b) => b.addEventListener('click', async () => { await AutomationService.deleteWebhook(b.dataset.id); load(); }));
            root.querySelectorAll('.al-res').forEach((b) => b.addEventListener('click', async () => { await AutomationService.resolveAlert(b.dataset.id); load(); }));
        } catch {}
    }

    root.querySelector('#al-form')?.addEventListener('submit', async (e) => {
        e.preventDefault();
        const fd = new FormData(e.target);
        await AutomationService.createWebhook({ name: fd.get('name'), type: fd.get('type'), url: fd.get('url') });
        e.target.reset();
        load();
    });

    load();
    return () => {};
}
