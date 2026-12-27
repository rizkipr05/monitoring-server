<!DOCTYPE html>
<html lang="en" class="dark">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <meta name="csrf-token" content="{{ csrf_token() }}">
    <title>@yield('title', 'PulseNode') — Server &amp; Container Monitoring</title>
    @vite(['resources/css/app.css', 'resources/js/app.js'])
</head>
<body class="min-h-screen bg-slate-950 text-slate-100 antialiased selection:bg-emerald-500/30">
    @auth
    <header class="sticky top-0 z-30 border-b border-slate-800/80 bg-slate-950/90 backdrop-blur">
        <div class="mx-auto flex max-w-7xl items-center justify-between px-4 py-3 sm:px-6 lg:px-8">
            <div class="flex items-center gap-6">
                <a href="{{ route('dashboard') }}" class="flex items-center gap-2.5 font-semibold tracking-tight text-white">
                    <span class="flex h-8 w-8 items-center justify-center rounded-lg bg-emerald-500/15 text-emerald-400 ring-1 ring-emerald-500/30">
                        <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                            <path stroke-linecap="round" stroke-linejoin="round" d="M3 12h4l3-7 4 14 3-7h4" />
                        </svg>
                    </span>
                    <span>PulseNode</span>
                    <span class="rounded bg-slate-800 px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wider text-emerald-400">Axum + Laravel + Leptos</span>
                </a>
                <nav class="hidden items-center gap-5 text-sm md:flex">
                    <a href="{{ route('dashboard') }}" class="{{ request()->routeIs('dashboard') || request()->routeIs('servers.*') ? 'text-white font-medium' : 'text-slate-400 hover:text-slate-200' }}">Overview</a>
                    <a href="{{ route('troubleshooting.index') }}" class="{{ request()->routeIs('troubleshooting.*') ? 'text-white font-medium' : 'text-slate-400 hover:text-slate-200' }}">Troubleshooting</a>
                    <a href="{{ route('notifications.index') }}" class="{{ request()->routeIs('notifications.*') ? 'text-white font-medium' : 'text-slate-400 hover:text-slate-200' }}">Alerts &amp; Webhooks</a>
                    @if (auth()->user()->isAdmin())
                        <a href="{{ route('admin.users') }}" class="{{ request()->routeIs('admin.users*') ? 'text-white font-medium' : 'text-slate-400 hover:text-slate-200' }}">Users &amp; RBAC</a>
                    @endif
                </nav>
            </div>
            <div class="flex items-center gap-3">
                <span class="rounded-full border border-slate-700 bg-slate-900 px-2.5 py-0.5 text-[11px] font-medium uppercase text-sky-400">{{ auth()->user()->role }}</span>
                <span class="hidden text-xs text-slate-400 sm:inline">{{ auth()->user()->name }}</span>
                <form method="POST" action="{{ route('logout') }}">
                    @csrf
                    <button type="submit" class="rounded-lg border border-slate-800 bg-slate-900 px-3 py-1.5 text-xs font-medium text-slate-300 transition hover:border-slate-700 hover:bg-slate-800 hover:text-white">
                        Sign out
                    </button>
                </form>
            </div>
        </div>
    </header>
    @endauth

    <main class="mx-auto max-w-7xl px-4 py-6 sm:px-6 lg:px-8">
        @if (session('status'))
            <div class="mb-5 rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-3 text-sm text-emerald-300">
                {{ session('status') }}
            </div>
        @endif

        @if ($errors->any())
            <div class="mb-5 rounded-xl border border-rose-500/30 bg-rose-500/10 px-4 py-3 text-sm text-rose-300">
                <ul class="list-disc pl-5 space-y-1">
                    @foreach ($errors->all() as $error)
                        <li>{{ $error }}</li>
                    @endforeach
                </ul>
            </div>
        @endif

        @yield('content')
    </main>

    @stack('scripts')
</body>
</html>
