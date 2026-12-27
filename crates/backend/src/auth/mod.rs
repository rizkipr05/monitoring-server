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

pub fn hash_password(plain: &str) -> Result<String, StatusCode> {
    bcrypt::hash(plain, bcrypt::DEFAULT_COST).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

pub fn verify_password(plain: &str, stored_hash: &str) -> bool {
    let normalized = if let Some(rest) = stored_hash.strip_prefix("$2y$") {
        format!("$2b${rest}")
    } else {
        stored_hash.to_string()
    };
    bcrypt::verify(plain, &normalized).unwrap_or(false)
}

pub fn issue_user_token(
    sub: i64,
    email: &str,
    name: &str,
    role: &str,
    secret: &str,
) -> Result<String, StatusCode> {
    let claims = AuthClaims {
        sub,
        email: email.to_string(),
        name: name.to_string(),
        role: role.to_string(),
        exp: Utc::now().timestamp() + 86400 * 7,
    };
    let payload = serde_json::to_vec(&claims).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let payload_b64 = URL_SAFE_NO_PAD.encode(payload);

    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    mac.update(payload_b64.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());

    Ok(format!("{payload_b64}.{sig_b64}"))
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

pub fn require_admin(claims: &AuthClaims) -> Result<(), StatusCode> {
    if claims.role == "admin" {
        Ok(())
    } else {
        Err(StatusCode::FORBIDDEN)
    }
}
