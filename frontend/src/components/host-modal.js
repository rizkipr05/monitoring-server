import { FleetService } from '../services/fleet.service.js';

export function openAddHostModal(onCreated) {
    const existing = document.getElementById('global-host-modal');
    if (existing) existing.remove();

    const wrap = document.createElement('div');
    wrap.id = 'global-host-modal';
    wrap.className = 'fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4 backdrop-blur-xs';
    wrap.innerHTML = `
    <div class="w-full max-w-md rounded-lg border border-[#1c2944] bg-[#0a101d] p-6 shadow-2xl">
        <div class="mb-4 flex items-center justify-between">
            <div>
                <h3 class="text-base font-semibold text-white">Register Server Node</h3>
                <p class="mt-0.5 font-mono text-[11px] text-slate-500">Issue ms_... agent token via Rust API</p>
            </div>
            <button type="button" id="gm-close" class="text-slate-400 hover:text-white">&times;</button>
        </div>
        <form id="gm-form" class="space-y-4">
            <div>
                <label class="mb-1 block text-xs text-slate-300">Node Name</label>
                <input name="name" required placeholder="prod-api-01" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-sm text-white focus:border-cyan-500/60 focus:outline-none">
            </div>
            <div class="grid grid-cols-3 gap-3">
                <div><label class="mb-1 block font-mono text-[10px] text-slate-400">CPU %</label><input name="cpu" type="number" value="80" min="10" max="100" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 font-mono text-xs text-white"></div>
                <div><label class="mb-1 block font-mono text-[10px] text-slate-400">RAM %</label><input name="mem" type="number" value="85" min="10" max="100" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 font-mono text-xs text-white"></div>
                <div><label class="mb-1 block font-mono text-[10px] text-slate-400">DISK %</label><input name="disk" type="number" value="90" min="10" max="100" class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 font-mono text-xs text-white"></div>
            </div>
            <div class="flex justify-end gap-2 border-t border-[#162035] pt-4">
                <button type="button" id="gm-cancel" class="rounded-md border border-[#1a2640] px-3.5 py-2 text-xs text-slate-400">Cancel</button>
                <button type="submit" class="rounded-md bg-cyan-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-cyan-400">Create Node</button>
            </div>
        </form>
    </div>`;

    document.body.appendChild(wrap);
    wrap.querySelector('#gm-close').onclick = () => wrap.remove();
    wrap.querySelector('#gm-cancel').onclick = () => wrap.remove();
    wrap.querySelector('#gm-form').onsubmit = async (e) => {
        e.preventDefault();
        const fd = new FormData(e.target);
        const created = await FleetService.createServer({
            name: fd.get('name'),
            cpu_warning_threshold: Number(fd.get('cpu')),
            memory_warning_threshold: Number(fd.get('mem')),
            disk_warning_threshold: Number(fd.get('disk')),
        });
        wrap.remove();
        onCreated?.(created);
    };
}
