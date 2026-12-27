@extends('layouts.app')

@section('title', 'Users & RBAC')

@section('content')
<div class="space-y-6">
    <div>
        <h1 class="text-2xl font-bold text-white">Users &amp; Access Control (RBAC)</h1>
        <p class="mt-1 text-sm text-slate-400">Manage operator permissions across Laravel UI and Rust Axum WebSocket endpoints.</p>
    </div>

    <div class="grid gap-6 lg:grid-cols-3">
        <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5">
            <h2 class="mb-4 text-sm font-semibold text-white">Create User</h2>
            <form method="POST" action="{{ route('admin.users.store') }}" class="space-y-4">
                @csrf
                <div>
                    <label class="mb-1 block text-xs text-slate-300">Name</label>
                    <input name="name" type="text" required class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white">
                </div>
                <div>
                    <label class="mb-1 block text-xs text-slate-300">Email</label>
                    <input name="email" type="email" required class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white">
                </div>
                <div>
                    <label class="mb-1 block text-xs text-slate-300">Password</label>
                    <input name="password" type="password" required class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white">
                </div>
                <div>
                    <label class="mb-1 block text-xs text-slate-300">Role</label>
                    <select name="role" class="w-full rounded-xl border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-white">
                        <option value="viewer">viewer (Read-only)</option>
                        <option value="operator">operator (Containers, Terminal, Diagnostics)</option>
                        <option value="admin">admin (Full access)</option>
                    </select>
                </div>
                <button type="submit" class="w-full rounded-xl bg-emerald-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-emerald-400">
                    Create User
                </button>
            </form>
        </div>

        <div class="rounded-2xl border border-slate-800 bg-slate-900/70 p-5 lg:col-span-2">
            <h2 class="mb-4 text-sm font-semibold text-white">Registered Users</h2>
            <div class="overflow-x-auto">
                <table class="w-full text-left text-xs">
                    <thead class="border-b border-slate-800 text-slate-400">
                        <tr>
                            <th class="pb-2">User</th>
                            <th class="pb-2">Role</th>
                            <th class="pb-2">Status</th>
                            <th class="pb-2 text-right">Update</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-slate-800/60">
                        @foreach ($users as $u)
                            <tr>
                                <td class="py-3">
                                    <div class="font-medium text-white">{{ $u->name }}</div>
                                    <div class="text-slate-400">{{ $u->email }}</div>
                                </td>
                                <td colspan="3" class="py-3">
                                    <form method="POST" action="{{ route('admin.users.update', $u) }}" class="flex items-center justify-end gap-2">
                                        @csrf
                                        @method('PATCH')
                                        <select name="role" class="rounded-lg border border-slate-700 bg-slate-950 px-2.5 py-1 text-xs text-white">
                                            @foreach (['admin', 'operator', 'viewer'] as $r)
                                                <option value="{{ $r }}" @selected($u->role === $r)>{{ $r }}</option>
                                            @endforeach
                                        </select>
                                        <label class="flex items-center gap-1.5 text-slate-300">
                                            <input type="hidden" name="is_active" value="0">
                                            <input type="checkbox" name="is_active" value="1" @checked($u->is_active) class="rounded border-slate-700 bg-slate-950">
                                            Active
                                        </label>
                                        <button type="submit" class="rounded-lg bg-slate-800 px-3 py-1 text-xs text-emerald-300 hover:bg-slate-700">Save</button>
                                    </form>
                                </td>
                            </tr>
                        @endforeach
                    </tbody>
                </table>
            </div>
        </div>
    </div>
</div>
@endsection
