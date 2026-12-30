use crate::services::fleet_logic::gather_fleet_containers;
use crate::services::ssh_manager::run_ssh_on_server;
use crate::state::AppState;
use tokio::process::Command;

pub fn detect_db_engine(name: &str, image: &str) -> Option<&'static str> {
    let h = format!("{} {}", name.to_ascii_lowercase(), image.to_ascii_lowercase());
    if h.contains("postgres") || h.contains("timescale") {
        Some("postgresql")
    } else if h.contains("mariadb") {
        Some("mariadb")
    } else if h.contains("mysql") || h.ends_with("-db") || h.ends_with("_db") {
        if h.contains("postgres") {
            Some("postgresql")
        } else {
            Some("mysql")
        }
    } else if h.contains("redis") || h.contains("valkey") {
        Some("redis")
    } else if h.contains("mongo") {
        Some("mongodb")
    } else {
        None
    }
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

async fn exec_host_shell(state: &AppState, server_id: i64, cmd: &str) -> Result<String, String> {
    let srv = state.db.find_server_by_id(server_id).await.ok().flatten();
    if let Some(ref s) = srv {
        if s.connection_mode == "ssh" && !state.has_agent(server_id).await {
            return run_ssh_on_server(s, &state.jwt_secret, cmd).await;
        }
    }

    let out = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        Command::new("sh").args(["-lc", cmd]).output(),
    )
    .await
    .map_err(|_| "Timeout menjalankan perintah database".to_string())?
    .map_err(|e| format!("Gagal menjalankan shell: {e}"))?;

    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Err(if !err.is_empty() { err } else { stdout })
    }
}

pub async fn list_database_containers(state: &AppState) -> Vec<serde_json::Value> {
    let (_, _, all) = gather_fleet_containers(state).await;
    all.into_iter()
        .filter_map(|c| {
            let name = c.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let image = c.get("image").and_then(|v| v.as_str()).unwrap_or("");
            let role = c.get("role").and_then(|v| v.as_str()).unwrap_or("");
            let engine = detect_db_engine(name, image);
            if role != "database" && engine.is_none() {
                return None;
            }
            Some(serde_json::json!({
                "server_id": c.get("server_id").and_then(|v| v.as_i64()).unwrap_or(1),
                "server_name": c.get("server_name").and_then(|v| v.as_str()).unwrap_or("Server"),
                "container_id": c.get("id").and_then(|v| v.as_str()).unwrap_or(name),
                "name": name,
                "image": image,
                "project": c.get("project").and_then(|v| v.as_str()).unwrap_or("standalone"),
                "engine": engine.unwrap_or("database"),
                "state": c.get("state").and_then(|v| v.as_str()).unwrap_or("unknown"),
                "status": c.get("status").and_then(|v| v.as_str()).unwrap_or(""),
                "ports": c.get("ports").cloned().unwrap_or_else(|| serde_json::json!([])),
                "memory_usage": c.get("memory_usage").cloned().unwrap_or(serde_json::Value::Null),
            }))
        })
        .collect()
}

pub async fn inspect_container_schema(
    state: &AppState,
    server_id: i64,
    container_name: &str,
) -> Result<serde_json::Value, String> {
    let cname = container_name.trim();
    if cname.is_empty() || cname.contains('/') || cname.contains("..") {
        return Err("Nama container tidak valid".to_string());
    }

    let containers = list_database_containers(state).await;
    let info = containers
        .into_iter()
        .find(|c| {
            c.get("server_id").and_then(|v| v.as_i64()) == Some(server_id)
                && c.get("name").and_then(|v| v.as_str()) == Some(cname)
        })
        .ok_or_else(|| format!("Database container '{cname}' tidak ditemukan"))?;

    let engine = info.get("engine").and_then(|v| v.as_str()).unwrap_or("postgresql");
    if info.get("state").and_then(|v| v.as_str()) != Some("running") {
        return Err(format!("Container '{cname}' sedang tidak running"));
    }

    let q_cname = sh_quote(cname);
    match engine {
        "postgresql" => {
            let db_list_cmd = format!(
                r#"docker exec {q_cname} sh -c 'export PGPASSWORD="${{POSTGRES_PASSWORD:-}}"; psql -U "${{POSTGRES_USER:-postgres}}" -d postgres -t -A -c "SELECT datname || '\''|'\'' || pg_size_pretty(pg_database_size(datname)) FROM pg_database WHERE datistemplate = false ORDER BY datname;"'"#
            );
            let db_raw = exec_host_shell(state, server_id, &db_list_cmd).await?;
            let mut databases = Vec::new();
            for line in db_raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
                let mut sp = line.splitn(2, '|');
                let db_name = sp.next().unwrap_or("").trim().to_string();
                let size_pretty = sp.next().unwrap_or("-").trim().to_string();
                if db_name.is_empty() {
                    continue;
                }
                let q_db = sh_quote(&db_name);
                let tbl_cmd = format!(
                    r#"docker exec {q_cname} sh -c 'export PGPASSWORD="${{POSTGRES_PASSWORD:-}}"; psql -U "${{POSTGRES_USER:-postgres}}" -d {q_db} -t -A -c "SELECT t.table_schema || '\''|'\'' || t.table_name || '\''|'\'' || COALESCE(st.n_live_tup,0)::text || '\''|'\'' || COALESCE(pg_size_pretty(pg_total_relation_size(quote_ident(t.table_schema)||'\''.'\''||quote_ident(t.table_name))),'\''0 B'\'') || '\''|'\'' || COALESCE(c.column_name,'\'''\'') || '\''|'\'' || COALESCE(c.data_type,'\'''\'') || '\''|'\'' || COALESCE(c.is_nullable,'\''YES'\'') FROM information_schema.tables t LEFT JOIN pg_stat_user_tables st ON st.schemaname=t.table_schema AND st.relname=t.table_name LEFT JOIN information_schema.columns c ON c.table_schema=t.table_schema AND c.table_name=t.table_name WHERE t.table_schema NOT IN ('\''pg_catalog'\'','\''information_schema'\'') AND t.table_type='\''BASE TABLE'\'' ORDER BY t.table_schema, t.table_name, c.ordinal_position;"'"#
                );
                let tbl_raw = exec_host_shell(state, server_id, &tbl_cmd).await.unwrap_or_default();
                let tables = parse_table_column_rows(&tbl_raw, false);
                databases.push(serde_json::json!({
                    "name": db_name,
                    "size_pretty": size_pretty,
                    "tables_count": tables.len(),
                    "tables": tables,
                }));
            }
            Ok(serde_json::json!({
                "ok": true,
                "container": cname,
                "engine": engine,
                "image": info.get("image"),
                "databases": databases,
            }))
        }
        "mysql" | "mariadb" => {
            let cmd = format!(
                r#"docker exec {q_cname} sh -c '
export MYSQL_PWD="${{MYSQL_ROOT_PASSWORD:-${{MYSQL_PASSWORD:-}}}}"
U="root"
if [ -z "${{MYSQL_ROOT_PASSWORD:-}}" ] && [ -n "${{MYSQL_USER:-}}" ]; then U="$MYSQL_USER"; fi
CLI="mysql"; command -v mariadb >/dev/null 2>&1 && CLI="mariadb"
$CLI -u"$U" -N -B -e "SELECT schema_name FROM information_schema.schemata WHERE schema_name NOT IN ('\''information_schema'\'','\''performance_schema'\'','\''mysql'\'','\''sys'\'') ORDER BY schema_name;" | while IFS= read -r db; do echo "===DB===$db"; done
$CLI -u"$U" -N -B -e "SELECT CONCAT_WS('\''|'\'', c.table_schema, c.table_name, IFNULL(t.table_rows,0), CONCAT(ROUND((IFNULL(t.data_length,0)+IFNULL(t.index_length,0))/1024,1), '\'' KB'\''), c.column_name, c.column_type, c.is_nullable, IFNULL(c.column_key,'\'''\'')) FROM information_schema.columns c JOIN information_schema.tables t ON t.table_schema=c.table_schema AND t.table_name=c.table_name WHERE c.table_schema NOT IN ('\''information_schema'\'','\''performance_schema'\'','\''mysql'\'','\''sys'\'') ORDER BY c.table_schema, c.table_name, c.ordinal_position;"
'"#
            );
            let raw = exec_host_shell(state, server_id, &cmd).await?;
            let mut db_names: Vec<String> = Vec::new();
            let mut row_lines = String::new();
            for line in raw.lines() {
                let t = line.trim();
                if let Some(db) = t.strip_prefix("===DB===") {
                    if !db.is_empty() {
                        db_names.push(db.to_string());
                    }
                } else if !t.is_empty() {
                    row_lines.push_str(t);
                    row_lines.push('\n');
                }
            }
            let all_tables = parse_table_column_rows(&row_lines, true);
            let databases: Vec<serde_json::Value> = db_names
                .into_iter()
                .map(|db| {
                    let tbls: Vec<serde_json::Value> = all_tables
                        .iter()
                        .filter(|t| t.get("schema").and_then(|v| v.as_str()) == Some(db.as_str()))
                        .cloned()
                        .collect();
                    serde_json::json!({
                        "name": db,
                        "size_pretty": format!("{} tabel", tbls.len()),
                        "tables_count": tbls.len(),
                        "tables": tbls,
                    })
                })
                .collect();

            Ok(serde_json::json!({
                "ok": true,
                "container": cname,
                "engine": engine,
                "image": info.get("image"),
                "databases": databases,
            }))
        }
        "redis" => {
            let cmd = format!("docker exec {q_cname} redis-cli INFO keyspace");
            let raw = exec_host_shell(state, server_id, &cmd).await?;
            let dbs: Vec<serde_json::Value> = raw
                .lines()
                .filter(|l| l.starts_with("db"))
                .map(|l| {
                    let mut p = l.splitn(2, ':');
                    serde_json::json!({
                        "name": p.next().unwrap_or("db0"),
                        "size_pretty": p.next().unwrap_or("").trim(),
                        "tables_count": 0,
                        "tables": [],
                    })
                })
                .collect();
            Ok(serde_json::json!({
                "ok": true,
                "container": cname,
                "engine": "redis",
                "image": info.get("image"),
                "databases": dbs,
            }))
        }
        other => Err(format!("Inspeksi schema belum didukung untuk engine '{other}'")),
    }
}

fn parse_table_column_rows(raw: &str, has_key_col: bool) -> Vec<serde_json::Value> {
    let mut order: Vec<(String, String)> = Vec::new();
    let mut map: std::collections::HashMap<(String, String), (i64, String, Vec<serde_json::Value>)> =
        std::collections::HashMap::new();

    for line in raw.lines() {
        let p: Vec<&str> = line.split('|').collect();
        if p.len() < 7 {
            continue;
        }
        let schema = p[0].trim().to_string();
        let table = p[1].trim().to_string();
        if table.is_empty() {
            continue;
        }
        let rows = p[2].trim().parse::<i64>().unwrap_or(0);
        let size_pretty = p[3].trim().to_string();
        let col_name = p[4].trim().to_string();
        let col_type = p[5].trim().to_string();
        let nullable = p[6].trim().eq_ignore_ascii_case("YES");
        let key_tag = if has_key_col { p.get(7).copied().unwrap_or("").trim() } else { "" };

        let key = (schema.clone(), table.clone());
        let entry = map.entry(key.clone()).or_insert_with(|| {
            order.push(key);
            (rows, size_pretty, Vec::new())
        });
        if !col_name.is_empty() {
            entry.2.push(serde_json::json!({
                "name": col_name,
                "type": col_type,
                "nullable": nullable,
                "key": key_tag,
            }));
        }
    }

    order
        .into_iter()
        .filter_map(|k| {
            map.remove(&k).map(|(rows, size_pretty, columns)| {
                serde_json::json!({
                    "schema": k.0,
                    "name": k.1,
                    "rows": rows,
                    "size_pretty": size_pretty,
                    "columns": columns,
                })
            })
        })
        .collect()
}

pub async fn dump_container_database(
    state: &AppState,
    server_id: i64,
    container_name: &str,
    db_name: Option<&str>,
) -> Result<(String, Vec<u8>), String> {
    let cname = container_name.trim();
    let containers = list_database_containers(state).await;
    let info = containers
        .into_iter()
        .find(|c| {
            c.get("server_id").and_then(|v| v.as_i64()) == Some(server_id)
                && c.get("name").and_then(|v| v.as_str()) == Some(cname)
        })
        .ok_or_else(|| format!("Database container '{cname}' tidak ditemukan"))?;

    let engine = info.get("engine").and_then(|v| v.as_str()).unwrap_or("postgresql");
    let q_cname = sh_quote(cname);
    let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let safe_db = db_name
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let (cmd, filename) = match engine {
        "postgresql" => {
            if let Some(db) = safe_db {
                let q_db = sh_quote(db);
                (
                    format!(
                        r#"docker exec {q_cname} sh -c 'export PGPASSWORD="${{POSTGRES_PASSWORD:-}}"; pg_dump -U "${{POSTGRES_USER:-postgres}}" -d {q_db} --clean --if-exists'"#
                    ),
                    format!("{cname}-{db}-{ts}.sql"),
                )
            } else {
                (
                    format!(
                        r#"docker exec {q_cname} sh -c 'export PGPASSWORD="${{POSTGRES_PASSWORD:-}}"; pg_dumpall -U "${{POSTGRES_USER:-postgres}}" --clean --if-exists'"#
                    ),
                    format!("{cname}-all-{ts}.sql"),
                )
            }
        }
        "mysql" | "mariadb" => {
            let dump_target = match safe_db {
                Some(db) => format!("--databases {}", sh_quote(db)),
                None => "--databases $( $CLI -u\"$U\" -N -B -e \"SELECT schema_name FROM information_schema.schemata WHERE schema_name NOT IN ('\\''information_schema'\\'','\\''performance_schema'\\'','\\''mysql'\\'','\\''sys'\\'');\" | tr '\\n' ' ' )".to_string(),
            };
            let db_tag = safe_db.unwrap_or("all");
            (
                format!(
                    r#"docker exec {q_cname} sh -c '
export MYSQL_PWD="${{MYSQL_ROOT_PASSWORD:-${{MYSQL_PASSWORD:-}}}}"
U="root"
if [ -z "${{MYSQL_ROOT_PASSWORD:-}}" ] && [ -n "${{MYSQL_USER:-}}" ]; then U="$MYSQL_USER"; fi
CLI="mysql"; command -v mariadb >/dev/null 2>&1 && CLI="mariadb"
DUMP="mysqldump"; command -v mariadb-dump >/dev/null 2>&1 && DUMP="mariadb-dump"
$DUMP -u"$U" --single-transaction --routines --triggers {dump_target}
'"#
                ),
                format!("{cname}-{db_tag}-{ts}.sql"),
            )
        }
        other => return Err(format!("Backup SQL belum didukung untuk engine '{other}'")),
    };

    let sql_text = exec_host_shell(state, server_id, &cmd).await?;
    Ok((filename, sql_text.into_bytes()))
}
