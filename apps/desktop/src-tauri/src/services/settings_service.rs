//! Per-location receipt settings (store header, footer, paper width). The wider system
//! settings screen arrives in Phase 5.

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as JsonValue};

use crate::audit::{record_audit, AuditEntry};
use crate::auth::{authenticate_session, require_permission};
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::services::common::{require_text, to_json};

const SETTING_KEY: &str = "receipt";

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptSettingsDto {
    pub store_name: String,
    pub address: String,
    pub phone: String,
    pub footer: String,
    /// 58 or 80 (millimetres of paper).
    pub paper_width_mm: i64,
    pub auto_print: bool,
}

/// Loads the saved receipt settings for a location, falling back to the location's own
/// name/address/phone when nothing has been saved yet.
pub fn load_receipt_settings(conn: &Connection, location_id: &str) -> AppResult<ReceiptSettingsDto> {
    let (loc_name, loc_address, loc_phone): (String, String, String) = conn
        .query_row(
            "SELECT name, address, phone FROM locations WHERE id = ?1",
            params![location_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("Location not found".into()))?;

    let stored: Option<String> = conn
        .query_row(
            "SELECT value_json FROM system_settings WHERE location_id = ?1 AND key = ?2",
            params![location_id, SETTING_KEY],
            |r| r.get(0),
        )
        .optional()?;
    let parsed: JsonValue = stored
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or(JsonValue::Null);

    let text = |field: &str, fallback: &str| -> String {
        parsed
            .get(field)
            .and_then(JsonValue::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| fallback.to_string())
    };
    let paper = parsed
        .get("paperWidthMm")
        .and_then(JsonValue::as_i64)
        .filter(|w| matches!(*w, 58 | 80))
        .unwrap_or(80);

    Ok(ReceiptSettingsDto {
        store_name: text("storeName", &loc_name),
        address: text("address", &loc_address),
        phone: text("phone", &loc_phone),
        footer: text("footer", "Thank you for shopping with us!"),
        paper_width_mm: paper,
        auto_print: parsed.get("autoPrint").and_then(JsonValue::as_bool).unwrap_or(false),
    })
}

pub fn get_receipt_settings(conn: &Connection, session_token: &str) -> AppResult<ReceiptSettingsDto> {
    let ctx = authenticate_session(conn, session_token)?;
    load_receipt_settings(conn, &ctx.location_id)
}

pub fn save_receipt_settings(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: ReceiptSettingsDto,
) -> AppResult<ReceiptSettingsDto> {
    let ctx = require_permission(conn, session_token, "settings.manage")?;
    let cleaned = ReceiptSettingsDto {
        store_name: require_text("Store name", &input.store_name, 1, 80)?,
        address: require_text("Address", &input.address, 0, 200)?,
        phone: require_text("Phone", &input.phone, 0, 40)?,
        footer: require_text("Footer message", &input.footer, 0, 200)?,
        paper_width_mm: input.paper_width_mm,
        auto_print: input.auto_print,
    };
    if !matches!(cleaned.paper_width_mm, 58 | 80) {
        return Err(AppError::Validation("Paper width must be 58 mm or 80 mm".into()));
    }

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let before = to_json(&load_receipt_settings(&tx, &ctx.location_id)?)?;
    let value = json!({
        "storeName": cleaned.store_name,
        "address": cleaned.address,
        "phone": cleaned.phone,
        "footer": cleaned.footer,
        "paperWidthMm": cleaned.paper_width_mm,
        "autoPrint": cleaned.auto_print,
    });
    tx.execute(
        "INSERT INTO system_settings (id, location_id, key, value_json, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(location_id, key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        params![new_id(), ctx.location_id, SETTING_KEY, value.to_string(), utc_now_iso()],
    )?;
    let after = to_json(&cleaned)?;
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "SETTINGS_RECEIPT_UPDATED",
            entity_type: "system_settings",
            entity_id: &ctx.location_id,
            before: Some(&before),
            after: Some(&after),
        },
    )?;
    tx.commit()?;
    Ok(cleaned)
}

const SYSTEM_KEY: &str = "system";

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SystemSettingsDto {
    pub business_name: String,
    pub central_server_url: String,
    pub sync_interval_seconds: i64,
    pub default_low_stock_threshold: i64,
    pub backup_directory: String,
}

pub fn load_system_settings(conn: &Connection) -> AppResult<SystemSettingsDto> {
    let stored: Option<String> = conn
        .query_row(
            "SELECT value_json FROM system_settings WHERE location_id IS NULL AND key = ?1",
            params![SYSTEM_KEY],
            |r| r.get(0),
        )
        .optional()?;
    let parsed: JsonValue = stored
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or(JsonValue::Null);
    let text = |field: &str, fallback: &str| -> String {
        parsed
            .get(field)
            .and_then(JsonValue::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| fallback.to_string())
    };
    Ok(SystemSettingsDto {
        business_name: text("businessName", "LeatherRobeInds"),
        central_server_url: text("centralServerUrl", "http://127.0.0.1:4000"),
        sync_interval_seconds: parsed
            .get("syncIntervalSeconds")
            .and_then(JsonValue::as_i64)
            .unwrap_or(60)
            .clamp(10, 3600),
        default_low_stock_threshold: parsed
            .get("defaultLowStockThreshold")
            .and_then(JsonValue::as_i64)
            .unwrap_or(3)
            .clamp(0, 1000),
        backup_directory: text("backupDirectory", ""),
    })
}

pub fn get_system_settings(conn: &Connection, session_token: &str) -> AppResult<SystemSettingsDto> {
    let _ = authenticate_session(conn, session_token)?;
    load_system_settings(conn)
}

pub fn save_system_settings(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: SystemSettingsDto,
) -> AppResult<SystemSettingsDto> {
    let ctx = require_permission(conn, session_token, "settings.manage")?;
    let cleaned = SystemSettingsDto {
        business_name: require_text("Business name", &input.business_name, 2, 100)?,
        central_server_url: require_text("Central server URL", &input.central_server_url, 0, 250)?,
        sync_interval_seconds: input.sync_interval_seconds.clamp(10, 3600),
        default_low_stock_threshold: input.default_low_stock_threshold.clamp(0, 1000),
        backup_directory: require_text("Backup directory", &input.backup_directory, 0, 300)?,
    };

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let before = to_json(&load_system_settings(&tx)?)?;
    let value = to_json(&cleaned)?;
    let updated = tx.execute(
        "UPDATE system_settings SET value_json = ?1, updated_at = ?2 WHERE location_id IS NULL AND key = ?3",
        params![value.to_string(), utc_now_iso(), SYSTEM_KEY],
    )?;
    if updated == 0 {
        tx.execute(
            "INSERT INTO system_settings (id, location_id, key, value_json, updated_at)
             VALUES (?1, NULL, ?2, ?3, ?4)",
            params![new_id(), SYSTEM_KEY, value.to_string(), utc_now_iso()],
        )?;
    }
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "SETTINGS_SYSTEM_UPDATED",
            entity_type: "system_settings",
            entity_id: "global",
            before: Some(&before),
            after: Some(&value),
        },
    )?;
    tx.commit()?;
    Ok(cleaned)
}
