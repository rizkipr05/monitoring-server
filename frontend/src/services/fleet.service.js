import { api } from '../core/api.js';

export const FleetService = {
    overview(serverId = null) {
        return api(serverId ? `/api/v1/overview?server_id=${encodeURIComponent(serverId)}` : '/api/v1/overview');
    },
    resources() {
        return api('/api/v1/resources');
    },
    serverDetail(id) {
        return api(`/api/v1/servers/${id}`);
    },
    testSsh(payload) {
        return api('/api/v1/servers/test-ssh', { method: 'POST', body: payload });
    },
    createServer(payload) {
        return api('/api/v1/servers', { method: 'POST', body: payload });
    },
    deleteServer(id) {
        return api(`/api/v1/servers/${id}`, { method: 'DELETE' });
    },
};
