//! Factory / warehouse / outlet management. New locations need no schema change.

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Deserialize;

use crate::audit::{record_audit, AuditEntry};
use crate::auth::require_permission;
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::services::auth_service::LocationDto;
use crate::services::common::{require_text, to_json};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveLocationInput {
    pub location_id: Option<String>,
    /// Required on create; immutable afterwards.
    pub code: Option<String>,
    pub name: String,
    /// Required on create; immutable afterwards.
    pub location_type: Option<String>,
    /// Required on create; immutable afterwards (used in document numbers).
    pub invoice_prefix: Option<String>,
    pub address: String,
    pub phone: String,
    pub is_active: bool,
}

pub(crate) fn fetch_location(conn: &Connection, location_id: &str) -> AppResult<LocationDto> {
    conn.query_row(
        "SELECT id, code, name, location_type, invoice_prefix, address, phone, is_active
         FROM locations WHERE id = ?1",
        params![location_id],
        |r| {
            Ok(LocationDto {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                location_type: r.get(3)?,
                invoice_prefix: r.get(4)?,
                address: r.get(5)?,
                phone: r.get(6)?,
                is_active: r.get::<_, i64>(7)? == 1,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Location not found".into()))
}

pub fn save_location(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: SaveLocationInput,
) -> AppResult<LocationDto> {
    let ctx = require_permission(conn, session_token, "locations.manage")?;
    let name = require_text("Location name", &input.name, 2, 100)?;
    let address = require_text("Address", &input.address, 0, 300)?;
    let phone = require_text("Phone", &input.phone, 0, 40)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let now = utc_now_iso();

    let (location_id, action, before) = match input.location_id.as_deref().filter(|s| !s.is_empty()) {
        None => {
            let code = input.code.as_deref().unwrap_or("").trim().to_uppercase();
            if !(2..=12).contains(&code.len())
                || !code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
            {
                return Err(AppError::Validation(
                    "Location code must be 2 to 12 letters, digits, or '-' (e.g. OUT-02)".into(),
                ));
            }
            let prefix = input.invoice_prefix.as_deref().unwrap_or("").trim().to_uppercase();
            if !(2..=8).contains(&prefix.len())
                || !prefix.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            {
                return Err(AppError::Validation(
                    "Document prefix must be 2 to 8 letters or digits (e.g. OUT2)".into(),
                ));
            }
            let location_type = input.location_type.as_deref().unwrap_or("").trim().to_uppercase();
            if !matches!(location_type.as_str(), "FACTORY" | "WAREHOUSE" | "OUTLET") {
                return Err(AppError::Validation(
                    "Location type must be FACTORY, WAREHOUSE, or OUTLET".into(),
                ));
            }
            let code_taken: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM locations WHERE UPPER(code) = ?1)",
                params![code],
                |r| r.get(0),
            )?;
            if code_taken {
                return Err(AppError::Conflict(format!("Location code '{code}' already exists")));
            }
            let prefix_taken: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM locations WHERE UPPER(invoice_prefix) = ?1)",
                params![prefix],
                |r| r.get(0),
            )?;
            if prefix_taken {
                return Err(AppError::Conflict(format!("Document prefix '{prefix}' is already used")));
            }

            let id = new_id();
            let parent_warehouse_id: Option<String> = if location_type == "OUTLET" {
                tx.query_row(
                    "SELECT id FROM locations WHERE location_type = 'FACTORY' AND is_active = 1 ORDER BY created_at LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .optional()?
            } else {
                None
            };
            tx.execute(
                "INSERT INTO locations (id, code, name, location_type, invoice_prefix, address, phone, is_active, parent_warehouse_id, created_at, updated_at, version)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?9, ?9, 1)",
                params![id, code, name, location_type, prefix, address, phone, parent_warehouse_id, now],
            )?;
            if location_type == "OUTLET" {
                // Any existing Industry (FACTORY) products are queued as PENDING verification for this new outlet.
                tx.execute(
                    "INSERT OR IGNORE INTO product_verifications (product_id, location_id, status, comment, updated_at)
                     SELECT p.id, ?1, 'PENDING', '', ?2
                     FROM products p
                     JOIN locations l ON l.id = p.origin_location_id
                     WHERE l.location_type = 'FACTORY'",
                    params![id, now],
                )?;
            }
            // All active administrators and the creator get access to the new location.
            tx.execute(
                "INSERT OR IGNORE INTO user_locations (user_id, location_id)
                 SELECT u.id, ?1 FROM users u JOIN roles r ON r.id = u.role_id
                 WHERE r.name = 'ADMIN' AND u.is_active = 1",
                params![id],
            )?;
            tx.execute(
                "INSERT OR IGNORE INTO user_locations (user_id, location_id) VALUES (?1, ?2)",
                params![ctx.user_id, id],
            )?;
            (id, "LOCATION_CREATED", None)
        }
        Some(lid) => {
            let before = fetch_location(&tx, lid)?;
            if before.is_active && !input.is_active {
                if lid == ctx.location_id {
                    return Err(AppError::Validation(
                        "You cannot deactivate the location you are signed in to".into(),
                    ));
                }
                let stock_units: i64 = tx.query_row(
                    "SELECT COALESCE(SUM(ABS(on_hand_qty) + in_transit_qty), 0)
                     FROM inventory_balances WHERE location_id = ?1",
                    params![lid],
                    |r| r.get(0),
                )?;
                if stock_units != 0 {
                    return Err(AppError::Validation(format!(
                        "{} still holds stock ({stock_units} units on hand or in transit). Transfer or adjust it to zero first.",
                        before.code
                    )));
                }
                let open_transfers: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM stock_transfers
                                   WHERE status IN ('DRAFT', 'APPROVED', 'DISPATCHED')
                                     AND (from_location_id = ?1 OR to_location_id = ?1))",
                    params![lid],
                    |r| r.get(0),
                )?;
                if open_transfers {
                    return Err(AppError::Validation(format!(
                        "{} has open stock transfers. Complete or cancel them first.",
                        before.code
                    )));
                }
                tx.execute(
                    "UPDATE sessions SET revoked_at = ?1 WHERE location_id = ?2 AND revoked_at IS NULL",
                    params![now, lid],
                )?;
            }
            tx.execute(
                "UPDATE locations SET name = ?1, address = ?2, phone = ?3, is_active = ?4,
                        updated_at = ?5, version = version + 1
                 WHERE id = ?6",
                params![name, address, phone, input.is_active as i64, now, lid],
            )?;
            (lid.to_string(), "LOCATION_UPDATED", Some(to_json(&before)?))
        }
    };

    let after = fetch_location(&tx, &location_id)?;
    let after_json = to_json(&after)?;
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action,
            entity_type: "location",
            entity_id: &location_id,
            before: before.as_ref(),
            after: Some(&after_json),
        },
    )?;
    tx.commit()?;
    Ok(after)
}
