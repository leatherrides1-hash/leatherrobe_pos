//! Offline synchronization engine: outbox inspection, HTTP push/pull with exponential
//! backoff retry, idempotent acknowledgements, and conflict resolution.

use chrono::{Duration, Utc};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as JsonValue};

use crate::audit::{record_audit, AuditEntry};
use crate::auth::require_permission;
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::services::inventory_service::{get_cross_branch_availability, CrossBranchSkuDto};
use crate::services::settings_service::load_system_settings;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HubStockResponseDto {
    pub source: String,
    pub items: Vec<CrossBranchSkuDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatusDto {
    pub central_server_url: String,
    pub pending_count: i64,
    pub failed_count: i64,
    pub synced_count: i64,
    pub open_conflicts_count: i64,
    pub last_sync_at: Option<String>,
    pub last_server_seq: i64,
    pub last_error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncOutboxItemDto {
    pub seq: i64,
    pub event_id: String,
    pub location_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub operation: String,
    pub status: String,
    pub retry_count: i64,
    pub last_error: String,
    pub created_at: String,
    pub synced_at: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncConflictDto {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub local_payload_json: String,
    pub server_payload_json: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRunResultDto {
    pub pushed_count: usize,
    pub pulled_count: usize,
    pub conflicts_detected: usize,
    pub server_seq: i64,
    pub message: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerPushResponse {
    acked_event_ids: Vec<String>,
    conflicts: Vec<ServerConflict>,
    server_seq: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerConflict {
    id: String,
    entity_type: String,
    entity_id: String,
    local_payload: JsonValue,
    server_payload: JsonValue,
    created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerPullResponse {
    events: Vec<JsonValue>,
    latest_seq: i64,
}

fn get_state_val(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM sync_state WHERE key = ?1", params![key], |r| r.get(0))
        .optional()?)
}

fn set_state_val(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO sync_state (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn get_sync_status(conn: &Connection, session_token: &str) -> AppResult<SyncStatusDto> {
    require_permission(conn, session_token, "sync.manage")?;
    let sys = load_system_settings(conn)?;
    let pending_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sync_outbox WHERE status = 'PENDING'",
        [],
        |r| r.get(0),
    )?;
    let failed_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sync_outbox WHERE status = 'FAILED'",
        [],
        |r| r.get(0),
    )?;
    let synced_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sync_outbox WHERE status = 'SYNCED'",
        [],
        |r| r.get(0),
    )?;
    let open_conflicts_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sync_conflicts WHERE status = 'OPEN'",
        [],
        |r| r.get(0),
    )?;
    let last_sync_at = get_state_val(conn, "last_sync_at")?;
    let last_server_seq = get_state_val(conn, "last_server_seq")?
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    let last_error = get_state_val(conn, "last_error")?.filter(|s| !s.is_empty());

    Ok(SyncStatusDto {
        central_server_url: sys.central_server_url,
        pending_count,
        failed_count,
        synced_count,
        open_conflicts_count,
        last_sync_at,
        last_server_seq,
        last_error,
    })
}

pub fn list_sync_outbox(
    conn: &Connection,
    session_token: &str,
    status_filter: Option<String>,
) -> AppResult<Vec<SyncOutboxItemDto>> {
    require_permission(conn, session_token, "sync.manage")?;
    let status = status_filter
        .as_deref()
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty());
    let mut stmt = conn.prepare(
        "SELECT seq, event_id, location_id, entity_type, entity_id, operation, status,
                retry_count, last_error, created_at, synced_at
         FROM sync_outbox
         WHERE (?1 IS NULL OR status = ?1)
         ORDER BY seq DESC
         LIMIT 200",
    )?;
    let rows = stmt.query_map(params![status], |r| {
        Ok(SyncOutboxItemDto {
            seq: r.get(0)?,
            event_id: r.get(1)?,
            location_id: r.get(2)?,
            entity_type: r.get(3)?,
            entity_id: r.get(4)?,
            operation: r.get(5)?,
            status: r.get(6)?,
            retry_count: r.get(7)?,
            last_error: r.get(8)?,
            created_at: r.get(9)?,
            synced_at: r.get(10)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn list_sync_conflicts(
    conn: &Connection,
    session_token: &str,
) -> AppResult<Vec<SyncConflictDto>> {
    require_permission(conn, session_token, "sync.manage")?;
    let mut stmt = conn.prepare(
        "SELECT id, entity_type, entity_id, local_payload_json, server_payload_json, status, created_at
         FROM sync_conflicts
         ORDER BY CASE status WHEN 'OPEN' THEN 0 ELSE 1 END, created_at DESC
         LIMIT 100",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(SyncConflictDto {
            id: r.get(0)?,
            entity_type: r.get(1)?,
            entity_id: r.get(2)?,
            local_payload_json: r.get(3)?,
            server_payload_json: r.get(4)?,
            status: r.get(5)?,
            created_at: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn resolve_sync_conflict(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    conflict_id: String,
    resolution: String,
) -> AppResult<()> {
    let ctx = require_permission(conn, session_token, "sync.manage")?;
    let status = resolution.trim().to_uppercase();
    if !matches!(status.as_str(), "RESOLVED_SERVER" | "RESOLVED_CLIENT") {
        return Err(AppError::Validation(
            "Resolution must be RESOLVED_SERVER or RESOLVED_CLIENT".into(),
        ));
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let updated = tx.execute(
        "UPDATE sync_conflicts SET status = ?1, resolved_by = ?2, resolved_at = ?3
         WHERE id = ?4 AND status = 'OPEN'",
        params![status, ctx.user_id, utc_now_iso(), conflict_id],
    )?;
    if updated == 0 {
        return Err(AppError::NotFound("Open sync conflict not found".into()));
    }
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "SYNC_CONFLICT_RESOLVED",
            entity_type: "sync_conflict",
            entity_id: &conflict_id,
            before: None,
            after: Some(&json!({ "resolution": status })),
        },
    )?;
    tx.commit()?;
    Ok(())
}

/// Pushes pending/retryable outbox batches to the central Node.js server and pulls new remote events.
/// When `force` is true (manual Sync Now), resets retry backoff so all FAILED items are retried immediately.
pub fn run_sync_now(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    shared_secret: Option<String>,
    force: Option<bool>,
) -> AppResult<SyncRunResultDto> {
    let _ctx = require_permission(conn, session_token, "sync.manage")?;
    if force.unwrap_or(false) {
        conn.execute(
            "UPDATE sync_outbox SET next_retry_at = NULL WHERE status = 'FAILED'",
            [],
        )?;
    }
    sync_cycle(conn, device_id, shared_secret.as_deref())
}

pub fn sync_cycle(
    conn: &mut Connection,
    device_id: &str,
    shared_secret: Option<&str>,
) -> AppResult<SyncRunResultDto> {
    let sys = load_system_settings(conn)?;
    let base_url = sys.central_server_url.trim().trim_end_matches('/').to_string();
    if base_url.is_empty() {
        return Err(AppError::Validation("Central server URL is not configured".into()));
    }

    let now = utc_now_iso();
    let mut stmt = conn.prepare(
        "SELECT seq, event_id, location_id, entity_type, entity_id, operation, payload_json, retry_count
         FROM sync_outbox
         WHERE status = 'PENDING' OR (status = 'FAILED' AND (next_retry_at IS NULL OR next_retry_at <= ?1))
         ORDER BY seq ASC
         LIMIT 100",
    )?;
    let batch: Vec<(i64, String, String, String, String, String, String, i64)> = stmt
        .query_map(params![now], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| AppError::Internal(format!("HTTP client init failed: {e}")))?;

    let mut pushed_count = 0usize;
    let mut conflicts_detected = 0usize;
    let mut server_seq = get_state_val(conn, "last_server_seq")?
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);

    if !batch.is_empty() {
        let events_json: Vec<JsonValue> = batch
            .iter()
            .map(|(_, event_id, loc_id, etype, eid, op, payload_raw, _)| {
                let payload: JsonValue =
                    serde_json::from_str(payload_raw).unwrap_or_else(|_| json!({}));
                json!({
                    "eventId": event_id,
                    "locationId": loc_id,
                    "entityType": etype,
                    "entityId": eid,
                    "operation": op,
                    "payload": payload,
                })
            })
            .collect();

        let mut req = client
            .post(format!("{base_url}/api/sync/push"))
            .json(&json!({ "deviceId": device_id, "events": events_json }));
        if let Some(secret) = shared_secret.filter(|s| !s.is_empty()) {
            req = req.header("x-sync-secret", secret);
        }

        match req.send() {
            Ok(resp) if resp.status().is_success() => {
                let body: ServerPushResponse = resp
                    .json()
                    .map_err(|e| AppError::Internal(format!("Invalid sync response: {e}")))?;
                let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
                let synced_at = utc_now_iso();
                for eid in &body.acked_event_ids {
                    tx.execute(
                        "UPDATE sync_outbox SET status = 'SYNCED', synced_at = ?1, last_error = '' WHERE event_id = ?2",
                        params![synced_at, eid],
                    )?;
                }
                for c in &body.conflicts {
                    tx.execute(
                        "INSERT OR IGNORE INTO sync_conflicts (id, entity_type, entity_id, local_payload_json, server_payload_json, status, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, 'OPEN', ?6)",
                        params![
                            c.id,
                            c.entity_type,
                            c.entity_id,
                            c.local_payload.to_string(),
                            c.server_payload.to_string(),
                            c.created_at
                        ],
                    )?;
                }
                set_state_val(&tx, "last_error", "")?;
                tx.commit()?;
                pushed_count = body.acked_event_ids.len();
                conflicts_detected = body.conflicts.len();
                server_seq = server_seq.max(body.server_seq);
            }
            Ok(resp) => {
                let msg = format!("Central server returned HTTP {}", resp.status());
                mark_batch_failed(conn, &batch, &msg)?;
                return Err(AppError::Internal(msg));
            }
            Err(err) => {
                let msg = format!("Offline or unreachable: {err}");
                mark_batch_failed(conn, &batch, &msg)?;
                return Err(AppError::Internal(msg));
            }
        }
    }

    // Pull latest cursor
    let mut pull_req = client.get(format!("{base_url}/api/sync/pull?since={server_seq}&limit=100"));
    if let Some(secret) = shared_secret.filter(|s| !s.is_empty()) {
        pull_req = pull_req.header("x-sync-secret", secret);
    }
    let mut pulled_count = 0usize;
    if let Ok(resp) = pull_req.send() {
        if resp.status().is_success() {
            if let Ok(pull) = resp.json::<ServerPullResponse>() {
                pulled_count = pull.events.len();
                server_seq = server_seq.max(pull.latest_seq);
            }
        }
    }

    set_state_val(conn, "last_sync_at", &utc_now_iso())?;
    set_state_val(conn, "last_server_seq", &server_seq.to_string())?;
    set_state_val(conn, "last_error", "")?;

    Ok(SyncRunResultDto {
        pushed_count,
        pulled_count,
        conflicts_detected,
        server_seq,
        message: format!("Synced {pushed_count} pushed, {pulled_count} pulled (seq {server_seq})."),
    })
}

fn mark_batch_failed(
    conn: &mut Connection,
    batch: &[(i64, String, String, String, String, String, String, i64)],
    msg: &str,
) -> AppResult<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for (seq, _, _, _, _, _, _, retry_count) in batch {
        let backoff_secs = 15 * (1i64 << (*retry_count).min(6));
        let next_retry = (Utc::now() + Duration::seconds(backoff_secs))
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        tx.execute(
            "UPDATE sync_outbox SET status = 'FAILED', retry_count = retry_count + 1, last_error = ?1, next_retry_at = ?2 WHERE seq = ?3",
            params![msg, next_retry, seq],
        )?;
    }
    set_state_val(&tx, "last_error", msg)?;
    tx.commit()?;
    Ok(())
}

/// Queries the Central Hub (PostgreSQL) for real-time stock across all outlets/warehouses,
/// falling back cleanly to local SQLite when offline or unconfigured.
pub fn fetch_hub_stock_availability(
    conn: &Connection,
    session_token: &str,
    shared_secret: Option<&str>,
    search: Option<String>,
    only_out_of_stock_here: bool,
    limit: Option<i64>,
) -> AppResult<HubStockResponseDto> {
    let ctx = require_permission(conn, session_token, "inventory.view")?;
    let sys = load_system_settings(conn)?;
    let base_url = sys.central_server_url.trim().trim_end_matches('/').to_string();

    if !base_url.is_empty() {
        if let Ok(client) = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(4))
            .build()
        {
            let mut req = client
                .get(format!("{base_url}/api/hub/stock-availability"))
                .query(&[
                    ("search", search.as_deref().unwrap_or("")),
                    ("currentLocationId", ctx.location_id.as_str()),
                    ("onlyOutOfStockHere", if only_out_of_stock_here { "true" } else { "false" }),
                    ("limit", &limit.unwrap_or(100).to_string()),
                ]);
            if let Some(secret) = shared_secret.filter(|s| !s.is_empty()) {
                req = req.header("x-sync-secret", secret);
            }
            if let Ok(resp) = req.send() {
                if resp.status().is_success() {
                    if let Ok(items) = resp.json::<Vec<CrossBranchSkuDto>>() {
                        return Ok(HubStockResponseDto {
                            source: "HUB_POSTGRES".into(),
                            items,
                        });
                    }
                }
            }
        }
    }

    let items = get_cross_branch_availability(conn, session_token, search, only_out_of_stock_here, limit)?;
    Ok(HubStockResponseDto {
        source: "LOCAL_OFFLINE".into(),
        items,
    })
}

/// Inserts a manual sync event (used for mutable master updates).
pub fn enqueue_sync_event(
    conn: &Connection,
    location_id: &str,
    entity_type: &str,
    entity_id: &str,
    operation: &str,
    payload: &JsonValue,
) -> AppResult<()> {
    conn.execute(
        "INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            new_id(),
            location_id,
            entity_type,
            entity_id,
            operation,
            payload.to_string(),
            utc_now_iso()
        ],
    )?;
    Ok(())
}
