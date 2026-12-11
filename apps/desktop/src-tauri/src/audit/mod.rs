use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::AppResult;
use crate::ids::{new_id, utc_now_iso};

/// Input payload for writing an immutable audit log entry.
pub struct AuditEntry<'a> {
    pub location_id: Option<&'a str>,
    pub device_id: &'a str,
    pub actor_user_id: Option<&'a str>,
    pub manager_approval_id: Option<&'a str>,
    pub action: &'a str,
    pub entity_type: &'a str,
    pub entity_id: &'a str,
    pub before: Option<&'a Value>,
    pub after: Option<&'a Value>,
}

/// Appends an immutable audit entry within the caller's active SQLite connection or transaction.
pub fn record_audit(conn: &Connection, entry: AuditEntry<'_>) -> AppResult<String> {
    let id = new_id();
    let now = utc_now_iso();
    let before_json = entry.before.map(|v| v.to_string());
    let after_json = entry.after.map(|v| v.to_string());

    conn.execute(
        "INSERT INTO audit_logs (
            id, location_id, device_id, actor_user_id, manager_approval_id,
            action, entity_type, entity_id, before_json, after_json, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            id,
            entry.location_id,
            entry.device_id,
            entry.actor_user_id,
            entry.manager_approval_id,
            entry.action,
            entry.entity_type,
            entry.entity_id,
            before_json,
            after_json,
            now
        ],
    )?;

    Ok(id)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogFilter {
    pub location_id: Option<String>,
    pub action: Option<String>,
    pub entity_type: Option<String>,
    pub search: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogItem {
    pub id: String,
    pub location_id: Option<String>,
    pub location_name: Option<String>,
    pub device_id: String,
    pub actor_user_id: Option<String>,
    pub actor_username: Option<String>,
    pub actor_full_name: Option<String>,
    pub manager_approval_id: Option<String>,
    pub approved_by_username: Option<String>,
    pub approval_reason: Option<String>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: String,
    pub before_json: Option<String>,
    pub after_json: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogPage {
    pub items: Vec<AuditLogItem>,
    pub total: i64,
}

/// Queries audit logs with optional filtering and pagination.
pub fn query_audit_logs(conn: &Connection, filter: &AuditLogFilter) -> AppResult<AuditLogPage> {
    let limit = filter.limit.unwrap_or(50).clamp(1, 200);
    let offset = filter.offset.unwrap_or(0).max(0);

    let search_pattern = filter
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));

    let where_clause = "
        WHERE (?1 IS NULL OR a.location_id = ?1)
          AND (?2 IS NULL OR a.action = ?2)
          AND (?3 IS NULL OR a.entity_type = ?3)
          AND (?4 IS NULL OR (
                LOWER(a.action) LIKE ?4
             OR LOWER(a.entity_type) LIKE ?4
             OR LOWER(a.entity_id) LIKE ?4
             OR LOWER(COALESCE(u.username, '')) LIKE ?4
             OR LOWER(COALESCE(u.full_name, '')) LIKE ?4
          ))
    ";

    let count_sql = format!(
        "SELECT COUNT(*)
         FROM audit_logs a
         LEFT JOIN users u ON u.id = a.actor_user_id
         {where_clause}"
    );
    let total: i64 = conn.query_row(
        &count_sql,
        params![
            filter.location_id.as_deref(),
            filter.action.as_deref(),
            filter.entity_type.as_deref(),
            search_pattern.as_deref(),
        ],
        |r| r.get(0),
    )?;

    let list_sql = format!(
        "SELECT
            a.id, a.location_id, l.name, a.device_id, a.actor_user_id,
            u.username, u.full_name, a.manager_approval_id,
            mgr.username, ma.reason, a.action, a.entity_type,
            a.entity_id, a.before_json, a.after_json, a.created_at
         FROM audit_logs a
         LEFT JOIN locations l ON l.id = a.location_id
         LEFT JOIN users u ON u.id = a.actor_user_id
         LEFT JOIN manager_approvals ma ON ma.id = a.manager_approval_id
         LEFT JOIN users mgr ON mgr.id = ma.approved_by_user_id
         {where_clause}
         ORDER BY a.created_at DESC, a.id DESC
         LIMIT ?5 OFFSET ?6"
    );

    let mut stmt = conn.prepare(&list_sql)?;
    let rows = stmt.query_map(
        params![
            filter.location_id.as_deref(),
            filter.action.as_deref(),
            filter.entity_type.as_deref(),
            search_pattern.as_deref(),
            limit,
            offset,
        ],
        |row| {
            Ok(AuditLogItem {
                id: row.get(0)?,
                location_id: row.get(1)?,
                location_name: row.get(2)?,
                device_id: row.get(3)?,
                actor_user_id: row.get(4)?,
                actor_username: row.get(5)?,
                actor_full_name: row.get(6)?,
                manager_approval_id: row.get(7)?,
                approved_by_username: row.get(8)?,
                approval_reason: row.get(9)?,
                action: row.get(10)?,
                entity_type: row.get(11)?,
                entity_id: row.get(12)?,
                before_json: row.get(13)?,
                after_json: row.get(14)?,
                created_at: row.get(15)?,
            })
        },
    )?;

    let mut items = Vec::new();
    for item in rows {
        items.push(item?);
    }

    Ok(AuditLogPage { items, total })
}
