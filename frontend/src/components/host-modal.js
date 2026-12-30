import { FleetService } from '../services/fleet.service.js';
import { toastError, toastSuccess } from '../core/notify.js';

export function openAddHostModal(onCreated) {
    const existing = document.getElementById('global-host-modal');
    if (existing) existing.remove();

    let mode = 'ssh';

    const wrap = document.createElement('div');
    wrap.id = 'global-host-modal';
    wrap.className = 'fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4 backdrop-blur-xs';
    wrap.innerHTML = `
    <div class="w-full max-w-lg rounded-2xl border border-[#1c2944] bg-[#0a101d] p-6 shadow-2xl">
        <div class="mb-4 flex items-center justify-between">
            <div>
                <h3 class="text-base font-semibold text-white">Tambah Server Monitoring</h3>
                <p class="mt-0.5 font-mono text-[11px] text-slate-400">Multi-Provider VPS / Cloud / Local via SSH atau Agent Token</p>
            </div>
            <button type="button" id="gm-close" class="rounded p-1 text-slate-400 hover:text-white">&times;</button>
        </div>

        <div class="mb-4 grid grid-cols-2 gap-1.5 rounded-lg border border-[#18233a] bg-[#060a14] p-1 font-mono text-xs">
            <button type="button" data-mode="ssh" class="gm-tab rounded-md bg-cyan-500/15 py-1.5 text-cyan-300 border border-cyan-500/30 font-semibold">SSH Auto-Connect (VPS/Cloud)</button>
            <button type="button" data-mode="agent" class="gm-tab rounded-md py-1.5 text-slate-400 hover:text-white border border-transparent">Push Agent Token</button>
        </div>

        <form id="gm-form" class="space-y-3.5">
            <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div>
                    <label class="mb-1 block text-xs text-slate-300">Nama Server</label>
                    <input name="name" required placeholder="Server UP3TJ / Prod VPS" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white focus:border-cyan-500/60 focus:outline-none">
                </div>
                <div>
                    <label class="mb-1 block text-xs text-slate-300">Provider Server</label>
                    <select name="provider" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white focus:border-cyan-500/60 focus:outline-none">
                        <option value="hostinger">Hostinger VPS</option>
                        <option value="tailscale">Tailscale / Private LAN</option>
                        <option value="aws">AWS EC2 / Lightsail</option>
                        <option value="gcp">Google Cloud (GCP)</option>
                        <option value="digitalocean">DigitalOcean Droplet</option>
                        <option value="biznet">Biznet Gio Cloud</option>
                        <option value="idcloudhost">IDCloudHost</option>
                        <option value="vultr">Vultr</option>
                        <option value="vps">Bare Metal / VPS Lainnya</option>
                    </select>
                </div>
            </div>

            <div id="gm-ssh-fields" class="space-y-3 rounded-xl border border-cyan-500/20 bg-cyan-500/5 p-3.5">
                <div class="grid grid-cols-3 gap-2.5">
                    <div class="col-span-2">
                        <label class="mb-1 block text-[11px] text-cyan-300">Host / IP SSH</label>
                        <input id="gm-host" name="ssh_host" placeholder="100.65.17.40" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-1.5 font-mono text-xs text-white">
                    </div>
                    <div>
                        <label class="mb-1 block text-[11px] text-slate-300">Port SSH</label>
                        <input id="gm-port" name="ssh_port" type="number" value="22" min="1" max="65535" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-1.5 font-mono text-xs text-white">
                    </div>
                </div>
                <div class="grid grid-cols-2 gap-2.5">
                    <div>
                        <label class="mb-1 block text-[11px] text-slate-300">Username SSH</label>
                        <input id="gm-user" name="ssh_user" placeholder="up3tj / root / ubuntu" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-1.5 font-mono text-xs text-white">
                    </div>
                    <div>
                        <label class="mb-1 block text-[11px] text-slate-300">Password SSH</label>
                        <input id="gm-pass" name="ssh_password" type="password" placeholder="••••••••" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-1.5 font-mono text-xs text-white">
                    </div>
                </div>
                <div class="flex items-center justify-between gap-2 pt-1">
                    <button type="button" id="gm-test-ssh" class="rounded-md border border-cyan-500/35 bg-[#081222] px-3 py-1.5 font-mono text-[11px] text-cyan-300 hover:bg-cyan-500/15">Test Koneksi SSH</button>
                    <span id="gm-ssh-status" class="truncate font-mono text-[11px] text-slate-400"></span>
                </div>
            </div>

            <div class="grid grid-cols-3 gap-3">
                <div><label class="mb-1 block font-mono text-[10px] text-slate-400">Alert CPU %</label><input name="cpu" type="number" value="80" min="10" max="100" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-1.5 font-mono text-xs text-white"></div>
                <div><label class="mb-1 block font-mono text-[10px] text-slate-400">Alert RAM %</label><input name="mem" type="number" value="85" min="10" max="100" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-1.5 font-mono text-xs text-white"></div>
                <div><label class="mb-1 block font-mono text-[10px] text-slate-400">Alert DISK %</label><input name="disk" type="number" value="90" min="10" max="100" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-1.5 font-mono text-xs text-white"></div>
            </div>

            <div class="flex justify-end gap-2 border-t border-[#162035] pt-4">
                <button type="button" id="gm-cancel" class="rounded-md border border-[#1a2640] px-3.5 py-2 text-xs text-slate-400 hover:text-white">Batal</button>
                <button type="submit" id="gm-submit" class="rounded-md bg-cyan-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-cyan-400">Simpan &amp; Hubungkan</button>
            </div>
        </form>
    </div>`;

    document.body.appendChild(wrap);
    wrap.querySelector('#gm-close').onclick = () => wrap.remove();
    wrap.querySelector('#gm-cancel').onclick = () => wrap.remove();

    const sshBox = wrap.querySelector('#gm-ssh-fields');
    wrap.querySelectorAll('.gm-tab').forEach((btn) => {
        btn.onclick = () => {
            mode = btn.dataset.mode;
            wrap.querySelectorAll('.gm-tab').forEach((b) => {
                b.className = b === btn
                    ? 'gm-tab rounded-md bg-cyan-500/15 py-1.5 text-cyan-300 border border-cyan-500/30 font-semibold'
                    : 'gm-tab rounded-md py-1.5 text-slate-400 hover:text-white border border-transparent';
            });
            sshBox.classList.toggle('hidden', mode !== 'ssh');
        };
    });

    wrap.querySelector('#gm-test-ssh').onclick = async () => {
        const ssh_host = wrap.querySelector('#gm-host').value.trim();
        const ssh_port = Number(wrap.querySelector('#gm-port').value || 22);
        const ssh_user = wrap.querySelector('#gm-user').value.trim();
        const ssh_password = wrap.querySelector('#gm-pass').value;
        const statusEl = wrap.querySelector('#gm-ssh-status');
        if (!ssh_host || !ssh_user) {
            toastError('Host SSH dan Username wajib diisi.');
            return;
        }
        statusEl.textContent = 'Menghubungkan SSH...';
        statusEl.className = 'truncate font-mono text-[11px] text-amber-300';
        try {
            const res = await FleetService.testSsh({ ssh_host, ssh_port, ssh_user, ssh_password });
            if (res.ok) {
                const info = `✓ ${res.hostname} · ${res.cpu_cores} cores · Docker: ${res.docker_running}`;
                statusEl.textContent = info;
                statusEl.className = 'truncate font-mono text-[11px] text-emerald-400';
                toastSuccess(`SSH Terhubung ke ${res.hostname} (${res.os})`, 'Koneksi SSH Sukses');
            } else {
                statusEl.textContent = res.error || 'Koneksi gagal';
                statusEl.className = 'truncate font-mono text-[11px] text-rose-400';
                toastError(res.error || 'Koneksi SSH gagal', 'SSH Gagal');
            }
        } catch (err) {
            statusEl.textContent = err.message;
            statusEl.className = 'truncate font-mono text-[11px] text-rose-400';
        }
    };

    wrap.querySelector('#gm-form').onsubmit = async (e) => {
        e.preventDefault();
        const fd = new FormData(e.target);
        const name = String(fd.get('name') || '').trim();
        const ssh_host = String(fd.get('ssh_host') || '').trim();
        const ssh_user = String(fd.get('ssh_user') || '').trim();
        if (mode === 'ssh' && (!ssh_host || !ssh_user)) {
            toastError('Isi Host IP dan Username SSH terlebih dahulu.');
            return;
        }

        const btn = wrap.querySelector('#gm-submit');
        btn.disabled = true;
        btn.textContent = 'Menyimpan...';
        try {
            const created = await FleetService.createServer({
                name,
                provider: fd.get('provider'),
                connection_mode: mode,
                ssh_host: mode === 'ssh' ? ssh_host : null,
                ssh_port: Number(fd.get('ssh_port') || 22),
                ssh_user: mode === 'ssh' ? ssh_user : null,
                ssh_password: mode === 'ssh' ? String(fd.get('ssh_password') || '') : null,
                cpu_warning_threshold: Number(fd.get('cpu')),
                memory_warning_threshold: Number(fd.get('mem')),
                disk_warning_threshold: Number(fd.get('disk')),
            });
            toastSuccess(
                mode === 'ssh'
                    ? `Server "${name}" (${ssh_host}) tersimpan & mulai polling SSH otomatis.`
                    : `Server node "${name}" berhasil didaftarkan.`,
                'Server Ditambahkan',
            );
            wrap.remove();
            onCreated?.(created);
        } finally {
            btn.disabled = false;
            btn.textContent = 'Simpan & Hubungkan';
        }
    };
}
