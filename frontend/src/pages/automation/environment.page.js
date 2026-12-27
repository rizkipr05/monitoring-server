import { escapeHtml } from '../../core/format.js';
import { AutomationService } from '../../services/automation.service.js';

export function renderEnvironmentPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight text-white">Environment</h1>
            <p class="mt-1 font-mono text-xs text-slate-400">Rust runtime configuration, database target &amp; agent CLI parameters</p>
        </div>
        <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
            <table class="w-full text-left text-xs">
                <thead class="border-b border-[#162035] bg-[#0b1222] font-mono text-[10px] uppercase text-slate-500"><tr><th class="px-4 py-3">Key</th><th class="px-4 py-3">Value</th><th class="px-4 py-3">Scope</th></tr></thead>
                <tbody id="env-body" class="divide-y divide-[#131d31] font-mono"></tbody>
            </table>
        </div>
    </div>`;

    (async () => {
        try {
            const data = await AutomationService.environment();
            root.querySelector('#env-body').innerHTML = (data.vars || []).map((v) => `
                <tr class="hover:bg-[#0f182c]/70"><td class="px-4 py-3 text-cyan-300">${escapeHtml(v.key)}</td><td class="px-4 py-3 text-slate-200">${escapeHtml(v.value)}</td><td class="px-4 py-3 text-slate-500">${escapeHtml(v.scope)}</td></tr>
            `).join('');
        } catch {}
    })();

    return () => {};
}
