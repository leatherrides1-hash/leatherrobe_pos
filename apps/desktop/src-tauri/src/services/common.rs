//! Shared validation, numbering, search, and manager-approval helpers used by every service.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value as JsonValue;

use crate::auth::AuthContext;
use crate::error::{is_constraint_violation, AppError, AppResult};
use crate::ids::{utc_iso_minutes_ago, utc_now_iso};

/// A manager approval must be used within this many minutes of being granted.
pub const APPROVAL_VALIDITY_MINUTES: i64 = 15;
/// Upper bound for any single money value: Rs. 1,000,000,000.00 (prevents overflow in totals).
pub const MAX_MONEY_PAISA: i64 = 100_000_000_000;
/// Upper bound for any single quantity value.
pub const MAX_QTY: i64 = 1_000_000;
/// Maximum number of lines on one adjustment or transfer document.
pub const MAX_DOC_LINES: usize = 500;

/// SQL fragment matching one search term against product name, SKU, category, size, colour
/// and material. Requires aliases `p` (products), `v` (product_variants), `c` (categories).
pub const VARIANT_SEARCH_SQL: &str = "(p.name LIKE ? ESCAPE '\\' OR v.sku LIKE ? ESCAPE '\\' OR c.name LIKE ? ESCAPE '\\' OR v.size LIKE ? ESCAPE '\\' OR v.colour LIKE ? ESCAPE '\\' OR p.material LIKE ? ESCAPE '\\')";
pub const VARIANT_SEARCH_PARAMS: usize = 6;

pub fn has_perm(ctx: &AuthContext, code: &str) -> bool {
    ctx.permissions.iter().any(|p| p == code)
}

/// Trims `value` and validates its length in characters.
pub fn require_text(field: &str, value: &str, min: usize, max: usize) -> AppResult<String> {
    let v = value.trim().to_string();
    let len = v.chars().count();
    if len < min {
        return Err(AppError::Validation(if min == 1 {
            format!("{field} is required")
        } else {
            format!("{field} must be at least {min} characters")
        }));
    }
    if len > max {
        return Err(AppError::Validation(format!(
            "{field} must be at most {max} characters"
        )));
    }
    Ok(v)
}

pub fn check_money(field: &str, value: i64) -> AppResult<()> {
    if !(0..=MAX_MONEY_PAISA).contains(&value) {
        return Err(AppError::Validation(format!(
            "{field} must be between Rs. 0 and Rs. 1,000,000,000"
        )));
    }
    Ok(())
}

pub fn check_qty(field: &str, value: i64, min: i64) -> AppResult<()> {
    if value < min || value > MAX_QTY {
        return Err(AppError::Validation(format!(
            "{field} must be between {min} and {MAX_QTY}"
        )));
    }
    Ok(())
}

pub fn to_json<T: Serialize>(value: &T) -> AppResult<JsonValue> {
    serde_json::to_value(value).map_err(|e| AppError::Internal(format!("JSON encode failed: {e}")))
}

pub fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// Splits free-text search into up to 6 `%term%` LIKE patterns (each term must match).
pub fn like_terms(search: Option<&str>) -> Vec<String> {
    search
        .map(|s| {
            s.split_whitespace()
                .take(6)
                .map(|t| format!("%{}%", escape_like(t)))
                .collect()
        })
        .unwrap_or_default()
}

pub fn page_bounds(limit: Option<i64>, offset: Option<i64>, default: i64, max: i64) -> (i64, i64) {
    (
        limit.unwrap_or(default).clamp(1, max),
        offset.unwrap_or(0).max(0),
    )
}

/// Allocates the next per-location document number, e.g. `TRF-FAC1-000001`.
/// Must be called inside the same transaction that inserts the document.
pub fn next_document_no(conn: &Connection, location_id: &str, doc_type: &str) -> AppResult<String> {
    let prefix: String = conn
        .query_row(
            "SELECT invoice_prefix FROM locations WHERE id = ?1",
            params![location_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("Location not found".into()))?;

    conn.execute(
        "INSERT INTO document_sequences (location_id, doc_type, last_seq) VALUES (?1, ?2, 1)
         ON CONFLICT(location_id, doc_type) DO UPDATE SET last_seq = last_seq + 1",
        params![location_id, doc_type],
    )?;
    let seq: i64 = conn.query_row(
        "SELECT last_seq FROM document_sequences WHERE location_id = ?1 AND doc_type = ?2",
        params![location_id, doc_type],
        |r| r.get(0),
    )?;
    Ok(format!("{doc_type}-{prefix}-{seq:06}"))
}

/// Enforces manager approval for a restricted action.
///
/// * If the acting user holds `auth.manager_approve`, their own authority suffices.
/// * Otherwise `approval_id` must reference a `manager_approvals` row that was granted to this
///   user, at this location, for this exact `action_type`, within the validity window, and
///   that has never been used before. The approval is consumed atomically with the caller's
///   transaction so it cannot authorise a second action.
pub fn authorize_restricted_action(
    conn: &Connection,
    ctx: &AuthContext,
    approval_id: Option<&str>,
    action_type: &str,
    entity_type: &str,
    entity_id: &str,
) -> AppResult<Option<String>> {
    let approval_id = approval_id.map(str::trim).filter(|s| !s.is_empty());

    let Some(id) = approval_id else {
        if has_perm(ctx, "auth.manager_approve") {
            return Ok(None);
        }
        return Err(AppError::ManagerApprovalFailed(format!(
            "Manager approval is required for {action_type}"
        )));
    };

    let row = conn
        .query_row(
            "SELECT location_id, action_type, requested_by_user_id, approved_at
             FROM manager_approvals WHERE id = ?1",
            params![id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            },
        )
        .optional()?;

    let Some((location_id, approved_action, requested_by, approved_at)) = row else {
        return Err(AppError::ManagerApprovalFailed("Manager approval not found".into()));
    };
    if location_id != ctx.location_id {
        return Err(AppError::ManagerApprovalFailed(
            "Approval was granted for a different location".into(),
        ));
    }
    if approved_action != action_type {
        return Err(AppError::ManagerApprovalFailed(format!(
            "Approval was granted for {approved_action}, not {action_type}"
        )));
    }
    if requested_by != ctx.user_id {
        return Err(AppError::ManagerApprovalFailed(
            "Approval was requested by a different user".into(),
        ));
    }
    if approved_at < utc_iso_minutes_ago(APPROVAL_VALIDITY_MINUTES) {
        return Err(AppError::ManagerApprovalFailed(
            "Approval has expired; please request a new manager approval".into(),
        ));
    }

    match conn.execute(
        "INSERT INTO manager_approval_consumptions (approval_id, entity_type, entity_id, consumed_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![id, entity_type, entity_id, utc_now_iso()],
    ) {
        Ok(_) => Ok(Some(id.to_string())),
        Err(e) if is_constraint_violation(&e) => Err(AppError::ManagerApprovalFailed(
            "This manager approval has already been used".into(),
        )),
        Err(e) => Err(e.into()),
    }
}
