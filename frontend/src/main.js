import './style.css';
import { getToken } from './core/api.js';
import { renderShell } from './core/shell.js';
import { openAddHostModal } from './components/host-modal.js';
import { renderLoginPage } from './pages/auth/login.page.js';
import { renderRegisterPage } from './pages/auth/register.page.js';
import { renderDashboardPage } from './pages/fleet/dashboard.page.js';
import { renderStacksPage } from './pages/fleet/stacks.page.js';
import { renderTemplatesPage } from './pages/fleet/templates.page.js';
import { renderContainersPage } from './pages/fleet/containers.page.js';
import { renderResourcesPage } from './pages/fleet/resources.page.js';
import { renderHostsPage } from './pages/fleet/hosts.page.js';
import { renderHostDetailPage } from './pages/fleet/host-detail.page.js';
import { renderTopologyPage } from './pages/network/topology.page.js';
import { renderProxyPage } from './pages/network/proxy.page.js';
import { renderTerminalPage } from './pages/automation/terminal.page.js';
import { renderDiagnosticsPage } from './pages/automation/diagnostics.page.js';
import { renderEnvironmentPage } from './pages/automation/environment.page.js';
import { renderAlertsPage } from './pages/automation/alerts.page.js';
import { renderBackupsPage } from './pages/automation/backups.page.js';
import { renderUsersPage } from './pages/platform/users.page.js';
import { renderAuthenticationPage } from './pages/platform/authentication.page.js';
import { renderRegistriesPage } from './pages/platform/registries.page.js';
import { renderAuditLogPage } from './pages/platform/audit-log.page.js';
import { renderSettingsPage } from './pages/platform/settings.page.js';

const appEl = document.getElementById('app');
let cleanupFn = null;
let pendingNewHostToken = null;

function navigate(path) {
    if (window.location.pathname + window.location.search !== path) {
        window.history.pushState({}, '', path);
    }
    route();
}

function handleAddHost() {
    openAddHostModal((created) => {
        pendingNewHostToken = created.plain_token;
        navigate(`/hosts/${created.server.id}`);
    });
}

function route() {
    if (cleanupFn) {
        cleanupFn();
        cleanupFn = null;
    }

    // Support legacy hash links smoothly by converting #/x -> /x
    if (window.location.hash && window.location.hash.startsWith('#/')) {
        const clean = window.location.hash.slice(1);
        window.history.replaceState({}, '', clean);
    }

    const segments = window.location.pathname.split('/').filter(Boolean);
    const page = segments[0] || 'dashboard';
    const params = new URLSearchParams(window.location.search);

    if (!getToken() && page !== 'login' && page !== 'register') {
        navigate('/login');
        return;
    }

    if (page === 'login') {
        cleanupFn = renderLoginPage(appEl, { navigate });
        return;
    }
    if (page === 'register') {
        cleanupFn = renderRegisterPage(appEl, { navigate });
        return;
    }

    renderShell(appEl, page, navigate);
    const root = document.getElementById('page-root');

    switch (page) {
        case 'dashboard': cleanupFn = renderDashboardPage(root, { onAddHost: handleAddHost }); break;
        case 'stacks': cleanupFn = renderStacksPage(root); break;
        case 'templates': cleanupFn = renderTemplatesPage(root); break;
        case 'containers': cleanupFn = renderContainersPage(root); break;
        case 'resources': cleanupFn = renderResourcesPage(root); break;
        case 'hosts':
            if (segments[1]) {
                const tok = pendingNewHostToken;
                pendingNewHostToken = null;
                cleanupFn = renderHostDetailPage(root, segments[1], { navigate, newToken: tok });
            } else {
                cleanupFn = renderHostsPage(root, { onAddHost: handleAddHost });
            }
            break;
        case 'topology': cleanupFn = renderTopologyPage(root); break;
        case 'proxy': cleanupFn = renderProxyPage(root); break;
        case 'terminal': cleanupFn = renderTerminalPage(root, params.get('host')); break;
        case 'diagnostics': cleanupFn = renderDiagnosticsPage(root); break;
        case 'environment': cleanupFn = renderEnvironmentPage(root); break;
        case 'alerts': cleanupFn = renderAlertsPage(root); break;
        case 'backups': cleanupFn = renderBackupsPage(root); break;
        case 'users': cleanupFn = renderUsersPage(root); break;
        case 'authentication': cleanupFn = renderAuthenticationPage(root); break;
        case 'registries': cleanupFn = renderRegistriesPage(root); break;
        case 'audit-log': cleanupFn = renderAuditLogPage(root); break;
        case 'settings': cleanupFn = renderSettingsPage(root); break;
        default: cleanupFn = renderDashboardPage(root, { onAddHost: handleAddHost }); break;
    }
}

document.addEventListener('click', (e) => {
    const link = e.target.closest('a[data-link]');
    if (!link) return;
    e.preventDefault();
    navigate(link.getAttribute('href'));
});

window.addEventListener('popstate', route);
window.addEventListener('pulsenode:navigate', (e) => navigate(e.detail));
route();
