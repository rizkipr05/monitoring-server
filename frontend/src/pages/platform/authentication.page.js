import { getUser } from '../../core/api.js';
import { escapeHtml } from '../../core/format.js';

export function renderAuthenticationPage(root) {
    const u = getUser();
    root.innerHTML = `
    <div class="space-y-5">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight text-white">Authentication</h1>
            <p class="mt-1 font-mono text-xs text-slate-400">HMAC-SHA256 session tokens &amp; bcrypt password verification in Rust</p>
        </div>
        <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] p-5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Token Signing</div>
                <div class="mt-2 font-mono text-lg font-semibold text-cyan-400">HMAC-SHA256</div>
                <p class="mt-1 font-mono text-[11px] text-slate-500">Stateless bearer tokens verified across HTTP &amp; WebSockets.</p>
            </div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] p-5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Password Hashing</div>
                <div class="mt-2 font-mono text-lg font-semibold text-emerald-400">bcrypt</div>
                <p class="mt-1 font-mono text-[11px] text-slate-500">Native Rust verification compatible with $2y$/$2b$ hashes.</p>
            </div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] p-5">
                <div class="text-[10px] font-semibold uppercase tracking-widest text-slate-500">Current Session</div>
                <div class="mt-2 font-mono text-lg font-semibold text-white">${escapeHtml(u?.email || '-')}</div>
                <p class="mt-1 font-mono text-[11px] text-slate-500">Role: ${escapeHtml(u?.role || '-')}</p>
            </div>
        </div>
    </div>`;
    return () => {};
}
