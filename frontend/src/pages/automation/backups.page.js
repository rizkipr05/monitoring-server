import { isAdmin, isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml, formatBytes } from '../../core/format.js';
import { AutomationService } from '../../services/automation.service.js';

export function renderBackupsPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Backups</h1>
                <p id="bk-sub" class="mt-1 font-mono text-xs text-slate-400">SQLite state snapshots managed by Rust backend</p>
            </div>
            ${isOperatorOrAbove() ? `<button type="button" id="bk-create" class="rounded-md border border-cyan-500/30 bg-cyan-500/15 px-3 py-1.5 font-mono text-xs text-cyan-300 hover:bg-cyan-500/25">+ Create Snapshot</button>` : ''}
        </div>
        <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
            <table class="w-full text-left text-xs">
                <thead class="border-b border-[#162035] bg-[#0b1222] font-mono text-[10px] uppercase text-slate-500"><tr><th class="px-4 py-3">Snapshot File</th><th class="px-4 py-3">Size</th><th class="px-4 py-3">Created</th><th class="px-4 py-3 text-right">Action</th></tr></thead>
                <tbody id="bk-body" class="divide-y divide-[#131d31] font-mono"></tbody>
            </table>
        </div>
    </div>`;

    async function load() {
        try {
            const data = await AutomationService.listBackups();
            const list = data.backups || [];
            root.querySelector('#bk-sub').textContent = `${list.length}/${list.length} backups ok · database/backups`;
            root.querySelector('#bk-body').innerHTML = list.map((b) => `
                <tr class="hover:bg-[#0f182c]/70">
                    <td class="px-4 py-3 text-white">${escapeHtml(b.name)}</td>
                    <td class="px-4 py-3 text-cyan-400">${formatBytes(b.size_bytes)}</td>
                    <td class="px-4 py-3 text-slate-400">${escapeHtml(b.created_at)}</td>
                    <td class="px-4 py-3 text-right">${isAdmin() ? `<button type="button" data-name="${escapeHtml(b.name)}" class="bk-del text-rose-400 hover:underline">delete</button>` : '-'}</td>
                </tr>`).join('') || '<tr><td colspan="4" class="px-4 py-10 text-center text-slate-500">No backups created yet. Click "+ Create Snapshot".</td></tr>';

            root.querySelectorAll('.bk-del').forEach((btn) => btn.addEventListener('click', async () => {
                await AutomationService.deleteBackup(btn.dataset.name);
                load();
            }));
        } catch {}
    }

    root.querySelector('#bk-create')?.addEventListener('click', async () => {
        await AutomationService.createBackup();
        load();
    });

    load();
    return () => {};
}
