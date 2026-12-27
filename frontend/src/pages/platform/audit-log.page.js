import { escapeHtml } from '../../core/format.js';
import { PlatformService } from '../../services/platform.service.js';

export function renderAuditLogPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex items-start justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Audit Log</h1>
                <p class="mt-1 font-mono text-xs text-slate-400">Immutable record of operator actions, container events &amp; auth activity</p>
            </div>
            <button type="button" id="au-refresh" class="rounded-md border border-[#18233a] bg-[#0a101d] px-3 py-1.5 font-mono text-[11px] text-slate-300 hover:text-white">↻ Refresh</button>
        </div>
        <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
            <table class="w-full text-left text-xs">
                <thead class="border-b border-[#162035] bg-[#0b1222] font-mono text-[10px] uppercase text-slate-500"><tr><th class="px-4 py-3">Timestamp</th><th class="px-4 py-3">Actor</th><th class="px-4 py-3">Action</th><th class="px-4 py-3">Detail</th></tr></thead>
                <tbody id="au-body" class="divide-y divide-[#131d31] font-mono"></tbody>
            </table>
        </div>
    </div>`;

    async function load() {
        try {
            const data = await PlatformService.auditLogs();
            root.querySelector('#au-body').innerHTML = (data.logs || []).map((l) => `
                <tr class="hover:bg-[#0f182c]/70"><td class="px-4 py-3 text-slate-500">${escapeHtml(l.created_at)}</td><td class="px-4 py-3 text-cyan-400">${escapeHtml(l.actor)}</td><td class="px-4 py-3 text-white">${escapeHtml(l.action)}</td><td class="px-4 py-3 font-sans text-slate-400">${escapeHtml(l.detail)}</td></tr>
            `).join('') || '<tr><td colspan="4" class="px-4 py-10 text-center text-slate-500">No audit entries yet.</td></tr>';
        } catch {}
    }

    root.querySelector('#au-refresh').addEventListener('click', load);
    load();
    return () => {};
}
