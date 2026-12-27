@extends('layouts.app')

@section('title', 'Register')

@section('content')
<div class="flex min-h-[82vh] items-center justify-center">
    <div class="w-full max-w-md rounded-2xl border border-slate-800 bg-slate-900/80 p-8 shadow-2xl">
        <div class="mb-6">
            <h1 class="text-xl font-semibold text-white">Create operator account</h1>
            <p class="text-xs text-slate-400">Register to manage servers and Rust monitoring agents</p>
        </div>

        <form method="POST" action="{{ url('/register') }}" class="space-y-4">
            @csrf
            <div>
                <label for="name" class="mb-1.5 block text-xs font-medium text-slate-300">Full Name</label>
                <input id="name" name="name" type="text" value="{{ old('name') }}" required autofocus
                    class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3.5 py-2.5 text-sm text-white focus:border-emerald-500 focus:outline-none">
            </div>

            <div>
                <label for="email" class="mb-1.5 block text-xs font-medium text-slate-300">Email</label>
                <input id="email" name="email" type="email" value="{{ old('email') }}" required
                    class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3.5 py-2.5 text-sm text-white focus:border-emerald-500 focus:outline-none">
            </div>

            <div>
                <label for="password" class="mb-1.5 block text-xs font-medium text-slate-300">Password</label>
                <input id="password" name="password" type="password" required
                    class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3.5 py-2.5 text-sm text-white focus:border-emerald-500 focus:outline-none">
            </div>

            <div>
                <label for="password_confirmation" class="mb-1.5 block text-xs font-medium text-slate-300">Confirm Password</label>
                <input id="password_confirmation" name="password_confirmation" type="password" required
                    class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3.5 py-2.5 text-sm text-white focus:border-emerald-500 focus:outline-none">
            </div>

            <button type="submit" class="w-full rounded-xl bg-emerald-500 px-4 py-2.5 text-sm font-semibold text-slate-950 transition hover:bg-emerald-400">
                Create account
            </button>
        </form>

        <p class="mt-4 text-center text-xs text-slate-400">
            Already registered? <a href="{{ route('login') }}" class="text-emerald-400 hover:text-emerald-300">Sign in</a>
        </p>
    </div>
</div>
@endsection
