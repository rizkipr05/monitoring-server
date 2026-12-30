import { escapeHtml } from './format.js';

const TOAST_CONTAINER_ID = 'pulsenode-toast-stack';

const TYPE_STYLES = {
    success: {
        border: 'border-emerald-500/40 bg-[#081513]/95',
        iconBg: 'bg-emerald-500/15 text-emerald-400 border-emerald-500/35',
        title: 'text-emerald-300',
        bar: 'bg-emerald-400',
        icon: 'M5 13l4 4L19 7',
        defaultTitle: 'Berhasil',
    },
    error: {
        border: 'border-rose-500/40 bg-[#17090f]/95',
        iconBg: 'bg-rose-500/15 text-rose-400 border-rose-500/35',
        title: 'text-rose-300',
        bar: 'bg-rose-400',
        icon: 'M6 18L18 6M6 6l12 12',
        defaultTitle: 'Gagal',
    },
    warning: {
        border: 'border-amber-500/40 bg-[#161209]/95',
        iconBg: 'bg-amber-500/15 text-amber-400 border-amber-500/35',
        title: 'text-amber-300',
        bar: 'bg-amber-400',
        icon: 'M12 9v2m0 4h.01M10.29 3.86L1.82 18a2 2 0 001.71 3h16.94a2 2 0 001.71-3L13.71 3.86a2 2 0 00-3.42 0z',
        defaultTitle: 'Peringatan',
    },
    info: {
        border: 'border-cyan-500/40 bg-[#08121f]/95',
        iconBg: 'bg-cyan-500/15 text-cyan-400 border-cyan-500/35',
        title: 'text-cyan-300',
        bar: 'bg-cyan-400',
        icon: 'M13 16h-1v-4h-1m1-4h.01M12 2a10 10 0 100 20 10 10 0 000-20z',
        defaultTitle: 'Info',
    },
};

function ensureToastStack() {
    let stack = document.getElementById(TOAST_CONTAINER_ID);
    if (!stack) {
        stack = document.createElement('div');
        stack.id = TOAST_CONTAINER_ID;
        stack.className = 'fixed bottom-5 right-5 z-[120] flex w-[calc(100vw-2.5rem)] max-w-sm flex-col gap-2.5 pointer-events-none';
        document.body.appendChild(stack);
    }
    return stack;
}

/**
 * Show a sleek non-blocking popup toast notification in the bottom-right corner.
 */
export function showToast(message, type = 'success', title = '') {
    const stack = ensureToastStack();
    const st = TYPE_STYLES[type] || TYPE_STYLES.info;
    const heading = title || st.defaultTitle;

    const el = document.createElement('div');
    el.className = `pointer-events-auto relative overflow-hidden rounded-xl border ${st.border} p-3.5 shadow-2xl shadow-black/50 backdrop-blur-md transition-all duration-200 translate-y-2 opacity-0`;
    el.innerHTML = `
        <div class="flex items-start gap-3">
            <span class="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border ${st.iconBg}">
                <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2.2">
                    <path stroke-linecap="round" stroke-linejoin="round" d="${st.icon}" />
                </svg>
            </span>
            <div class="min-w-0 flex-1">
                <div class="text-xs font-semibold ${st.title}">${escapeHtml(heading)}</div>
                <div class="mt-0.5 text-xs leading-relaxed text-slate-200">${escapeHtml(String(message || ''))}</div>
            </div>
            <button type="button" class="pn-toast-close shrink-0 rounded p-1 text-slate-500 hover:bg-white/10 hover:text-white" aria-label="Tutup">✕</button>
        </div>
        <div class="mt-2.5 h-0.5 w-full overflow-hidden rounded-full bg-white/5">
            <div class="pn-toast-bar h-full ${st.bar} transition-all duration-[4200ms] ease-linear" style="width:100%"></div>
        </div>
    `;

    stack.appendChild(el);
    requestAnimationFrame(() => {
        el.classList.remove('translate-y-2', 'opacity-0');
        const bar = el.querySelector('.pn-toast-bar');
        if (bar) bar.style.width = '0%';
    });

    const dismiss = () => {
        el.classList.add('translate-y-2', 'opacity-0');
        setTimeout(() => el.remove(), 200);
    };

    const timer = setTimeout(dismiss, 4300);
    el.querySelector('.pn-toast-close')?.addEventListener('click', () => {
        clearTimeout(timer);
        dismiss();
    });
}

export const toastSuccess = (msg, title = 'Berhasil') => showToast(msg, 'success', title);
export const toastError = (msg, title = 'Gagal') => showToast(msg, 'error', title);
export const toastWarning = (msg, title = 'Peringatan') => showToast(msg, 'warning', title);
export const toastInfo = (msg, title = 'Informasi') => showToast(msg, 'info', title);

/**
 * Show a styled dark confirmation modal popup instead of native window.confirm().
 */
export function confirmAction({
    title = 'Konfirmasi Aksi',
    message = 'Apakah Anda yakin ingin melanjutkan?',
    confirmText = 'Ya, Lanjutkan',
    cancelText = 'Batal',
    danger = false,
} = {}) {
    return new Promise((resolve) => {
        const existing = document.getElementById('pulsenode-confirm-modal');
        if (existing) existing.remove();

        const wrap = document.createElement('div');
        wrap.id = 'pulsenode-confirm-modal';
        wrap.className = 'fixed inset-0 z-[130] flex items-center justify-center bg-black/75 p-4 backdrop-blur-xs';
        wrap.innerHTML = `
            <div class="w-full max-w-md rounded-2xl border border-[#1d2b47] bg-[#0a101d] p-5 shadow-2xl">
                <div class="flex items-start gap-3.5">
                    <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border ${danger ? 'border-rose-500/35 bg-rose-500/15 text-rose-400' : 'border-amber-500/35 bg-amber-500/15 text-amber-400'}">
                        <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                            <path stroke-linecap="round" stroke-linejoin="round" d="M12 9v2m0 4h.01M10.29 3.86L1.82 18a2 2 0 001.71 3h16.94a2 2 0 001.71-3L13.71 3.86a2 2 0 00-3.42 0z" />
                        </svg>
                    </span>
                    <div class="min-w-0 flex-1">
                        <h3 class="text-sm font-semibold text-white">${escapeHtml(title)}</h3>
                        <p class="mt-1.5 text-xs leading-relaxed text-slate-300">${escapeHtml(message)}</p>
                    </div>
                </div>
                <div class="mt-5 flex justify-end gap-2 border-t border-[#162035] pt-4">
                    <button type="button" id="pn-cfm-cancel" class="rounded-lg border border-[#1d2b47] bg-[#070b15] px-3.5 py-1.5 text-xs font-medium text-slate-300 hover:text-white">${escapeHtml(cancelText)}</button>
                    <button type="button" id="pn-cfm-ok" class="rounded-lg px-4 py-1.5 text-xs font-semibold transition ${danger ? 'bg-rose-600 text-white hover:bg-rose-500' : 'bg-indigo-600 text-white hover:bg-indigo-500'}">${escapeHtml(confirmText)}</button>
                </div>
            </div>
        `;

        const close = (result) => {
            document.removeEventListener('keydown', onKey);
            wrap.remove();
            resolve(result);
        };
        const onKey = (e) => {
            if (e.key === 'Escape') close(false);
        };

        document.body.appendChild(wrap);
        document.addEventListener('keydown', onKey);
        wrap.addEventListener('click', (e) => {
            if (e.target === wrap) close(false);
        });
        wrap.querySelector('#pn-cfm-cancel').onclick = () => close(false);
        wrap.querySelector('#pn-cfm-ok').onclick = () => close(true);
        wrap.querySelector('#pn-cfm-ok').focus();
    });
}
