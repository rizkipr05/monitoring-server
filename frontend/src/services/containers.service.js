import { api } from '../core/api.js';

export const ContainersService = {
    listAll() {
        return api('/api/v1/containers');
    },
    listByServer(serverId) {
        return api(`/api/v1/servers/${serverId}/containers`);
    },
    action(serverId, containerId, action, runtime) {
        return api(
            `/api/v1/servers/${serverId}/containers/${containerId}/${action}?runtime=${encodeURIComponent(runtime)}`,
            { method: 'POST' },
        );
    },
    setRole(containerName, role) {
        return api('/api/v1/containers/role', {
            method: 'PATCH',
            body: { container_name: containerName, role },
        });
    },
    stacks() {
        return api('/api/v1/stacks');
    },
    templates() {
        return api('/api/v1/templates');
    },
    deployTemplate(templateId) {
        return api('/api/v1/templates/deploy', {
            method: 'POST',
            body: { template_id: templateId },
        });
    },
};
