<?php

namespace App\Services;

use App\Models\User;

class AxumTokenService
{
    /**
     * Mint a compact HMAC-SHA256 token verified by the Rust Axum backend for WebSocket & API auth.
     */
    public function issueForUser(User $user, int $ttlSeconds = 3600): string
    {
        $secret = (string) config('services.axum.jwt_secret', env('APP_KEY', 'pulsenode-dev-secret'));

        $claims = json_encode([
            'sub' => $user->id,
            'email' => $user->email,
            'name' => $user->name,
            'role' => $user->role,
            'exp' => now()->addSeconds($ttlSeconds)->timestamp,
        ], JSON_THROW_ON_ERROR);

        $payloadB64 = $this->base64UrlEncode($claims);
        $sigB64 = $this->base64UrlEncode(hash_hmac('sha256', $payloadB64, $secret, true));

        return "{$payloadB64}.{$sigB64}";
    }

    private function base64UrlEncode(string $data): string
    {
        return rtrim(strtr(base64_encode($data), '+/', '-_'), '=');
    }
}
