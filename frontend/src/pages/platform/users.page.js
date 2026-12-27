import { escapeHtml } from '../../core/format.js';
import { PlatformService } from '../../services/platform.service.js';

export function renderUsersPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight text-white">Users &amp; Roles</h1>
            <p class="mt-1 font-mono text-xs text-slate-400">Role-based access control managed by Rust Axum + SQLite</p>
        </div>
        <div class="grid gap-5 lg:grid-cols-12">
            <div class="lg:col-span-4 rounded-lg border border-[#172238] bg-[#090f1d] p-5">
                <h2 class="mb-4 font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">Create User</h2>
                <form id="u-form" class="space-y-3">
                    <div><label class="mb-1 block text-xs text-slate-300">Name</label><input name="name" required class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white"></div>
                    <div><label class="mb-1 block text-xs text-slate-300">Email</label><input name="email" type="email" required class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white"></div>
                    <div><label class="mb-1 block text-xs text-slate-300">Password</label><input name="password" type="password" required class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white"></div>
                    <div><label class="mb-1 block text-xs text-slate-300">Role</label><select name="role" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white"><option value="viewer">viewer</option><option value="operator">operator</option><option value="admin">admin</option></select></div>
                    <button type="submit" class="w-full rounded-md bg-cyan-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-cyan-400">Create Account</button>
                </form>
            </div>
            <div class="lg:col-span-8 overflow-hidden rounded-lg border border-[#172238] bg-[#090f1d]">
                <table class="w-full text-left text-xs">
                    <thead class="border-b border-[#162035] bg-[#0b1222] font-mono text-[10px] uppercase text-slate-500"><tr><th class="px-4 py-3">User</th><th class="px-4 py-3 text-right">Role &amp; State</th></tr></thead>
                    <tbody id="u-body" class="divide-y divide-[#131d31]"></tbody>
                </table>
            </div>
        </div>
    </div>`;

    async function load() {
        try {
            const data = await PlatformService.listUsers();
            root.querySelector('#u-body').innerHTML = (data.users || []).map((u) => `
                <tr class="hover:bg-[#0f182c]/70">
                    <td class="px-4 py-3"><div class="font-medium text-white">${escapeHtml(u.name)}</div><div class="font-mono text-[11px] text-slate-500">${escapeHtml(u.email)}</div></td>
                    <td class="px-4 py-3 text-right font-mono">
                        <div class="inline-flex items-center gap-2">
                            <select data-uid="${u.id}" class="u-role rounded border border-[#1a2640] bg-[#060a14] px-2 py-1 text-xs text-slate-200">
                                ${['admin', 'operator', 'viewer'].map((r) => `<option value="${r}" ${u.role === r ? 'selected' : ''}>${r}</option>`).join('')}
                            </select>
                            <label class="inline-flex items-center gap-1 text-[11px] text-slate-300"><input type="checkbox" data-uid="${u.id}" class="u-active rounded border-[#243454] bg-[#060a14]" ${u.is_active ? 'checked' : ''}> active</label>
                            <button type="button" data-uid="${u.id}" class="u-save rounded border border-[#1a2640] bg-[#0a101d] px-2.5 py-1 text-[11px] text-cyan-300">Save</button>
                        </div>
                    </td>
                </tr>`).join('');

            root.querySelectorAll('.u-save').forEach((btn) => btn.addEventListener('click', async () => {
                const uid = btn.dataset.uid;
                const role = root.querySelector(`.u-role[data-uid="${uid}"]`).value;
                const is_active = root.querySelector(`.u-active[data-uid="${uid}"]`).checked;
                await PlatformService.updateUser(uid, { role, is_active });
                load();
            }));
        } catch {}
    }

    root.querySelector('#u-form').addEventListener('submit', async (e) => {
        e.preventDefault();
        const fd = new FormData(e.target);
        await PlatformService.createUser({ name: fd.get('name'), email: fd.get('email'), password: fd.get('password'), role: fd.get('role') });
        e.target.reset();
        load();
    });

    load();
    return () => {};
}
