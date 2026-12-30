import { isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
import { confirmAction, toastSuccess } from '../../core/notify.js';
import { NetworkService } from '../../services/network.service.js';

export function renderProxyPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight text-white">Proxy</h1>
            <p class="mt-1 font-mono text-xs text-slate-400">Reverse proxy routes &amp; container port exposure table</p>
        </div>
        <div class="grid gap-5 lg:grid-cols-12">
            ${isOperatorOrAbove() ? `
            <div class="lg:col-span-4 rounded-lg border border-[#172238] bg-[#090f1d] p-5">
                <h2 class="mb-4 font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">Add Proxy Route</h2>
                <form id="px-form" class="space-y-3">
                    <div><label class="mb-1 block text-xs text-slate-300">Domain / Path</label><input name="domain" required placeholder="api.local / /grafana" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 font-mono text-xs text-white"></div>
                    <div><label class="mb-1 block text-xs text-slate-300">Upstream Target</label><input name="upstream" required placeholder="http://127.0.0.1:3000" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 font-mono text-xs text-white"></div>
                    <label class="flex items-center gap-2 font-mono text-xs text-slate-400"><input type="checkbox" name="tls" checked class="rounded border-[#243454] bg-[#060a14] text-cyan-500"> TLS Enabled</label>
                    <button type="submit" class="w-full rounded-md bg-cyan-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-cyan-400">Save Route</button>
                </form>
            </div>` : ''}
            <div class="${isOperatorOrAbove() ? 'lg:col-span-8' : 'lg:col-span-12'} overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
                <div class="border-b border-[#162035] bg-[#0b1222] px-4 py-3 font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">Active Routes &amp; Discovered Ports</div>
                <table class="w-full text-left text-xs">
                    <thead class="border-b border-[#162035] font-mono text-[10px] uppercase text-slate-500"><tr><th class="px-4 py-3">Domain / Source</th><th class="px-4 py-3">Upstream</th><th class="px-4 py-3">TLS</th><th class="px-4 py-3 text-right">Action</th></tr></thead>
                    <tbody id="px-body" class="divide-y divide-[#131d31]"></tbody>
                </table>
            </div>
        </div>
    </div>`;

    async function load() {
        try {
            const data = await NetworkService.listProxy();
            const rows = data.routes || [];
            const body = root.querySelector('#px-body');
            body.innerHTML = rows.length
                ? rows.map((r) => `
                    <tr class="hover:bg-[#0f182c]/70">
                        <td class="px-4 py-3 font-mono text-white">${escapeHtml(r.domain)}</td>
                        <td class="px-4 py-3 font-mono text-cyan-400">${escapeHtml(r.upstream)}</td>
                        <td class="px-4 py-3 font-mono text-[11px] ${r.tls ? 'text-emerald-400' : 'text-slate-500'}">${r.tls ? '● tls' : 'http'}</td>
                        <td class="px-4 py-3 text-right font-mono text-[11px]">
                            ${r.id && isOperatorOrAbove() ? `<button type="button" data-id="${r.id}" class="px-del text-rose-400 hover:underline">delete</button>` : '<span class="text-slate-600">auto</span>'}
                        </td>
                    </tr>`).join('')
                : '<tr><td colspan="4" class="px-4 py-10 text-center font-mono text-xs text-slate-500">No proxy routes or exposed container ports found.</td></tr>';

            body.querySelectorAll('.px-del').forEach((b) => b.addEventListener('click', async () => {
                const ok = await confirmAction({
                    title: 'Hapus Proxy Route?',
                    message: 'Route proxy yang dipilih akan dihapus permanen.',
                    confirmText: 'Hapus Route',
                    danger: true,
                });
                if (!ok) return;
                await NetworkService.deleteProxy(b.dataset.id);
                toastSuccess('Proxy route berhasil dihapus.');
                load();
            }));
        } catch {}
    }

    root.querySelector('#px-form')?.addEventListener('submit', async (e) => {
        e.preventDefault();
        const fd = new FormData(e.target);
        const domain = fd.get('domain');
        await NetworkService.createProxy({ domain, upstream: fd.get('upstream'), tls: Boolean(fd.get('tls')) });
        toastSuccess(`Proxy route "${domain}" berhasil ditambahkan.`);
        e.target.reset();
        load();
    });

    load();
    return () => {};
}
