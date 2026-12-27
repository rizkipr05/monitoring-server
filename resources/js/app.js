import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';

window.PulseTerminal = {
    mount(containerEl, wsUrl) {
        if (!containerEl) return null;

        const term = new Terminal({
            cursorBlink: true,
            fontSize: 13,
            fontFamily: 'ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace',
            theme: {
                background: '#020617',
                foreground: '#e2e8f0',
                cursor: '#34d399',
            },
        });

        const fitAddon = new FitAddon();
        term.loadAddon(fitAddon);
        term.open(containerEl);
        fitAddon.fit();

        const ws = new WebSocket(wsUrl);
        ws.onopen = () => {
            fitAddon.fit();
        };
        ws.onmessage = (event) => {
            term.write(event.data);
        };
        ws.onclose = () => {
            term.writeln('\r\n\x1b[33m[WebSocket terminal disconnected]\x1b[0m');
        };
        ws.onerror = () => {
            term.writeln('\r\n\x1b[31m[Unable to connect to Axum WebSocket terminal]\x1b[0m');
        };

        term.onData((data) => {
            if (ws.readyState === WebSocket.OPEN) {
                ws.send(data);
            }
        });

        window.addEventListener('resize', () => fitAddon.fit());
        return { term, ws, fitAddon };
    },
};
