import { toastError } from './notify.js';

const TOKEN_KEY = 'pulsenode_jwt';
const USER_KEY = 'pulsenode_user';

export function getToken() {
    return localStorage.getItem(TOKEN_KEY) || '';
}

export function getUser() {
    try {
        return JSON.parse(localStorage.getItem(USER_KEY) || 'null');
    } catch {
        return null;
    }
}

export function setAuth(token, user) {
    localStorage.setItem(TOKEN_KEY, token);
    localStorage.setItem(USER_KEY, JSON.stringify(user));
}

export function clearAuth() {
    localStorage.removeItem(TOKEN_KEY);
    localStorage.removeItem(USER_KEY);
}

export function isOperatorOrAbove() {
    const u = getUser();
    return Boolean(u && (u.role === 'admin' || u.role === 'operator'));
}

export function isAdmin() {
    const u = getUser();
    return Boolean(u && u.role === 'admin');
}

export function wsBaseUrl() {
    const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    return `${proto}//${window.location.host}`;
}

export async function api(path, options = {}) {
    const token = getToken();
    const headers = {
        Accept: 'application/json',
        ...(options.body ? { 'Content-Type': 'application/json' } : {}),
        ...(token ? { Authorization: `Bearer ${token}` } : {}),
        ...(options.headers || {}),
    };

    const res = await fetch(path, {
        ...options,
        headers,
        body: options.body && typeof options.body !== 'string'
            ? JSON.stringify(options.body)
            : options.body,
    });

    if (res.status === 401 && !path.startsWith('/api/v1/auth/')) {
        clearAuth();
        window.dispatchEvent(new CustomEvent('pulsenode:navigate', { detail: '/login' }));
        throw new Error('Unauthorized');
    }

    const text = await res.text();
    let data = {};
    try {
        data = text ? JSON.parse(text) : {};
    } catch {
        data = { message: text };
    }

    if (!res.ok) {
        const errMsg = data.error || data.message || `HTTP ${res.status}`;
        const method = String(options.method || 'GET').toUpperCase();
        if (method !== 'GET' && !options.silentError) {
            toastError(errMsg);
        }
        throw new Error(errMsg);
    }
    return data;
}
