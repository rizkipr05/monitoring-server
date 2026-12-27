import { AuthService } from '../../services/auth.service.js';

export function renderRegisterPage(root, { navigate }) {
    root.innerHTML = `
    <div class="flex min-h-screen items-center justify-center px-4 py-12 bg-[radial-gradient(ellipse_at_top,rgba(34,211,238,0.08),transparent_55%)]">
        <div class="w-full max-w-sm">
            <div class="mb-7 flex items-center gap-3">
                <span class="flex h-9 w-9 items-center justify-center rounded-lg border border-cyan-500/30 bg-cyan-500/10 text-cyan-400">
                    <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2.2"><path stroke-linecap="round" stroke-linejoin="round" d="M3 12h4l3-7 4 14 3-7h4" /></svg>
                </span>
                <div>
                    <h1 class="text-base font-bold tracking-tight text-white">pulse<span class="text-cyan-400">node</span></h1>
                    <p class="font-mono text-[11px] text-slate-500">create operator account</p>
                </div>
            </div>
            <div class="rounded-lg border border-[#172238] bg-[#0a101d] p-6 shadow-2xl">
                <form id="auth-form" class="space-y-4">
                    <div><label class="mb-1.5 block text-xs text-slate-300">Name</label><input name="name" required class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-sm text-white"></div>
                    <div><label class="mb-1.5 block text-xs text-slate-300">Email</label><input name="email" type="email" required class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-sm text-white"></div>
                    <div><label class="mb-1.5 block text-xs text-slate-300">Password</label><input name="password" type="password" required class="w-full rounded-md border border-[#1a2640] bg-[#060a14] px-3 py-2 text-sm text-white"></div>
                    <div id="auth-err" class="hidden font-mono text-xs text-rose-400"></div>
                    <button type="submit" class="w-full rounded-md bg-cyan-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-cyan-400">Create Account</button>
                </form>
            </div>
            <div class="mt-4 text-center font-mono text-[11px] text-slate-500">
                already registered? <a href="/login" data-link class="text-cyan-400 hover:underline">sign in</a>
            </div>
        </div>
    </div>`;

    root.querySelector('#auth-form').addEventListener('submit', async (e) => {
        e.preventDefault();
        const errEl = root.querySelector('#auth-err');
        errEl.classList.add('hidden');
        const fd = new FormData(e.target);
        try {
            await AuthService.register(fd.get('name'), fd.get('email'), fd.get('password'));
            navigate('/dashboard');
        } catch (err) {
            errEl.textContent = err.message;
            errEl.classList.remove('hidden');
        }
    });

    return () => {};
}
