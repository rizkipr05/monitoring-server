import { api } from '../core/api.js';

export const AutomationService = {
    diagnostics() {
        return api('/api/v1/diagnostics');
    },
    runDiagnostics(serverId) {
        return api(`/api/v1/servers/${serverId}/troubleshoot`, { method: 'POST' });
    },
    environment() {
        return api('/api/v1/environment');
    },
    alerts() {
        return api('/api/v1/alerts');
    },
    resolveAlert(id) {
        return api(`/api/v1/alerts/${id}/resolve`, { method: 'POST' });
    },
    clearResolvedAlerts() {
        return api('/api/v1/alerts/resolved', { method: 'DELETE' });
    },
    createWebhook(payload) {
        return api('/api/v1/notifications', { method: 'POST', body: payload });
    },
    toggleWebhook(id) {
        return api(`/api/v1/notifications/${id}/toggle`, { method: 'POST' });
    },
    testWebhook(id) {
        return api(`/api/v1/notifications/${id}/test`, { method: 'POST' });
    },
    deleteWebhook(id) {
        return api(`/api/v1/notifications/${id}`, { method: 'DELETE' });
    },
    listBackups() {
        return api('/api/v1/backups');
    },
    listDbContainers() {
        return api('/api/v1/backups/containers');
    },
    inspectDbSchema(serverId, containerName) {
        return api(`/api/v1/backups/containers/${serverId}/${encodeURIComponent(containerName)}/schema`);
    },
    createBackup(payload = null) {
        return api('/api/v1/backups', { method: 'POST', body: payload || {} });
    },
    viewBackup(name) {
        return api(`/api/v1/backups/${encodeURIComponent(name)}/view`);
    },
    deleteBackup(name) {
        return api(`/api/v1/backups/${encodeURIComponent(name)}`, { method: 'DELETE' });
    },
};
