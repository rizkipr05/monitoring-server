use axum::http::{HeaderMap, StatusCode};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::Utc;
use hmac::{Hmac, Mac};
use pulsenode_shared::AuthClaims;
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn extract_bearer(headers: &HeaderMap, query_token: Option<&str>) -> Option<String> {
    if let Some(auth) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        if let Some(tok) = auth.strip_prefix("Bearer ").or_else(|| auth.strip_prefix("bearer ")) {
            let trimmed = tok.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }

    if let Some(agent_tok) = headers.get("x-agent-token").and_then(|v| v.to_str().ok()) {
        let trimmed = agent_tok.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }

    query_token
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(ToString::to_string)
}

pub fn verify_user_token(token: &str, secret: &str) -> Result<AuthClaims, StatusCode> {
    let (payload_b64, sig_b64) = token.split_once('.').ok_or(StatusCode::UNAUTHORIZED)?;

    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    mac.update(payload_b64.as_bytes());

    let sig_bytes = URL_SAFE_NO_PAD
        .decode(sig_b64)
        .map_err(|_| StatusCode::UNAUTHORIZED)?;

    mac.verify_slice(&sig_bytes)
        .map_err(|_| StatusCode::UNAUTHORIZED)?;

    let payload_bytes = URL_SAFE_NO_PAD
        .decode(payload_b64)
        .map_err(|_| StatusCode::UNAUTHORIZED)?;

    let claims: AuthClaims =
        serde_json::from_slice(&payload_bytes).map_err(|_| StatusCode::UNAUTHORIZED)?;

    if claims.exp < Utc::now().timestamp() {
        return Err(StatusCode::UNAUTHORIZED);
    }

    Ok(claims)
}

pub fn require_operator(claims: &AuthClaims) -> Result<(), StatusCode> {
    if matches!(claims.role.as_str(), "admin" | "operator") {
        Ok(())
    } else {
        Err(StatusCode::FORBIDDEN)
    }
}
