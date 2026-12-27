import { isAdmin } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
import { PlatformService } from '../../services/platform.service.js';

export function renderRegistriesPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight text-white">Registries</h1>
            <p class="mt-1 font-mono text-xs text-slate-400">OCI / Docker container registries configured for fleet pulls</p>
        </div>
        <div class="grid gap-5 lg:grid-cols-12">
            ${isAdmin() ? `
            <div class="lg:col-span-4 rounded-lg border border-[#172238] bg-[#090f1d] p-5">
                <h2 class="mb-4 font-mono text-[10px] uppercase tracking-widest text-slate-500">Add Registry</h2>
                <form id="reg-form" class="space-y-3">
                    <div><label class="mb-1 block text-xs text-slate-300">Name</label><input name="name" required placeholder="GHCR / Docker Hub" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white"></div>
                    <div><label class="mb-1 block text-xs text-slate-300">Registry URL</label><input name="url" required placeholder="ghcr.io" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 font-mono text-xs text-white"></div>
                    <div><label class="mb-1 block text-xs text-slate-300">Username</label><input name="username" placeholder="optional" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 font-mono text-xs text-white"></div>
                    <button type="submit" class="w-full rounded-md bg-cyan-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-cyan-400">Save Registry</button>
                </form>
            </div>` : ''}
            <div class="${isAdmin() ? 'lg:col-span-8' : 'lg:col-span-12'} overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
                <table class="w-full text-left text-xs">
                    <thead class="border-b border-[#162035] bg-[#0b1222] font-mono text-[10px] uppercase text-slate-500"><tr><th class="px-4 py-3">Name</th><th class="px-4 py-3">URL</th><th class="px-4 py-3">Username</th><th class="px-4 py-3 text-right">Action</th></tr></thead>
                    <tbody id="reg-body" class="divide-y divide-[#131d31] font-mono"></tbody>
                </table>
            </div>
        </div>
    </div>`;

    async function load() {
        try {
            const data = await PlatformService.listRegistries();
            root.querySelector('#reg-body').innerHTML = (data.registries || []).map((r) => `
                <tr class="hover:bg-[#0f182c]/70">
                    <td class="px-4 py-3 font-sans font-medium text-white">${escapeHtml(r.name)}</td>
                    <td class="px-4 py-3 text-cyan-400">${escapeHtml(r.url)}</td>
                    <td class="px-4 py-3 text-slate-400">${escapeHtml(r.username || 'anonymous')}</td>
                    <td class="px-4 py-3 text-right">${isAdmin() ? `<button type="button" data-id="${r.id}" class="reg-del text-rose-400 hover:underline">delete</button>` : '-'}</td>
                </tr>`).join('') || '<tr><td colspan="4" class="px-4 py-10 text-center text-slate-500">No custom registries added (Docker Hub default active).</td></tr>';

            root.querySelectorAll('.reg-del').forEach((b) => b.addEventListener('click', async () => {
                await PlatformService.deleteRegistry(b.dataset.id);
                load();
            }));
        } catch {}
    }

    root.querySelector('#reg-form')?.addEventListener('submit', async (e) => {
        e.preventDefault();
        const fd = new FormData(e.target);
        await PlatformService.createRegistry({ name: fd.get('name'), url: fd.get('url'), username: fd.get('username') });
        e.target.reset();
        load();
    });

    load();
    return () => {};
}
