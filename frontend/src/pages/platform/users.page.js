import { getUser } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
import { confirmAction, toastSuccess } from '../../core/notify.js';
import { PlatformService } from '../../services/platform.service.js';

export function renderUsersPage(root) {
    const me = getUser();

    root.innerHTML = `
    <div class="space-y-5">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Users &amp; Roles</h1>
                <p id="u-sub" class="mt-1 font-mono text-xs text-slate-400">Role-based access control (Admin &amp; Operator) · PostgreSQL</p>
            </div>
            <button type="button" id="u-open-modal" class="inline-flex items-center gap-1.5 rounded-lg border border-cyan-500/35 bg-cyan-500/15 px-3.5 py-2 font-mono text-xs font-semibold text-cyan-300 transition hover:bg-cyan-500/25">
                <span>+ Buat Akun</span>
            </button>
        </div>

        <div class="grid grid-cols-3 gap-3">
            <div class="rounded-xl border border-[#172238] bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Total Akun</div>
                <div id="u-kpi-total" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0</div>
            </div>
            <div class="rounded-xl border border-indigo-500/25 bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-indigo-400">Admin</div>
                <div id="u-kpi-admin" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0</div>
            </div>
            <div class="rounded-xl border border-cyan-500/25 bg-[#0a101d] px-4 py-3.5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-cyan-400">Operator</div>
                <div id="u-kpi-op" class="mt-1.5 font-mono text-2xl font-semibold text-white tabular-nums">0</div>
            </div>
        </div>

        <div class="overflow-hidden rounded-xl border border-[#172238] bg-[#090f1d]">
            <div class="overflow-x-auto">
                <table class="w-full text-left text-xs">
                    <thead class="border-b border-[#162035] bg-[#0b1222] font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">
                        <tr>
                            <th class="px-4 py-3">Pengguna</th>
                            <th class="px-4 py-3">Role</th>
                            <th class="px-4 py-3">Status</th>
                            <th class="px-4 py-3 text-right">Aksi</th>
                        </tr>
                    </thead>
                    <tbody id="u-body" class="divide-y divide-[#131d31]"></tbody>
                </table>
            </div>
        </div>
    </div>`;

    function openCreateUserModal() {
        const prev = document.getElementById('u-create-modal');
        if (prev) prev.remove();

        const wrap = document.createElement('div');
        wrap.id = 'u-create-modal';
        wrap.className = 'fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4 backdrop-blur-xs';
        wrap.innerHTML = `
        <div class="w-full max-w-md rounded-2xl border border-[#1c2944] bg-[#0a101d] p-6 shadow-2xl">
            <div class="mb-4 flex items-center justify-between">
                <div>
                    <h3 class="text-base font-semibold text-white">Buat Akun Pengguna</h3>
                    <p class="mt-0.5 font-mono text-[11px] text-slate-400">Tambahkan akses Admin atau Operator ke PulseNode</p>
                </div>
                <button type="button" id="um-close" class="rounded p-1 text-slate-400 hover:text-white">&times;</button>
            </div>
            <form id="u-modal-form" class="space-y-3.5">
                <div>
                    <label class="mb-1 block text-xs text-slate-300">Nama Lengkap</label>
                    <input name="name" required placeholder="Budi Santoso" class="w-full rounded-lg border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white focus:border-cyan-500/60 focus:outline-none">
                </div>
                <div>
                    <label class="mb-1 block text-xs text-slate-300">Email</label>
                    <input name="email" type="email" required placeholder="operator2@monitoring.local" class="w-full rounded-lg border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white focus:border-cyan-500/60 focus:outline-none">
                </div>
                <div>
                    <label class="mb-1 block text-xs text-slate-300">Password</label>
                    <input name="password" type="password" required minlength="4" placeholder="••••••••" class="w-full rounded-lg border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white focus:border-cyan-500/60 focus:outline-none">
                </div>
                <div>
                    <label class="mb-1 block text-xs text-slate-300">Role</label>
                    <select name="role" class="w-full rounded-lg border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white focus:border-cyan-500/60 focus:outline-none">
                        <option value="operator" selected>Operator (Monitoring, Terminal, Container)</option>
                        <option value="admin">Admin (Full Akses &amp; Manajemen Server)</option>
                    </select>
                </div>
                <div class="flex justify-end gap-2 border-t border-[#162035] pt-4">
                    <button type="button" id="um-cancel" class="rounded-lg border border-[#1a2640] px-3.5 py-2 text-xs text-slate-400 hover:text-white">Batal</button>
                    <button type="submit" class="rounded-lg bg-cyan-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-cyan-400">Simpan Akun</button>
                </div>
            </form>
        </div>`;

        document.body.appendChild(wrap);
        wrap.querySelector('#um-close').onclick = () => wrap.remove();
        wrap.querySelector('#um-cancel').onclick = () => wrap.remove();
        wrap.addEventListener('click', (e) => {
            if (e.target === wrap) wrap.remove();
        });
        wrap.querySelector('#u-modal-form').onsubmit = async (e) => {
            e.preventDefault();
            const fd = new FormData(e.target);
            const name = String(fd.get('name') || '').trim();
            const role = String(fd.get('role') || 'operator');
            await PlatformService.createUser({
                name,
                email: String(fd.get('email') || '').trim(),
                password: String(fd.get('password') || ''),
                role,
            });
            toastSuccess(`Akun "${name}" (${role}) berhasil dibuat.`, 'Akun Ditambahkan');
            wrap.remove();
            load();
        };
    }

    async function load() {
        try {
            const data = await PlatformService.listUsers();
            const users = data.users || [];
            const admins = users.filter((u) => u.role === 'admin').length;
            const ops = users.length - admins;

            root.querySelector('#u-kpi-total').textContent = users.length;
            root.querySelector('#u-kpi-admin').textContent = admins;
            root.querySelector('#u-kpi-op').textContent = ops;
            root.querySelector('#u-sub').textContent = `${users.length} akun terdaftar (${admins} admin · ${ops} operator) · PostgreSQL`;

            const body = root.querySelector('#u-body');
            body.innerHTML = users.map((u) => {
                const effRole = u.role === 'admin' ? 'admin' : 'operator';
                const initials = String(u.name || 'U').split(/\s+/).filter(Boolean).slice(0, 2).map((s) => s[0].toUpperCase()).join('');
                const isSelf = me && String(me.id) === String(u.id);
                return `
                <tr class="hover:bg-[#0f182c]/70">
                    <td class="px-4 py-3.5">
                        <div class="flex items-center gap-3">
                            <span class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border font-mono text-[11px] font-bold ${effRole === 'admin' ? 'border-indigo-500/35 bg-indigo-500/15 text-indigo-300' : 'border-cyan-500/35 bg-cyan-500/15 text-cyan-300'}">${escapeHtml(initials)}</span>
                            <div>
                                <div class="font-medium text-white">${escapeHtml(u.name)} ${isSelf ? '<span class="ml-1 rounded bg-emerald-500/15 px-1.5 py-0.5 font-mono text-[9px] text-emerald-300">anda</span>' : ''}</div>
                                <div class="font-mono text-[11px] text-slate-400">${escapeHtml(u.email)}</div>
                            </div>
                        </div>
                    </td>
                    <td class="px-4 py-3.5 font-mono">
                        <select data-uid="${u.id}" class="u-role rounded-md border border-[#1a2640] bg-[#060a14] px-2.5 py-1 text-xs text-slate-200 focus:border-cyan-500/50 focus:outline-none">
                            <option value="operator" ${effRole === 'operator' ? 'selected' : ''}>operator</option>
                            <option value="admin" ${effRole === 'admin' ? 'selected' : ''}>admin</option>
                        </select>
                    </td>
                    <td class="px-4 py-3.5 font-mono">
                        <label class="inline-flex cursor-pointer items-center gap-1.5 text-xs ${u.is_active ? 'text-emerald-400' : 'text-slate-500'}">
                            <input type="checkbox" data-uid="${u.id}" class="u-active rounded border-[#243454] bg-[#060a14] text-emerald-500 focus:ring-0" ${u.is_active ? 'checked' : ''}>
                            <span>${u.is_active ? 'Aktif' : 'Nonaktif'}</span>
                        </label>
                    </td>
                    <td class="px-4 py-3.5 text-right font-mono space-x-1.5 whitespace-nowrap">
                        <button type="button" data-uid="${u.id}" data-name="${escapeHtml(u.name)}" class="u-save rounded-md border border-cyan-500/30 bg-cyan-500/10 px-3 py-1 text-[11px] text-cyan-300 hover:bg-cyan-500/20">Simpan</button>
                        ${!isSelf ? `<button type="button" data-uid="${u.id}" data-name="${escapeHtml(u.name)}" class="u-del rounded-md border border-rose-500/25 bg-rose-500/10 px-2.5 py-1 text-[11px] text-rose-300 hover:bg-rose-500/20">Hapus</button>` : ''}
                    </td>
                </tr>`;
            }).join('') || `<tr><td colspan="4" class="px-4 py-10 text-center font-mono text-xs text-slate-500">Belum ada pengguna.</td></tr>`;

            body.querySelectorAll('.u-save').forEach((btn) => btn.addEventListener('click', async () => {
                const uid = btn.dataset.uid;
                const role = root.querySelector(`.u-role[data-uid="${uid}"]`).value;
                const is_active = root.querySelector(`.u-active[data-uid="${uid}"]`).checked;
                await PlatformService.updateUser(uid, { role, is_active });
                toastSuccess(`Akun "${btn.dataset.name}" diubah ke ${role} (${is_active ? 'aktif' : 'nonaktif'}).`, 'Pengguna Diperbarui');
                load();
            }));

            body.querySelectorAll('.u-del').forEach((btn) => btn.addEventListener('click', async () => {
                const ok = await confirmAction({
                    title: `Hapus Akun "${btn.dataset.name}"?`,
                    message: 'Akun pengguna ini akan dihapus permanen dan tidak bisa login kembali.',
                    confirmText: 'Hapus Akun',
                    danger: true,
                });
                if (!ok) return;
                await PlatformService.deleteUser(btn.dataset.uid);
                toastSuccess(`Akun "${btn.dataset.name}" berhasil dihapus.`);
                load();
            }));
        } catch {}
    }

    root.querySelector('#u-open-modal').addEventListener('click', openCreateUserModal);
    load();
    return () => {};
}
