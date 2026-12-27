import { api } from '../core/api.js';

export const FleetService = {
    overview() {
        return api('/api/v1/overview');
    },
    resources() {
        return api('/api/v1/resources');
    },
    serverDetail(id) {
        return api(`/api/v1/servers/${id}`);
    },
    createServer(payload) {
        return api('/api/v1/servers', { method: 'POST', body: payload });
    },
    deleteServer(id) {
        return api(`/api/v1/servers/${id}`, { method: 'DELETE' });
    },
};
