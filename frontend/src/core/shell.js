import { clearAuth, getUser, isAdmin } from './api.js';
import { escapeHtml } from './format.js';

function navGroups() {
    return [
        {
            label: 'OVERVIEW',
            items: [
                { id: 'dashboard', path: '/dashboard', label: 'Dashboard', icon: 'M4 5a1 1 0 011-1h4a1 1 0 011 1v5a1 1 0 01-1 1H5a1 1 0 01-1-1V5zM14 5a1 1 0 011-1h4a1 1 0 011 1v2a1 1 0 01-1 1h-4a1 1 0 01-1-1V5zM4 16a1 1 0 011-1h4a1 1 0 011 1v3a1 1 0 01-1 1H5a1 1 0 01-1-1v-3zM14 12a1 1 0 011-1h4a1 1 0 011 1v7a1 1 0 01-1 1h-4a1 1 0 01-1-1v-7z' },
                { id: 'stacks', path: '/stacks', label: 'Stacks', icon: 'M19 11H5m14 0a2 2 0 012 2v6a2 2 0 01-2 2H5a2 2 0 01-2-2v-6a2 2 0 012-2m14 0V9a2 2 0 00-2-2M5 11V9a2 2 0 012-2m0 0V5a2 2 0 012-2h6a2 2 0 012 2v2M7 7h10' },
                { id: 'templates', path: '/templates', label: 'Templates', icon: 'M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z' },
                { id: 'containers', path: '/containers', label: 'Containers', icon: 'M20 7l-8-4-8 4m16 0l-8 4m8-4v10l-8 4m0-10L4 7m8 4v10M4 7v10l8 4' },
                { id: 'resources', path: '/resources', label: 'Resources', icon: 'M9 19v-6a2 2 0 00-2-2H5a2 2 0 00-2 2v6a2 2 0 002 2h2a2 2 0 002-2zm0 0V9a2 2 0 012-2h2a2 2 0 012 2v10m-6 0a2 2 0 002 2h2a2 2 0 002-2m0 0V5a2 2 0 012-2h2a2 2 0 012 2v14a2 2 0 01-2 2h-2a2 2 0 01-2-2z' },
                { id: 'hosts', path: '/hosts', label: 'Hosts', icon: 'M5 12h14M5 12a2 2 0 01-2-2V6a2 2 0 012-2h14a2 2 0 012 2v4a2 2 0 01-2 2M5 12a2 2 0 00-2 2v4a2 2 0 002 2h14a2 2 0 002-2v-4a2 2 0 00-2-2m-2-4h.01M17 16h.01' },
            ],
        },
        {
            label: 'NETWORK',
            items: [
                { id: 'topology', path: '/topology', label: 'Topology', icon: 'M7 16a4 4 0 01-.88-7.903A5 5 0 1115.9 6L16 6a5 5 0 011 9.9M9 19l3 3m0 0l3-3m-3 3V10' },
                { id: 'proxy', path: '/proxy', label: 'Proxy', icon: 'M8 7h12m0 0l-4-4m4 4l-4 4m0 6H4m0 0l4 4m-4-4l4-4' },
            ],
        },
        {
            label: 'AUTOMATION',
            items: [
                { id: 'terminal', path: '/terminal', label: 'Terminal', icon: 'M8 9l3 3-3 3m5 0h3M5 20h14a2 2 0 002-2V6a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z' },
                { id: 'diagnostics', path: '/diagnostics', label: 'Diagnostics', icon: 'M9 12l2 2 4-4m5.618-4.016A11.955 11.955 0 0112 2.944a11.955 11.955 0 01-8.618 3.04A12.02 12.02 0 003 9c0 5.591 3.824 10.29 9 11.622 5.176-1.332 9-6.03 9-11.622 0-1.042-.133-2.052-.382-3.016z' },
                { id: 'environment', path: '/environment', label: 'Environment', icon: 'M10 20l4-16m4 4l4 4-4 4M6 16l-4-4 4-4' },
                { id: 'alerts', path: '/alerts', label: 'Alerts', icon: 'M15 17h5l-1.405-1.405A2.032 2.032 0 0118 14.158V11a6.002 6.002 0 00-4-5.659V5a2 2 0 10-4 0v.341C7.67 6.165 6 8.388 6 11v3.159c0 .538-.214 1.055-.595 1.436L4 17h5m6 0v1a3 3 0 11-6 0v-1m6 0H9' },
                { id: 'backups', path: '/backups', label: 'Backups', icon: 'M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4' },
            ],
        },
        {
            label: 'PLATFORM',
            items: [
                ...(isAdmin() ? [{ id: 'users', path: '/users', label: 'Users & Roles', icon: 'M12 4.354a4 4 0 110 5.292M15 21H3v-1a6 6 0 0112 0v1zm0 0h6v-1a6 6 0 00-9-5.197M13 7a4 4 0 11-8 0 4 4 0 018 0z' }] : []),
                { id: 'authentication', path: '/authentication', label: 'Authentication', icon: 'M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z' },
                { id: 'registries', path: '/registries', label: 'Registries', icon: 'M15 7a2 2 0 012 2m4 0a6 6 0 01-7.743 5.743L11 17H9v2H7v2H4a1 1 0 01-1-1v-2.586a1 1 0 01.293-.707l5.964-5.964A6 6 0 1121 9z' },
                { id: 'audit-log', path: '/audit-log', label: 'Audit Log', icon: 'M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2m-3 7h3m-3 4h3m-6-4h.01M9 16h.01' },
                { id: 'settings', path: '/settings', label: 'Settings', icon: 'M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z' },
            ],
        },
    ];
}

export function renderShell(appEl, activeRoute, navigate) {
    const user = getUser() || { name: 'Admin', role: 'admin' };
    const initials = user.name.split(/\s+/).filter(Boolean).slice(0, 2).map((s) => s[0].toUpperCase()).join('') || 'A';

    appEl.innerHTML = `
    <div class="flex min-h-screen">
        <div id="sb-backdrop" class="fixed inset-0 z-40 hidden bg-black/75 backdrop-blur-xs lg:hidden"></div>
        <aside id="app-sb" class="fixed inset-y-0 left-0 z-50 flex w-56 -translate-x-full flex-col border-r border-[#151e31] bg-[#080d1a] transition-transform duration-200 lg:translate-x-0">
            <div class="flex h-14 items-center justify-between px-4">
                <a href="/dashboard" data-link class="flex items-center gap-2.5">
                    <span class="flex h-7 w-7 items-center justify-center rounded-md border border-indigo-500/35 bg-indigo-500/15 text-indigo-400">
                        <svg class="h-3.5 w-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2.2"><path stroke-linecap="round" stroke-linejoin="round" d="M3 12h4l3-7 4 14 3-7h4" /></svg>
                    </span>
                    <div class="flex items-baseline gap-1.5">
                        <span class="text-[15px] font-bold tracking-tight text-white">PulseNode</span>
                        <span class="font-mono text-[10px] text-slate-500">v1.0</span>
                    </div>
                </a>
            </div>
            <nav class="flex-1 overflow-y-auto px-2.5 py-2 space-y-5 text-[13px]">
                ${navGroups().map((g) => `
                    <div>
                        <div class="mb-1.5 px-2.5 text-[10px] font-semibold uppercase tracking-widest text-slate-500">${g.label}</div>
                        <div class="space-y-0.5">
                            ${g.items.map((it) => {
                                const active = activeRoute === it.id;
                                return `<a href="${it.path}" data-link class="group flex items-center gap-2.5 rounded-md px-2.5 py-1.5 font-medium transition ${active ? 'bg-indigo-500/15 text-white border border-indigo-500/25' : 'text-slate-400 hover:bg-[#0d1526] hover:text-slate-200 border border-transparent'}">
                                    <svg class="h-4 w-4 shrink-0 ${active ? 'text-indigo-400' : 'text-slate-500 group-hover:text-slate-300'}" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8"><path stroke-linecap="round" stroke-linejoin="round" d="${it.icon}" /></svg>
                                    <span>${it.label}</span>
                                </a>`;
                            }).join('')}
                        </div>
                    </div>
                `).join('')}
            </nav>

            <!-- System Health Card -->
            <div class="px-3 pb-3">
                <div class="rounded-lg border border-dashed border-emerald-500/30 bg-emerald-500/5 p-3">
                    <div class="flex items-center gap-1.5 font-mono text-[10px] font-semibold uppercase tracking-wider text-emerald-400">
                        <span class="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                        <span>System Health</span>
                    </div>
                    <div id="sb-health-val" class="mt-1 font-mono text-lg font-bold text-white tabular-nums">99.97%</div>
                    <div id="sb-health-sub" class="font-mono text-[10px] text-slate-400">Rust Web Service active</div>
                </div>
            </div>

            <div class="border-t border-[#151e31] p-3">
                <div class="flex items-center justify-between gap-2 px-1.5 py-1">
                    <div class="flex min-w-0 items-center gap-2.5">
                        <span class="flex h-7 w-7 shrink-0 items-center justify-center rounded-md bg-indigo-600 font-mono text-[11px] font-semibold text-white">${escapeHtml(initials)}</span>
                        <div class="min-w-0">
                            <div class="truncate text-xs font-medium text-slate-200">${escapeHtml(user.name)}</div>
                            <div class="font-mono text-[10px] text-slate-500">${escapeHtml(user.role)}</div>
                        </div>
                    </div>
                    <button type="button" id="logout-btn" title="Sign out" class="rounded p-1 text-slate-500 hover:bg-[#11192d] hover:text-slate-200">
                        <svg class="h-3.5 w-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8"><path stroke-linecap="round" stroke-linejoin="round" d="M17 16l4-4m0 0l-4-4m4 4H7m6 4v1a3 3 0 01-3 3H6a3 3 0 01-3-3V7a3 3 0 013-3h4a3 3 0 013 3v1" /></svg>
                    </button>
                </div>
            </div>
        </aside>

        <div class="flex min-h-screen flex-1 flex-col lg:pl-56">
            <header class="sticky top-0 z-30 flex h-13 items-center justify-between border-b border-[#151e31] bg-[#060a14]/90 px-4 backdrop-blur-md sm:px-6 lg:px-8">
                <div class="flex items-center gap-3">
                    <button type="button" id="sb-open" class="rounded-md border border-[#1a253c] bg-[#0b1120] p-1.5 text-slate-400 lg:hidden">☰</button>
                    <div class="flex items-center gap-2 font-mono text-xs text-slate-500">
                        <span class="hidden sm:inline">fleet</span>
                        <span class="hidden sm:inline text-slate-700">/</span>
                        <span class="font-medium text-slate-200">${escapeHtml(activeRoute)}</span>
                    </div>
                </div>
                <div class="flex items-center gap-2.5">
                    <div class="relative hidden md:block">
                        <svg class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-500" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" /></svg>
                        <input id="global-quick-search" type="text" placeholder="Search services..." class="w-48 rounded-md border border-[#182238] bg-[#0a101d] py-1 pl-8 pr-3 font-mono text-[11px] text-slate-300 placeholder-slate-500 focus:border-indigo-500/50 focus:outline-none">
                    </div>
                    <a href="/terminal" data-link class="inline-flex items-center gap-1.5 rounded-md border border-[#182238] bg-[#0a101d] px-2.5 py-1 font-mono text-[11px] text-cyan-300 hover:border-cyan-500/40">&gt;_ Terminal</a>
                    <a href="/alerts" data-link class="relative flex h-7 w-7 items-center justify-center rounded-md border border-[#182238] bg-[#0a101d] text-slate-400 hover:text-white" title="Alerts">
                        <svg class="h-3.5 w-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8"><path stroke-linecap="round" stroke-linejoin="round" d="M15 17h5l-1.405-1.405A2.032 2.032 0 0118 14.158V11a6.002 6.002 0 00-4-5.659V5a2 2 0 10-4 0v.341C7.67 6.165 6 8.388 6 11v3.159c0 .538-.214 1.055-.595 1.436L4 17h5m6 0v1a3 3 0 11-6 0v-1m6 0H9" /></svg>
                    </a>
                </div>
            </header>
            <main id="page-root" class="mx-auto w-full max-w-[1380px] flex-1 px-4 py-6 sm:px-6 lg:px-8"></main>
        </div>
    </div>`;

    document.getElementById('logout-btn').onclick = () => {
        clearAuth();
        navigate('/login');
    };
    const qInput = document.getElementById('global-quick-search');
    qInput?.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && qInput.value.trim()) {
            navigate('/containers');
        }
    });
    const sb = document.getElementById('app-sb');
    const bd = document.getElementById('sb-backdrop');
    document.getElementById('sb-open').onclick = () => { sb.classList.remove('-translate-x-full'); bd.classList.remove('hidden'); };
    bd.onclick = () => { sb.classList.add('-translate-x-full'); bd.classList.add('hidden'); };
}
