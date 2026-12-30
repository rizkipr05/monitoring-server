import { api } from '../core/api.js';

export const PlatformService = {
    listUsers() {
        return api('/api/v1/users');
    },
    createUser(payload) {
        return api('/api/v1/users', { method: 'POST', body: payload });
    },
    updateUser(id, payload) {
        return api(`/api/v1/users/${id}`, { method: 'PATCH', body: payload });
    },
    deleteUser(id) {
        return api(`/api/v1/users/${id}`, { method: 'DELETE' });
    },
    auditLogs() {
        return api('/api/v1/audit-logs');
    },
    getSettings() {
        return api('/api/v1/settings');
    },
    saveSettings(payload) {
        return api('/api/v1/settings', { method: 'POST', body: payload });
    },
};
