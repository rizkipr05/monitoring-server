import { escapeHtml } from './format.js';

export const SERVICE_ROLES = {
    frontend: {
        key: 'frontend',
        label: 'Frontend',
        short: 'WEB',
        desc: 'Web App / UI',
        pill: 'border-cyan-500/35 bg-cyan-500/12 text-cyan-300',
        laneBorder: 'border-cyan-500/25',
        laneHeader: 'bg-cyan-500/8 text-cyan-300 border-cyan-500/20',
        dot: 'bg-cyan-400',
        line: '#22d3ee',
        icon: 'M21 12a9 9 0 01-9 9m9-9a9 9 0 00-9-9m9 9H3m9 9a9 9 0 01-9-9m9 9c1.657 0 3-4.03 3-9s-1.343-9-3-9m0 18c-1.657 0-3-4.03-3-9s1.343-9 3-9m-9 9a9 9 0 019-9',
    },
    backend: {
        key: 'backend',
        label: 'Backend',
        short: 'API',
        desc: 'API / Service',
        pill: 'border-indigo-500/35 bg-indigo-500/12 text-indigo-300',
        laneBorder: 'border-indigo-500/25',
        laneHeader: 'bg-indigo-500/8 text-indigo-300 border-indigo-500/20',
        dot: 'bg-indigo-400',
        line: '#818cf8',
        icon: 'M5 12h14M5 12a2 2 0 01-2-2V6a2 2 0 012-2h14a2 2 0 012 2v4a2 2 0 01-2 2M5 12a2 2 0 00-2 2v4a2 2 0 002 2h14a2 2 0 002-2v-4a2 2 0 00-2-2',
    },
    database: {
        key: 'database',
        label: 'Database',
        short: 'DB',
        desc: 'SQL / Cache Store',
        pill: 'border-amber-500/35 bg-amber-500/12 text-amber-300',
        laneBorder: 'border-amber-500/25',
        laneHeader: 'bg-amber-500/8 text-amber-300 border-amber-500/20',
        dot: 'bg-amber-400',
        line: '#fbbf24',
        icon: 'M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4m0 5c0 2.21-3.582 4-8 4s-8-1.79-8-4',
    },
    worker: {
        key: 'worker',
        label: 'Worker',
        short: 'WRK',
        desc: 'Queue / Job Runner',
        pill: 'border-emerald-500/35 bg-emerald-500/12 text-emerald-300',
        laneBorder: 'border-emerald-500/25',
        laneHeader: 'bg-emerald-500/8 text-emerald-300 border-emerald-500/20',
        dot: 'bg-emerald-400',
        line: '#34d399',
        icon: 'M13 10V3L4 14h7v7l9-11h-7z',
    },
};

export const ROLE_ORDER = ['frontend', 'backend', 'database', 'worker'];

export function getRoleMeta(role) {
    return SERVICE_ROLES[role] || SERVICE_ROLES.backend;
}

export function roleBadgeHtml(role) {
    const m = getRoleMeta(role);
    return `<span class="inline-flex items-center gap-1 rounded border px-1.5 py-0.5 font-mono text-[10px] font-semibold uppercase tracking-wide ${m.pill}">
        <span class="h-1.5 w-1.5 rounded-full ${m.dot}"></span>
        ${escapeHtml(m.label)}
    </span>`;
}

export function extractHostPortUrl(ports, role) {
    if (role === 'database' || !Array.isArray(ports) || !ports.length) return null;
    for (const raw of ports) {
        const s = String(raw);
        const m = s.match(/(?:[\d.]+|\[::\]):(\d+)->(\d+)\/tcp/);
        if (m && m[1]) {
            const port = m[1];
            if (port === '5432' || port === '5433' || port === '3306' || port === '6379') continue;
            const proto = m[2] === '443' ? 'https' : 'http';
            const host = window.location.hostname || '127.0.0.1';
            return { port, url: `${proto}://${host}:${port}` };
        }
    }
    return null;
}

export function extractExposedPortLinks(ports, role) {
    if (!Array.isArray(ports) || !ports.length) return [];
    const host = window.location.hostname || '127.0.0.1';
    const seen = new Set();
    const out = [];
    for (const raw of ports) {
        const s = String(raw);
        const m = s.match(/(?:[\d.]+|\[::\]):(\d+)->(\d+)\/(tcp|udp)/);
        if (m && m[1] && m[2]) {
            const label = `${m[1]}:${m[2]}`;
            if (seen.has(label)) continue;
            seen.add(label);
            const isWeb = role !== 'database' && !['5432', '5433', '3306', '6379', '27017'].includes(m[1]);
            const proto = m[2] === '443' ? 'https' : 'http';
            out.push({
                label,
                hostPort: m[1],
                clickable: isWeb,
                url: isWeb ? `${proto}://${host}:${m[1]}` : null,
            });
            if (out.length >= 2) break;
        }
    }
    return out;
}

export function formatCleanPorts(ports) {
    if (!ports || !ports.length) return [];
    const seen = new Set();
    const out = [];
    for (const p of ports) {
        const clean = String(p).replace('0.0.0.0:', '').replace('[::]:', '').replace(':::', '').replace('->', ':');
        if (!clean || seen.has(clean)) continue;
        seen.add(clean);
        out.push({ label: clean, mapped: clean.includes(':') });
        if (out.length >= 3) break;
    }
    return out;
}
