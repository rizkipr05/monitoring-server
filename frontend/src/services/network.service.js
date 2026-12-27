import { api } from '../core/api.js';

export const NetworkService = {
    topology() {
        return api('/api/v1/topology');
    },
    listProxy() {
        return api('/api/v1/proxy');
    },
    createProxy(payload) {
        return api('/api/v1/proxy', { method: 'POST', body: payload });
    },
    deleteProxy(id) {
        return api(`/api/v1/proxy/${id}`, { method: 'DELETE' });
    },
};
