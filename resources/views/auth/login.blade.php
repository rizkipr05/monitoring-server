@extends('layouts.app')

@section('title', 'Sign In')

@section('content')
<div class="flex min-h-[82vh] items-center justify-center">
    <div class="w-full max-w-md rounded-2xl border border-slate-800 bg-slate-900/80 p-8 shadow-2xl">
        <div class="mb-6 flex items-center gap-3">
            <span class="flex h-10 w-10 items-center justify-center rounded-xl bg-emerald-500/15 text-emerald-400 ring-1 ring-emerald-500/30">
                <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                    <path stroke-linecap="round" stroke-linejoin="round" d="M3 12h4l3-7 4 14 3-7h4" />
                </svg>
            </span>
            <div>
                <h1 class="text-xl font-semibold text-white">PulseNode NOC</h1>
                <p class="text-xs text-slate-400">Sign in to inspect monitored servers</p>
            </div>
        </div>

        <form method="POST" action="{{ url('/login') }}" class="space-y-4">
            @csrf
            <div>
                <label for="email" class="mb-1.5 block text-xs font-medium text-slate-300">Email</label>
                <input id="email" name="email" type="email" value="{{ old('email', 'admin@monitoring.local') }}" required autofocus
                    class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3.5 py-2.5 text-sm text-white placeholder-slate-500 focus:border-emerald-500 focus:outline-none">
            </div>

            <div>
                <label for="password" class="mb-1.5 block text-xs font-medium text-slate-300">Password</label>
                <input id="password" name="password" type="password" required
                    class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3.5 py-2.5 text-sm text-white placeholder-slate-500 focus:border-emerald-500 focus:outline-none">
            </div>

            <div class="flex items-center justify-between text-xs">
                <label class="flex items-center gap-2 text-slate-400">
                    <input type="checkbox" name="remember" class="rounded border-slate-700 bg-slate-950 text-emerald-500">
                    Remember me
                </label>
                <a href="{{ route('register') }}" class="text-emerald-400 hover:text-emerald-300">Create account</a>
            </div>

            <button type="submit" class="w-full rounded-xl bg-emerald-500 px-4 py-2.5 text-sm font-semibold text-slate-950 transition hover:bg-emerald-400">
                Sign in
            </button>
        </form>

        <div class="mt-5 rounded-xl border border-slate-800 bg-slate-950/70 p-3 text-xs text-slate-400">
            <span class="font-medium text-slate-300">Seeded demo login:</span>
            <code class="text-emerald-400">admin@monitoring.local</code> / <code class="text-emerald-400">password</code>
        </div>
    </div>
</div>
@endsection
