import { isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
import { toastSuccess } from '../../core/notify.js';
import { AutomationService } from '../../services/automation.service.js';

export function renderDiagnosticsPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Diagnostics</h1>
                <p id="dg-sub" class="mt-1 font-mono text-xs text-slate-400">Rust Axum automated health &amp; container checks</p>
            </div>
            <a href="/terminal" data-link class="rounded-md border border-cyan-500/30 bg-cyan-500/15 px-3 py-1.5 font-mono text-xs text-cyan-300 hover:bg-cyan-500/25">&gt;_ Open Troubleshoot Terminal</a>
        </div>
        <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
            <div class="border-b border-[#162035] bg-[#0b1222] px-4 py-3 font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">Target Hosts</div>
            <div id="dg-hosts" class="divide-y divide-[#131d31]"></div>
        </div>
        <div id="dg-reports" class="space-y-3"></div>
    </div>`;

    async function load() {
        try {
            const data = await AutomationService.diagnostics();
            const servers = data.servers || [];
            const reports = data.reports || [];
            root.querySelector('#dg-sub').textContent = `${servers.length} target hosts · ${reports.length} reports`;

            root.querySelector('#dg-hosts').innerHTML = servers.map((s) => `
                <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3 hover:bg-[#0f182c]/70">
                    <div><div class="font-medium text-white">${escapeHtml(s.name)}</div><div class="font-mono text-[11px] text-slate-500">${escapeHtml(s.hostname || 'pending')} · ${escapeHtml(s.status)}</div></div>
                    ${isOperatorOrAbove() ? `<button type="button" data-sid="${s.id}" class="dg-run rounded-md border border-cyan-500/30 bg-cyan-500/15 px-3 py-1 font-mono text-xs text-cyan-300 hover:bg-cyan-500/25">Diagnose</button>` : ''}
                </div>`).join('') || '<div class="p-6 text-center font-mono text-xs text-slate-500">No hosts registered.</div>';

            root.querySelectorAll('.dg-run').forEach((btn) => btn.addEventListener('click', async () => {
                btn.textContent = 'Running...';
                await AutomationService.runDiagnostics(btn.dataset.sid);
                toastSuccess('Diagnostik server selesai dijalankan.');
                load();
            }));

            root.querySelector('#dg-reports').innerHTML = reports.map((r) => `
                <div class="rounded-lg border border-[#172238] bg-[#090f1d] p-4">
                    <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[#162035] pb-3">
                        <div class="flex items-center gap-2.5">
                            <span class="rounded-full border px-2 py-0.5 font-mono text-[10px] uppercase ${r.overall_status === 'pass' ? 'border-emerald-500/30 bg-emerald-500/10 text-emerald-400' : 'border-amber-500/30 bg-amber-500/10 text-amber-400'}">${escapeHtml(r.overall_status)}</span>
                            <span class="text-sm font-medium text-white">${escapeHtml(r.summary)}</span>
                        </div>
                        <span class="font-mono text-[11px] text-slate-500">${escapeHtml(r.created_at)}</span>
                    </div>
                    <div class="mt-3 grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
                        ${(r.checks || []).map((c) => `
                            <div class="rounded border border-[#162035] bg-[#060a14] p-3 text-xs">
                                <div class="flex justify-between font-medium"><span class="text-slate-200">${escapeHtml(c.name)}</span><span class="font-mono text-[10px] uppercase ${c.status === 'pass' ? 'text-emerald-400' : (c.status === 'warn' ? 'text-amber-400' : 'text-rose-400')}">${escapeHtml(c.status)}</span></div>
                                <p class="mt-1 font-mono text-[11px] text-slate-500">${escapeHtml(c.detail)}</p>
                            </div>`).join('')}
                    </div>
                </div>`).join('') || '<div class="rounded-lg border border-dashed border-[#172238] p-8 text-center font-mono text-xs text-slate-500">No diagnostic reports yet.</div>';
        } catch {}
    }

    load();
    return () => {};
}
