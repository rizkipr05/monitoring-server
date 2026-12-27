import { getToken, wsBaseUrl } from '../core/api.js';

export const WsService = {
    connectTelemetry(onMessage) {
        const ws = new WebSocket(`${wsBaseUrl()}/ws/telemetry?token=${encodeURIComponent(getToken())}`);
        ws.onmessage = (evt) => onMessage?.(evt);
        return ws;
    },

    connectTerminal(serverId, { onOpen, onData, onClose, onError }) {
        const ws = new WebSocket(`${wsBaseUrl()}/ws/terminal/${serverId}?token=${encodeURIComponent(getToken())}`);
        ws.onopen = () => onOpen?.();
        ws.onmessage = (evt) => onData?.(evt.data);
        ws.onclose = () => onClose?.();
        ws.onerror = () => onError?.();
        return ws;
    },

    connectContainerLogs(serverId, containerId, runtime, query, { onLines, onError }) {
        const url = `${wsBaseUrl()}/ws/containers/${serverId}/${encodeURIComponent(containerId)}/logs?token=${encodeURIComponent(getToken())}&runtime=${encodeURIComponent(runtime)}&q=${encodeURIComponent(query || '')}`;
        const ws = new WebSocket(url);
        ws.onmessage = (evt) => {
            try {
                const payload = JSON.parse(evt.data);
                onLines?.(payload.lines || []);
            } catch {}
        };
        ws.onerror = () => onError?.();
        return ws;
    },
};
