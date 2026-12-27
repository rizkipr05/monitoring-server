import { escapeHtml } from '../core/format.js';
import { WsService } from '../services/ws.service.js';

export function createLogsModal(root) {
    let logsWs = null;
    let current = null;

    const modalEl = document.createElement('div');
    modalEl.id = 'c-logs-modal';
    modalEl.className = 'fixed inset-0 z-50 hidden items-center justify-center bg-black/80 p-4 backdrop-blur-xs';
    modalEl.innerHTML = `
    <div class="w-full max-w-4xl rounded-lg border border-[#1d2b46] bg-[#090f1d] shadow-2xl">
        <div class="flex items-center justify-between border-b border-[#162035] px-4 py-3">
            <div class="flex items-center gap-2 font-mono text-xs">
                <span class="h-2 w-2 rounded-full bg-emerald-400"></span>
                <span class="font-semibold text-white">Container Logs</span>
                <span id="c-modal-target" class="text-cyan-400"></span>
            </div>
            <div class="flex items-center gap-2">
                <input id="c-modal-log-q" type="text" placeholder="filter lines..."
                    class="rounded border border-[#18233a] bg-[#060a14] px-2.5 py-1 font-mono text-[11px] text-slate-200 placeholder-slate-600 focus:border-cyan-500/50 focus:outline-none">
                <button type="button" id="c-close-logs" class="rounded p-1 text-slate-400 hover:bg-[#11192d] hover:text-white">&times;</button>
            </div>
        </div>
        <pre id="c-modal-logs-out" class="h-96 overflow-y-auto bg-[#060a14] p-4 font-mono text-xs leading-relaxed text-slate-300">Connecting to Rust log stream...</pre>
    </div>`;

    root.appendChild(modalEl);

    function stream() {
        if (!current) return;
        const q = modalEl.querySelector('#c-modal-log-q').value.trim();
        const outEl = modalEl.querySelector('#c-modal-logs-out');
        if (logsWs) logsWs.close();
        logsWs = WsService.connectContainerLogs(current.sid, current.cid, current.rt, q, {
            onLines: (lines) => {
                outEl.textContent = lines.join('\n') || '(no matching log lines)';
                outEl.scrollTop = outEl.scrollHeight;
            },
            onError: () => {
                outEl.textContent = 'Unable to connect to Rust WebSocket container logs.';
            },
        });
    }

    function close() {
        modalEl.classList.add('hidden');
        modalEl.classList.remove('flex');
        if (logsWs) {
            logsWs.close();
            logsWs = null;
        }
    }

    modalEl.querySelector('#c-close-logs').addEventListener('click', close);
    modalEl.querySelector('#c-modal-log-q').addEventListener('input', stream);

    return {
        open(sid, rt, cid, name) {
            current = { sid, rt, cid, name };
            modalEl.classList.remove('hidden');
            modalEl.classList.add('flex');
            modalEl.querySelector('#c-modal-target').textContent = `${escapeHtml(name)} (${escapeHtml(rt)}:${escapeHtml(cid)})`;
            stream();
        },
        destroy: close,
    };
}
