import { isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
import { toastError, toastSuccess } from '../../core/notify.js';
import { ContainersService } from '../../services/containers.service.js';

export function renderTemplatesPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Templates</h1>
                <p class="mt-1 font-mono text-xs text-slate-400">One-click container &amp; monitoring service blueprints dispatched via Rust</p>
            </div>
            <div id="tpl-msg" class="font-mono text-xs text-emerald-400"></div>
        </div>
        <div id="tpl-grid" class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3"></div>
    </div>`;

    async function load() {
        try {
            const data = await ContainersService.templates();
            root.querySelector('#tpl-grid').innerHTML = (data.templates || []).map((t) => `
                <div class="flex flex-col justify-between rounded-lg border border-[#172238] bg-[#0a101d] p-5 transition hover:border-cyan-500/40">
                    <div>
                        <div class="flex items-center justify-between">
                            <span class="text-sm font-semibold text-white">${escapeHtml(t.name)}</span>
                            <span class="rounded-full border border-cyan-500/30 bg-cyan-500/10 px-2 py-0.5 font-mono text-[10px] text-cyan-300">${escapeHtml(t.category)}</span>
                        </div>
                        <p class="mt-2 text-xs leading-relaxed text-slate-400">${escapeHtml(t.description)}</p>
                        <div class="mt-3 rounded border border-[#162035] bg-[#060a14] px-3 py-2 font-mono text-[11px] text-slate-300">
                            ${escapeHtml(t.image)} <span class="text-emerald-400">${escapeHtml(t.ports || '')}</span>
                        </div>
                    </div>
                    <div class="mt-4 flex items-center justify-between border-t border-[#162035] pt-3">
                        <span class="font-mono text-[10px] text-slate-500">${escapeHtml(t.runtime)}</span>
                        ${isOperatorOrAbove()
                            ? `<button type="button" data-id="${escapeHtml(t.id)}" class="tpl-deploy rounded-md border border-cyan-500/30 bg-cyan-500/15 px-3 py-1 font-mono text-[11px] font-medium text-cyan-300 hover:bg-cyan-500/25">Deploy</button>`
                            : `<span class="font-mono text-[10px] text-slate-600">operator required</span>`}
                    </div>
                </div>
            `).join('');

            root.querySelectorAll('.tpl-deploy').forEach((btn) => {
                btn.addEventListener('click', async () => {
                    const msg = root.querySelector('#tpl-msg');
                    msg.textContent = 'Deploying via Rust backend...';
                    try {
                        const res = await ContainersService.deployTemplate(btn.dataset.id);
                        const detail = res.message || 'Container berhasil di-deploy!';
                        msg.textContent = detail;
                        if (res.ok === false) {
                            toastError(detail, 'Deploy Gagal');
                        } else {
                            toastSuccess(detail, 'Template Di-deploy');
                        }
                    } catch (err) {
                        msg.textContent = `Deploy failed: ${err.message}`;
                    }
                });
            });
        } catch {}
    }

    load();
    return () => {};
}
