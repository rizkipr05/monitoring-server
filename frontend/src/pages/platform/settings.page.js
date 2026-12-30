import { isAdmin } from '../../core/api.js';
import { toastSuccess } from '../../core/notify.js';
import { PlatformService } from '../../services/platform.service.js';

export function renderSettingsPage(root) {
    root.innerHTML = `
    <div class="space-y-5">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight text-white">Settings</h1>
            <p class="mt-1 font-mono text-xs text-slate-400">Global telemetry thresholds &amp; Rust Axum server defaults</p>
        </div>
        <div class="max-w-lg rounded-lg border border-[#172238] bg-[#090f1d] p-5">
            <form id="set-form" class="space-y-4">
                <div><label class="mb-1 block text-xs text-slate-300">Cluster / Workspace Name</label><input name="cluster_name" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-xs text-white"></div>
                <div><label class="mb-1 block text-xs text-slate-300">Stale Heartbeat Threshold (seconds)</label><input name="stale_seconds" type="number" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 font-mono text-xs text-white"></div>
                <div id="set-msg" class="font-mono text-xs text-emerald-400"></div>
                ${isAdmin() ? `<button type="submit" class="rounded-md bg-cyan-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-cyan-400">Save Settings</button>` : ''}
            </form>
        </div>
    </div>`;

    (async () => {
        try {
            const d = await PlatformService.getSettings();
            const f = root.querySelector('#set-form');
            f.cluster_name.value = d.cluster_name || 'pulsenode-fleet';
            f.stale_seconds.value = d.stale_seconds || 30;
        } catch {}
    })();

    root.querySelector('#set-form').addEventListener('submit', async (e) => {
        e.preventDefault();
        const fd = new FormData(e.target);
        await PlatformService.saveSettings({ cluster_name: fd.get('cluster_name'), stale_seconds: Number(fd.get('stale_seconds')) });
        root.querySelector('#set-msg').textContent = 'Pengaturan disimpan ke PostgreSQL.';
        toastSuccess('Pengaturan cluster berhasil disimpan.', 'Settings Disimpan');
    });

    return () => {};
}
