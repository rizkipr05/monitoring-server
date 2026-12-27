use crate::db::NotificationTarget;
use chrono::Utc;

pub fn should_notify_channel(target: &NotificationTarget, metric_type: &str, resolved: bool) -> bool {
    if !target.is_enabled {
        return false;
    }
    if resolved {
        return target.config.on_recovery;
    }
    if metric_type.starts_with("container:") {
        return target.config.on_container_down;
    }
    target.config.on_resource_high
}

pub fn format_alert_message(
    server_name: &str,
    metric_type: &str,
    severity: &str,
    message: &str,
    resolved: bool,
) -> String {
    let ts = Utc::now().format("%Y-%m-%d %H:%M:%S UTC");
    if resolved {
        format!(
            "✅ *PULSENODE RECOVERY*\nServer: *{server_name}*\nTarget: `{metric_type}`\nStatus: {message}\nWaktu: {ts}"
        )
    } else {
        let icon = if severity.eq_ignore_ascii_case("critical") { "🚨" } else { "⚠️" };
        format!(
            "{icon} *PULSENODE ALERT [{}]*\nServer: *{server_name}*\nTarget: `{metric_type}`\nMasalah: {message}\nWaktu: {ts}",
            severity.to_uppercase()
        )
    }
}

fn waha_chat_id(target: &str) -> String {
    let t = target.trim();
    if t.contains('@') {
        t.to_string()
    } else {
        let digits: String = t.chars().filter(|c| c.is_ascii_digit()).collect();
        format!("{digits}@c.us")
    }
}

pub async fn dispatch_notification(
    client: &reqwest::Client,
    target: &NotificationTarget,
    text: &str,
) -> Result<(u16, String), String> {
    let url = target.url.trim();
    if url.is_empty() {
        return Err("Notification URL is empty".to_string());
    }

    let req = match target.kind.as_str() {
        "whatsapp" => {
            let dest = target.config.target.trim();
            let key = target.config.api_key.trim();
            let preset = target.config.wa_preset.trim().to_ascii_lowercase();

            if preset == "callmebot" {
                let mut builder = client
                    .get(url)
                    .query(&[("phone", dest), ("text", text), ("apikey", key)]);
                if !key.is_empty() {
                    builder = builder.header("Authorization", key);
                }
                builder
            } else {
                let body = match preset.as_str() {
                    "fonnte" => serde_json::json!({
                        "target": dest,
                        "message": text,
                    }),
                    "wablas" => serde_json::json!({
                        "phone": dest,
                        "message": text,
                    }),
                    "waha" => serde_json::json!({
                        "chatId": waha_chat_id(dest),
                        "text": text,
                        "session": "default",
                    }),
                    "evolution" => serde_json::json!({
                        "number": dest,
                        "text": text,
                    }),
                    _ => serde_json::json!({
                        "source": "PulseNode",
                        "target": dest,
                        "to": dest,
                        "phone": dest,
                        "number": dest,
                        "chatId": dest,
                        "message": text,
                        "text": text,
                    }),
                };

                let mut builder = client.post(url).json(&body);
                if !key.is_empty() {
                    match preset.as_str() {
                        "waha" => builder = builder.header("X-Api-Key", key),
                        "evolution" => builder = builder.header("apikey", key),
                        "fonnte" | "wablas" => builder = builder.header("Authorization", key),
                        _ => {
                            builder = builder
                                .header("Authorization", format!("Bearer {key}"))
                                .header("X-Api-Key", key);
                        }
                    }
                }
                builder
            }
        }
        "slack" => client.post(url).json(&serde_json::json!({ "text": text })),
        "discord" => client.post(url).json(&serde_json::json!({ "content": text })),
        _ => client.post(url).json(&serde_json::json!({
            "source": "PulseNode",
            "message": text,
            "text": text,
            "timestamp": Utc::now().to_rfc3339(),
        })),
    };

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Request error ke {url}: {e}"))?;
    let status = resp.status().as_u16();
    let snippet = resp
        .text()
        .await
        .unwrap_or_default()
        .chars()
        .take(240)
        .collect::<String>();

    if status >= 200 && status < 300 {
        Ok((status, snippet))
    } else {
        Err(format!("HTTP {status}: {snippet}"))
    }
}
