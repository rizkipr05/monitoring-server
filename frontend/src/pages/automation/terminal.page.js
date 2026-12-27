import { isOperatorOrAbove } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';
import { FleetService } from '../../services/fleet.service.js';
import { WsService } from '../../services/ws.service.js';
import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';

export function renderTerminalPage(root, initialHostId) {
    let ws = null;
    let term = null;
    let fitAddon = null;

    const presets = [
        { label: 'uptime', cmd: 'uptime\n' },
        { label: 'df -h', cmd: 'df -h\n' },
        { label: 'free -m', cmd: 'free -m\n' },
        { label: 'top cpu', cmd: 'ps aux --sort=-%cpu | head -n 12\n' },
        { label: 'docker ps', cmd: 'docker ps -a\n' },
        { label: 'ports (ss)', cmd: 'ss -tulpn | head -n 20\n' },
        { label: 'clear', cmd: 'clear\n' },
    ];

    root.innerHTML = `
    <div class="space-y-4">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight text-white">Terminal</h1>
                <p class="mt-1 font-mono text-xs text-slate-400">Interactive troubleshooting shell over Rust Axum WebSocket RPC</p>
            </div>
            <div class="flex flex-wrap items-center gap-2">
                <select id="t-host-select" class="rounded-md border border-[#18233a] bg-[#0a101d] px-3 py-1.5 font-mono text-xs text-slate-200 focus:border-cyan-500/50 focus:outline-none">
                    <option value="">Loading hosts...</option>
                </select>
                <button type="button" id="t-connect-btn" class="rounded-md border border-cyan-500/30 bg-cyan-500/15 px-3 py-1.5 font-mono text-xs font-medium text-cyan-300 hover:bg-cyan-500/25">Connect</button>
                <span id="t-status-pill" class="inline-flex items-center gap-1.5 rounded-full border border-[#1a253c] bg-[#0a101d] px-2.5 py-1 font-mono text-[11px] text-slate-400">
                    <span class="h-1.5 w-1.5 rounded-full bg-slate-500"></span><span>disconnected</span>
                </span>
            </div>
        </div>

        ${!isOperatorOrAbove() ? `
            <div class="rounded-lg border border-amber-500/30 bg-amber-500/10 p-4 font-mono text-xs text-amber-300">
                Operator or Admin role is required to attach to interactive host terminals.
            </div>
        ` : `
            <div class="flex flex-wrap items-center gap-2 rounded-lg border border-[#172238] bg-[#0a101d] px-3.5 py-2.5">
                <span class="font-mono text-[10px] font-semibold uppercase tracking-widest text-slate-500">Quick Troubleshoot:</span>
                ${presets.map((p) => `<button type="button" data-cmd="${escapeHtml(p.cmd)}" class="t-preset rounded border border-[#1a2640] bg-[#060a14] px-2.5 py-1 font-mono text-[11px] text-slate-300 transition hover:border-cyan-500/40 hover:text-cyan-300">${escapeHtml(p.label)}</button>`).join('')}
            </div>

            <div class="overflow-hidden rounded-lg border border-[#172238] bg-[#020617] shadow-2xl">
                <div class="flex items-center justify-between border-b border-[#162035] bg-[#0b1222] px-4 py-2 font-mono text-[11px] text-slate-400">
                    <div class="flex items-center gap-2">
                        <span class="h-2 w-2 rounded-full bg-rose-500/70"></span>
                        <span class="h-2 w-2 rounded-full bg-amber-500/70"></span>
                        <span class="h-2 w-2 rounded-full bg-emerald-500/70"></span>
                        <span id="t-title" class="ml-2 text-slate-300">rust-axum://ws/terminal</span>
                    </div>
                    <span class="text-slate-500">xterm.js · PTY/RPC</span>
                </div>
                <div id="t-xterm" class="h-[480px] w-full p-2"></div>
            </div>
        `}
    </div>`;

    if (!isOperatorOrAbove()) return () => {};

    function setStatus(ok, text) {
        const pill = root.querySelector('#t-status-pill');
        if (!pill) return;
        pill.innerHTML = `<span class="h-1.5 w-1.5 rounded-full ${ok ? 'bg-emerald-400 animate-pulse' : 'bg-slate-500'}"></span><span>${escapeHtml(text)}</span>`;
        pill.className = ok
            ? 'inline-flex items-center gap-1.5 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-1 font-mono text-[11px] text-emerald-400'
            : 'inline-flex items-center gap-1.5 rounded-full border border-[#1a253c] bg-[#0a101d] px-2.5 py-1 font-mono text-[11px] text-slate-400';
    }

    function connect(hostId) {
        if (!hostId) return;
        if (ws) ws.close();
        const container = root.querySelector('#t-xterm');
        container.innerHTML = '';

        term = new Terminal({ cursorBlink: true, fontSize: 13, fontFamily: 'JetBrains Mono, ui-monospace, monospace', theme: { background: '#020617', foreground: '#e2e8f0', cursor: '#22d3ee' } });
        fitAddon = new FitAddon();
        term.loadAddon(fitAddon);
        term.open(container);
        fitAddon.fit();

        root.querySelector('#t-title').textContent = `rust-axum://ws/terminal/${hostId}`;
        setStatus(false, 'connecting...');

        ws = WsService.connectTerminal(hostId, {
            onOpen: () => { fitAddon.fit(); setStatus(true, 'connected'); term.focus(); },
            onData: (data) => term.write(data),
            onClose: () => { setStatus(false, 'disconnected'); term.writeln('\r\n\x1b[33m[WebSocket terminal disconnected]\x1b[0m'); },
            onError: () => { setStatus(false, 'error'); term.writeln('\r\n\x1b[31m[Unable to connect to Rust WebSocket terminal]\x1b[0m'); },
        });
        term.onData((data) => { if (ws && ws.readyState === WebSocket.OPEN) ws.send(data); });
    }

    const onResize = () => fitAddon && fitAddon.fit();
    window.addEventListener('resize', onResize);

    root.querySelectorAll('.t-preset').forEach((btn) => {
        btn.addEventListener('click', () => {
            if (ws && ws.readyState === WebSocket.OPEN) { ws.send(btn.dataset.cmd); term?.focus(); }
        });
    });

    root.querySelector('#t-connect-btn').addEventListener('click', () => connect(root.querySelector('#t-host-select').value));
    root.querySelector('#t-host-select').addEventListener('change', (e) => connect(e.target.value));

    (async () => {
        try {
            const ov = await FleetService.overview();
            const sel = root.querySelector('#t-host-select');
            const servers = ov.servers || [];
            if (!servers.length) { sel.innerHTML = '<option value="">No hosts registered</option>'; return; }
            sel.innerHTML = servers.map((s) => `<option value="${s.id}">${escapeHtml(s.name)} (${escapeHtml(s.status)})</option>`).join('');
            const target = initialHostId && servers.some((s) => String(s.id) === String(initialHostId)) ? initialHostId : servers[0].id;
            sel.value = target;
            connect(target);
        } catch {}
    })();

    return () => {
        window.removeEventListener('resize', onResize);
        if (ws) ws.close();
    };
}
