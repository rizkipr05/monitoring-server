import { getToken, isAdmin, isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml, formatBytes } from '../../core/format.js';
import { confirmAction, toastError, toastSuccess } from '../../core/notify.js';
import { AutomationService } from '../../services/automation.service.js';

export function renderBackupsPage(root) {
    root.innerHTML = `
    <div class="space-y-6">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Databases &amp; Backups</h1>
                <p id="bk-sub" class="mt-1 font-mono text-xs text-slate-400">Inspeksi schema database per container &amp; kelola file backup SQL</p>
            </div>
            <button type="button" id="bk-refresh" class="rounded-lg border border-[#18233a] bg-[#0a101d] px-3 py-1.5 font-mono text-xs text-slate-300 hover:text-white">↻ Refresh</button>
        </div>

        <!-- Section 1: Database per Container -->
        <section class="space-y-3">
            <div class="flex items-center justify-between">
                <h2 class="font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-400">Database Container Terdeteksi</h2>
                <span id="bk-db-count" class="font-mono text-[11px] text-slate-500">memuat...</span>
            </div>
            <div id="bk-db-grid" class="grid gap-3.5 md:grid-cols-2 lg:grid-cols-3"></div>
        </section>

        <!-- Section 2: Backup SQL Files -->
        <section class="overflow-hidden rounded-xl border border-[#172238] bg-[#090f1d]">
            <div class="flex items-center justify-between border-b border-[#162035] bg-[#0b1222] px-4 py-3">
                <span class="font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-400">File Backup Tersimpan</span>
                <span id="bk-file-count" class="font-mono text-[11px] text-slate-500">0 files</span>
            </div>
            <div class="overflow-x-auto">
                <table class="w-full text-left text-xs">
                    <thead class="border-b border-[#162035] font-mono text-[10px] uppercase text-slate-500">
                        <tr><th class="px-4 py-3">File Backup</th><th class="px-4 py-3">Ukuran</th><th class="px-4 py-3">Dibuat</th><th class="px-4 py-3 text-right">Aksi</th></tr>
                    </thead>
                    <tbody id="bk-body" class="divide-y divide-[#131d31] font-mono"></tbody>
                </table>
            </div>
        </section>
    </div>`;

    async function openSchemaModal(serverId, containerName) {
        const prev = document.getElementById('bk-schema-modal');
        if (prev) prev.remove();

        const wrap = document.createElement('div');
        wrap.id = 'bk-schema-modal';
        wrap.className = 'fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4 backdrop-blur-xs';
        wrap.innerHTML = `
        <div class="flex max-h-[86vh] w-full max-w-4xl flex-col overflow-hidden rounded-2xl border border-[#1c2944] bg-[#0a101d] shadow-2xl">
            <div class="flex items-center justify-between border-b border-[#162035] bg-[#0d1526] px-5 py-4">
                <div>
                    <h3 class="text-base font-semibold text-white">Schema Database · ${escapeHtml(containerName)}</h3>
                    <p id="sm-sub" class="mt-0.5 font-mono text-[11px] text-slate-400">membaca daftar database, tabel &amp; kolom...</p>
                </div>
                <button type="button" id="sm-close" class="rounded-lg p-1.5 text-slate-400 hover:bg-white/10 hover:text-white">&times;</button>
            </div>
            <div id="sm-body" class="flex-1 overflow-y-auto p-5">
                <div class="py-12 text-center font-mono text-xs text-slate-400">Mengambil schema dari dalam container ${escapeHtml(containerName)}...</div>
            </div>
        </div>`;

        document.body.appendChild(wrap);
        wrap.querySelector('#sm-close').onclick = () => wrap.remove();
        wrap.addEventListener('click', (e) => {
            if (e.target === wrap) wrap.remove();
        });

        try {
            const res = await AutomationService.inspectDbSchema(serverId, containerName);
            const body = wrap.querySelector('#sm-body');
            if (!res.ok) {
                wrap.querySelector('#sm-sub').textContent = 'Gagal membaca schema';
                body.innerHTML = `<div class="rounded-xl border border-rose-500/30 bg-rose-500/10 p-4 font-mono text-xs text-rose-300">${escapeHtml(res.error || 'Error inspecting schema')}</div>`;
                return;
            }

            const dbs = res.databases || [];
            wrap.querySelector('#sm-sub').textContent = `${String(res.engine || '').toUpperCase()} · ${res.image || ''} · ${dbs.length} database`;

            if (!dbs.length) {
                body.innerHTML = `<div class="py-8 text-center font-mono text-xs text-slate-500">Tidak ada user database di container ini.</div>`;
                return;
            }

            let activeDb = dbs[0].name;
            const renderSchemaContent = () => {
                const dbObj = dbs.find((d) => d.name === activeDb) || dbs[0];
                const tables = dbObj.tables || [];

                const tabsHtml = dbs.map((d) => `
                    <button type="button" data-db="${escapeHtml(d.name)}" class="sm-db-tab rounded-lg border px-3 py-1.5 font-mono text-xs transition ${d.name === dbObj.name ? 'border-cyan-500/40 bg-cyan-500/15 text-cyan-300 font-semibold' : 'border-[#1a2640] bg-[#070b15] text-slate-400 hover:text-white'}">
                        ${escapeHtml(d.name)} <span class="ml-1 text-[10px] opacity-70">(${d.tables_count ?? tables.length})</span>
                    </button>
                `).join('');

                const tablesHtml = tables.length
                    ? tables.map((t) => `
                        <div class="overflow-hidden rounded-xl border border-[#172238] bg-[#070c17]">
                            <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[#162035] bg-[#0c1425] px-4 py-2.5">
                                <div class="flex items-center gap-2 font-mono text-xs">
                                    <span class="font-semibold text-white">${escapeHtml(t.name)}</span>
                                    <span class="text-slate-500">${escapeHtml(t.schema)}</span>
                                </div>
                                <div class="flex items-center gap-3 font-mono text-[11px] text-slate-400">
                                    <span>${Number(t.rows || 0).toLocaleString()} rows</span>
                                    <span class="text-cyan-400">${escapeHtml(t.size_pretty || '-')}</span>
                                </div>
                            </div>
                            <div class="overflow-x-auto">
                                <table class="w-full text-left font-mono text-[11px]">
                                    <thead class="border-b border-[#131d31] text-[10px] uppercase text-slate-500">
                                        <tr><th class="px-4 py-2">Kolom</th><th class="px-4 py-2">Tipe</th><th class="px-4 py-2">Null</th><th class="px-4 py-2">Key</th></tr>
                                    </thead>
                                    <tbody class="divide-y divide-[#111a2d]">
                                        ${(t.columns || []).map((col) => `
                                            <tr>
                                                <td class="px-4 py-1.5 text-slate-200">${escapeHtml(col.name)}</td>
                                                <td class="px-4 py-1.5 text-amber-300">${escapeHtml(col.type)}</td>
                                                <td class="px-4 py-1.5 text-slate-400">${col.nullable ? 'YES' : 'NOT NULL'}</td>
                                                <td class="px-4 py-1.5 text-cyan-400">${escapeHtml(col.key || '-')}</td>
                                            </tr>
                                        `).join('')}
                                    </tbody>
                                </table>
                            </div>
                        </div>
                    `).join('')
                    : `<div class="rounded-xl border border-dashed border-[#172238] p-6 text-center font-mono text-xs text-slate-500">${escapeHtml(dbObj.size_pretty || 'Belum ada tabel di database ini.')}</div>`;

                body.innerHTML = `
                    <div class="space-y-4">
                        <div class="flex flex-wrap items-center justify-between gap-2">
                            <div class="flex flex-wrap gap-2">${tabsHtml}</div>
                            ${isOperatorOrAbove() ? `<button type="button" id="sm-dump-db" data-db="${escapeHtml(dbObj.name)}" class="rounded-lg border border-emerald-500/35 bg-emerald-500/15 px-3 py-1.5 font-mono text-xs font-semibold text-emerald-300 hover:bg-emerald-500/25">Backup DB "${escapeHtml(dbObj.name)}" (.sql)</button>` : ''}
                        </div>
                        <div class="space-y-3">${tablesHtml}</div>
                    </div>
                `;

                body.querySelectorAll('.sm-db-tab').forEach((btn) => {
                    btn.onclick = () => {
                        activeDb = btn.dataset.db;
                        renderSchemaContent();
                    };
                });
                body.querySelector('#sm-dump-db')?.addEventListener('click', async (e) => {
                    const b = e.currentTarget;
                    b.disabled = true;
                    b.textContent = 'Membackup...';
                    try {
                        const out = await AutomationService.createBackup({
                            server_id: Number(serverId),
                            container_name: containerName,
                            db_name: b.dataset.db,
                        });
                        toastSuccess(`Backup "${out.name}" (${formatBytes(out.size_bytes || 0)}) berhasil dibuat.`, 'Backup Selesai');
                        load();
                    } finally {
                        b.disabled = false;
                        b.textContent = `Backup DB "${b.dataset.db}" (.sql)`;
                    }
                });
            };
            renderSchemaContent();
        } catch (err) {
            wrap.querySelector('#sm-body').innerHTML = `<div class="rounded-xl border border-rose-500/30 bg-rose-500/10 p-4 font-mono text-xs text-rose-300">${escapeHtml(err.message)}</div>`;
        }
    }

    async function openViewBackupModal(name) {
        const prev = document.getElementById('bk-view-modal');
        if (prev) prev.remove();

        const wrap = document.createElement('div');
        wrap.id = 'bk-view-modal';
        wrap.className = 'fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4 backdrop-blur-xs';
        wrap.innerHTML = `
        <div class="flex max-h-[86vh] w-full max-w-4xl flex-col overflow-hidden rounded-2xl border border-[#1c2944] bg-[#0a101d] shadow-2xl">
            <div class="flex items-center justify-between border-b border-[#162035] bg-[#0d1526] px-5 py-4">
                <div>
                    <h3 class="font-mono text-sm font-semibold text-white">${escapeHtml(name)}</h3>
                    <p id="vm-sub" class="mt-0.5 font-mono text-[11px] text-slate-400">memuat isi file SQL...</p>
                </div>
                <div class="flex items-center gap-2">
                    <button type="button" id="vm-dl" class="rounded-lg border border-cyan-500/35 bg-cyan-500/15 px-3 py-1.5 font-mono text-xs text-cyan-300 hover:bg-cyan-500/25">Download .sql</button>
                    <button type="button" id="vm-close" class="rounded-lg p-1.5 text-slate-400 hover:bg-white/10 hover:text-white">&times;</button>
                </div>
            </div>
            <pre id="vm-code" class="flex-1 overflow-auto bg-[#050811] p-4 font-mono text-[11px] leading-relaxed text-slate-200 whitespace-pre"></pre>
        </div>`;

        document.body.appendChild(wrap);
        wrap.querySelector('#vm-close').onclick = () => wrap.remove();
        wrap.addEventListener('click', (e) => {
            if (e.target === wrap) wrap.remove();
        });
        wrap.querySelector('#vm-dl').onclick = () => triggerDownload(name);

        try {
            const res = await AutomationService.viewBackup(name);
            wrap.querySelector('#vm-sub').textContent = `${formatBytes(res.size_bytes || 0)} · ${res.total_lines || 0} baris${res.truncated ? ' (menampilkan 350 baris pertama)' : ''}`;
            wrap.querySelector('#vm-code').textContent = res.content || '-- File kosong --';
        } catch (err) {
            wrap.querySelector('#vm-code').textContent = `Gagal membaca file: ${err.message}`;
        }
    }

    async function triggerDownload(name) {
        try {
            const res = await fetch(`/api/v1/backups/${encodeURIComponent(name)}/download`, {
                headers: { Authorization: `Bearer ${getToken()}` },
            });
            if (!res.ok) throw new Error(`HTTP ${res.status}`);
            const blob = await res.blob();
            const url = URL.createObjectURL(blob);
            const a = document.createElement('a');
            a.href = url;
            a.download = name;
            document.body.appendChild(a);
            a.click();
            a.remove();
            URL.revokeObjectURL(url);
            toastSuccess(`File "${name}" mulai diunduh.`);
        } catch (err) {
            toastError(`Gagal download: ${err.message}`);
        }
    }

    async function load() {
        try {
            const [dbData, bkData] = await Promise.all([
                AutomationService.listDbContainers(),
                AutomationService.listBackups(),
            ]);

            const dbs = dbData.containers || [];
            const list = bkData.backups || [];

            root.querySelector('#bk-db-count').textContent = `${dbs.length} database container`;
            root.querySelector('#bk-file-count').textContent = `${list.length} files`;
            root.querySelector('#bk-sub').textContent = `${dbs.length} database container terdeteksi · ${list.length} file backup SQL`;

            root.querySelector('#bk-db-grid').innerHTML = dbs.length
                ? dbs.map((c) => {
                    const up = c.state === 'running';
                    return `
                    <div class="rounded-xl border border-amber-500/25 bg-[#0a101d] p-4 flex flex-col justify-between gap-3">
                        <div class="space-y-1.5">
                            <div class="flex items-start justify-between gap-2">
                                <div class="min-w-0">
                                    <div class="truncate text-sm font-semibold text-white">${escapeHtml(c.name)}</div>
                                    <div class="truncate font-mono text-[11px] text-slate-400">${escapeHtml(c.project)} · ${escapeHtml(c.server_name)}</div>
                                </div>
                                <span class="shrink-0 rounded-full border px-2 py-0.5 font-mono text-[10px] ${up ? 'border-emerald-500/40 bg-emerald-500/10 text-emerald-400' : 'border-slate-600/50 text-slate-400'}">${escapeHtml(c.state)}</span>
                            </div>
                            <div class="flex flex-wrap items-center gap-2 font-mono text-[11px]">
                                <span class="rounded border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 text-[10px] uppercase text-amber-300">${escapeHtml(c.engine)}</span>
                                <span class="text-slate-400 truncate">${escapeHtml(c.image)}</span>
                            </div>
                        </div>
                        <div class="flex items-center gap-2 border-t border-[#162035] pt-3 font-mono text-[11px]">
                            <button type="button" data-sid="${c.server_id}" data-cname="${escapeHtml(c.name)}" class="bk-schema flex-1 rounded-lg border border-cyan-500/30 bg-cyan-500/10 px-3 py-1.5 text-cyan-300 hover:bg-cyan-500/20">Lihat Schema</button>
                            ${isOperatorOrAbove() ? `<button type="button" data-sid="${c.server_id}" data-cname="${escapeHtml(c.name)}" class="bk-dump rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-1.5 text-emerald-300 hover:bg-emerald-500/20">Backup .sql</button>` : ''}
                        </div>
                    </div>`;
                }).join('')
                : `<div class="col-span-full rounded-xl border border-dashed border-[#172238] bg-[#0a101d] p-8 text-center font-mono text-xs text-slate-500">Belum ada container database yang terdeteksi.</div>`;

            root.querySelector('#bk-body').innerHTML = list.map((b) => `
                <tr class="hover:bg-[#0f182c]/70">
                    <td class="px-4 py-3 text-white">${escapeHtml(b.name)}</td>
                    <td class="px-4 py-3 text-cyan-400">${formatBytes(b.size_bytes)}</td>
                    <td class="px-4 py-3 text-slate-400">${escapeHtml(b.created_at)}</td>
                    <td class="px-4 py-3 text-right space-x-2 whitespace-nowrap">
                        <button type="button" data-name="${escapeHtml(b.name)}" class="bk-view text-cyan-300 hover:underline">Lihat Isi</button>
                        <button type="button" data-name="${escapeHtml(b.name)}" class="bk-dl text-emerald-300 hover:underline">Download</button>
                        ${isAdmin() ? `<button type="button" data-name="${escapeHtml(b.name)}" class="bk-del text-rose-400 hover:underline">Hapus</button>` : ''}
                    </td>
                </tr>`).join('') || '<tr><td colspan="4" class="px-4 py-10 text-center text-slate-500">Belum ada file backup. Klik "Backup .sql" pada salah satu container database di atas.</td></tr>';

            root.querySelectorAll('.bk-schema').forEach((btn) => {
                btn.onclick = () => openSchemaModal(btn.dataset.sid, btn.dataset.cname);
            });
            root.querySelectorAll('.bk-dump').forEach((btn) => {
                btn.onclick = async () => {
                    btn.disabled = true;
                    const oldTxt = btn.textContent;
                    btn.textContent = 'Membackup...';
                    try {
                        const res = await AutomationService.createBackup({
                            server_id: Number(btn.dataset.sid),
                            container_name: btn.dataset.cname,
                        });
                        toastSuccess(`Backup "${res.name}" (${formatBytes(res.size_bytes || 0)}) tersimpan.`, 'Backup Berhasil');
                        load();
                    } finally {
                        btn.disabled = false;
                        btn.textContent = oldTxt;
                    }
                };
            });
            root.querySelectorAll('.bk-view').forEach((btn) => {
                btn.onclick = () => openViewBackupModal(btn.dataset.name);
            });
            root.querySelectorAll('.bk-dl').forEach((btn) => {
                btn.onclick = () => triggerDownload(btn.dataset.name);
            });
            root.querySelectorAll('.bk-del').forEach((btn) => {
                btn.onclick = async () => {
                    const name = btn.dataset.name;
                    const ok = await confirmAction({
                        title: 'Hapus File Backup?',
                        message: `File backup "${name}" akan dihapus permanen.`,
                        confirmText: 'Hapus Backup',
                        danger: true,
                    });
                    if (!ok) return;
                    await AutomationService.deleteBackup(name);
                    toastSuccess(`File backup "${name}" berhasil dihapus.`);
                    load();
                };
            });
        } catch {}
    }

    root.querySelector('#bk-refresh')?.addEventListener('click', load);
    load();
    return () => {};
}
