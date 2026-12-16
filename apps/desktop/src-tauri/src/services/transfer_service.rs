//! Stock transfers between locations:
//! DRAFT → APPROVED → DISPATCHED (stock in transit) → RECEIVED, or CANCELLED before dispatch.
//!
//! * Dispatch is performed from a session signed in at the source location; it removes stock
//!   from the source and records it as in transit at the destination.
//! * Receiving is performed from a session at the destination; received units move from
//!   in-transit to on-hand. Any shortage needs a note and manager approval, and is written off
//!   with a TRANSFER_SHORTAGE movement so the ledger always balances.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, params_from_iter, types::Value, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as JsonValue};

use crate::audit::{record_audit, AuditEntry};
use crate::auth::{authenticate_session, require_permission, AuthContext};
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::services::common::{
    authorize_restricted_action, check_qty, escape_like, has_perm, next_document_no, page_bounds,
    require_text, MAX_DOC_LINES,
};
use crate::services::inventory_service::{apply_movement, movement_types, MovementInput, StockBucket};

const REF_TYPE: &str = "STOCK_TRANSFER";

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TransferItemInput {
    pub variant_id: String,
    pub qty: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTransferInput {
    pub from_location_id: String,
    pub to_location_id: String,
    pub notes: String,
    pub items: Vec<TransferItemInput>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTransferDraftInput {
    pub transfer_id: String,
    pub notes: String,
    pub items: Vec<TransferItemInput>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferNoteInput {
    pub transfer_id: String,
    pub notes: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchItemInput {
    pub item_id: String,
    pub dispatched_qty: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchTransferInput {
    pub transfer_id: String,
    pub notes: String,
    pub items: Vec<DispatchItemInput>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveItemInput {
    pub item_id: String,
    pub received_qty: i64,
    pub discrepancy_note: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveTransferInput {
    pub transfer_id: String,
    pub notes: String,
    pub delivery_comment: Option<String>,
    pub items: Vec<ReceiveItemInput>,
    pub manager_approval_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelTransferInput {
    pub transfer_id: String,
    pub reason: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TransferListFilter {
    pub status: Option<String>,
    pub location_id: Option<String>,
    pub search: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TransferSummaryDto {
    pub id: String,
    pub transfer_no: String,
    pub from_location_id: String,
    pub from_location_code: String,
    pub from_location_name: String,
    pub to_location_id: String,
    pub to_location_code: String,
    pub to_location_name: String,
    pub status: String,
    pub notes: String,
    pub delivery_comment: String,
    pub item_count: i64,
    pub total_requested: i64,
    pub total_dispatched: i64,
    pub total_received: i64,
    pub created_by_name: String,
    pub created_at: String,
    pub dispatched_at: Option<String>,
    pub received_at: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferItemDto {
    pub id: String,
    pub variant_id: String,
    pub sku: String,
    pub product_name: String,
    pub size: String,
    pub colour: String,
    pub requested_qty: i64,
    pub dispatched_qty: i64,
    pub received_qty: i64,
    pub unit_cost_paisa: Option<i64>,
    pub discrepancy_note: String,
    pub source_on_hand: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferEventDto {
    pub id: String,
    pub event_type: String,
    pub actor_name: String,
    pub location_code: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferDetailDto {
    pub summary: TransferSummaryDto,
    pub created_by: String,
    pub approved_by_name: Option<String>,
    pub approved_at: Option<String>,
    pub dispatched_by_name: Option<String>,
    pub received_by_name: Option<String>,
    pub cancelled_by_name: Option<String>,
    pub cancelled_at: Option<String>,
    pub cancel_reason: Option<String>,
    pub items: Vec<TransferItemDto>,
    pub events: Vec<TransferEventDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferPage {
    pub items: Vec<TransferSummaryDto>,
    pub total: i64,
}

struct Header {
    transfer_no: String,
    from_location_id: String,
    to_location_id: String,
    status: String,
    created_by: String,
}

struct ItemRow {
    id: String,
    variant_id: String,
    sku: String,
    requested_qty: i64,
    dispatched_qty: i64,
    unit_cost_paisa: i64,
}

fn load_header(conn: &Connection, transfer_id: &str) -> AppResult<Header> {
    conn.query_row(
        "SELECT transfer_no, from_location_id, to_location_id, status, created_by
         FROM stock_transfers WHERE id = ?1",
        params![transfer_id],
        |r| {
            Ok(Header {
                transfer_no: r.get(0)?,
                from_location_id: r.get(1)?,
                to_location_id: r.get(2)?,
                status: r.get(3)?,
                created_by: r.get(4)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Stock transfer not found".into()))
}

fn load_items(conn: &Connection, transfer_id: &str) -> AppResult<Vec<ItemRow>> {
    let mut stmt = conn.prepare(
        "SELECT i.id, i.variant_id, v.sku, i.requested_qty, i.dispatched_qty, i.unit_cost_paisa
         FROM stock_transfer_items i JOIN product_variants v ON v.id = i.variant_id
         WHERE i.transfer_id = ?1
         ORDER BY v.sku",
    )?;
    let rows = stmt.query_map(params![transfer_id], |r| {
        Ok(ItemRow {
            id: r.get(0)?,
            variant_id: r.get(1)?,
            sku: r.get(2)?,
            requested_qty: r.get(3)?,
            dispatched_qty: r.get(4)?,
            unit_cost_paisa: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn require_status(header: &Header, expected: &[&str], action: &str) -> AppResult<()> {
    if !expected.contains(&header.status.as_str()) {
        return Err(AppError::Validation(format!(
            "Cannot {action} transfer {} because it is {}",
            header.transfer_no, header.status
        )));
    }
    Ok(())
}

fn location_code(conn: &Connection, location_id: &str) -> AppResult<String> {
    Ok(conn
        .query_row("SELECT code FROM locations WHERE id = ?1", params![location_id], |r| r.get(0))
        .optional()?
        .unwrap_or_else(|| location_id.to_string()))
}

fn validate_items(items: &[TransferItemInput]) -> AppResult<()> {
    if items.is_empty() {
        return Err(AppError::Validation("Add at least one SKU to the transfer".into()));
    }
    if items.len() > MAX_DOC_LINES {
        return Err(AppError::Validation(format!(
            "A transfer can have at most {MAX_DOC_LINES} lines"
        )));
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for item in items {
        if !seen.insert(item.variant_id.as_str()) {
            return Err(AppError::Validation("Each SKU may appear only once per transfer".into()));
        }
        check_qty("Transfer quantity", item.qty, 1)?;
    }
    Ok(())
}

fn insert_items(conn: &Connection, transfer_id: &str, items: &[TransferItemInput]) -> AppResult<()> {
    for item in items {
        let active: Option<i64> = conn
            .query_row(
                "SELECT (v.is_active = 1 AND p.is_active = 1)
                 FROM product_variants v JOIN products p ON p.id = v.product_id WHERE v.id = ?1",
                params![item.variant_id],
                |r| r.get(0),
            )
            .optional()?;
        match active {
            None => return Err(AppError::NotFound(format!("SKU {} not found", item.variant_id))),
            Some(0) => {
                return Err(AppError::Validation(
                    "Inactive SKUs cannot be added to a transfer".into(),
                ))
            }
            Some(_) => {}
        }
        conn.execute(
            "INSERT INTO stock_transfer_items (id, transfer_id, variant_id, requested_qty)
             VALUES (?1, ?2, ?3, ?4)",
            params![new_id(), transfer_id, item.variant_id, item.qty],
        )?;
    }
    Ok(())
}

fn record_event(
    conn: &Connection,
    transfer_id: &str,
    event_type: &str,
    ctx: &AuthContext,
    device_id: &str,
    notes: &str,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO stock_transfer_events (id, transfer_id, event_type, actor_user_id, location_id, device_id, notes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![new_id(), transfer_id, event_type, ctx.user_id, ctx.location_id, device_id, notes, utc_now_iso()],
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn audit_transfer(
    conn: &Connection,
    ctx: &AuthContext,
    device_id: &str,
    approval_id: Option<&str>,
    action: &str,
    transfer_id: &str,
    before: Option<&JsonValue>,
    after: &JsonValue,
) -> AppResult<()> {
    record_audit(
        conn,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: approval_id,
            action,
            entity_type: "stock_transfer",
            entity_id: transfer_id,
            before,
            after: Some(after),
        },
    )?;
    Ok(())
}

fn items_json(items: &[TransferItemInput]) -> JsonValue {
    JsonValue::Array(
        items
            .iter()
            .map(|i| json!({ "variantId": i.variant_id, "qty": i.qty }))
            .collect(),
    )
}

// ---------------------------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------------------------

const SUMMARY_SELECT: &str = "SELECT t.id, t.transfer_no, t.from_location_id, lf.code, lf.name,
        t.to_location_id, lt.code, lt.name, t.status, t.notes,
        (SELECT COUNT(*) FROM stock_transfer_items i WHERE i.transfer_id = t.id),
        (SELECT COALESCE(SUM(i.requested_qty), 0) FROM stock_transfer_items i WHERE i.transfer_id = t.id),
        (SELECT COALESCE(SUM(i.dispatched_qty), 0) FROM stock_transfer_items i WHERE i.transfer_id = t.id),
        (SELECT COALESCE(SUM(i.received_qty), 0) FROM stock_transfer_items i WHERE i.transfer_id = t.id),
        u.full_name, t.created_at, t.dispatched_at, t.received_at, t.delivery_comment
     FROM stock_transfers t
     JOIN locations lf ON lf.id = t.from_location_id
     JOIN locations lt ON lt.id = t.to_location_id
     JOIN users u ON u.id = t.created_by";

fn map_summary(r: &rusqlite::Row<'_>) -> rusqlite::Result<TransferSummaryDto> {
    Ok(TransferSummaryDto {
        id: r.get(0)?,
        transfer_no: r.get(1)?,
        from_location_id: r.get(2)?,
        from_location_code: r.get(3)?,
        from_location_name: r.get(4)?,
        to_location_id: r.get(5)?,
        to_location_code: r.get(6)?,
        to_location_name: r.get(7)?,
        status: r.get(8)?,
        notes: r.get(9)?,
        delivery_comment: r.get(18)?,
        item_count: r.get(10)?,
        total_requested: r.get(11)?,
        total_dispatched: r.get(12)?,
        total_received: r.get(13)?,
        created_by_name: r.get(14)?,
        created_at: r.get(15)?,
        dispatched_at: r.get(16)?,
        received_at: r.get(17)?,
    })
}

pub fn list_transfers(conn: &Connection, session_token: &str, filter: TransferListFilter) -> AppResult<TransferPage> {
    require_permission(conn, session_token, "transfers.view")?;
    let (limit, offset) = page_bounds(filter.limit, filter.offset, 50, 200);

    let mut where_sql = String::from(" WHERE 1 = 1");
    let mut values: Vec<Value> = Vec::new();
    if let Some(status) = filter.status.as_deref().filter(|s| !s.is_empty()) {
        where_sql.push_str(" AND t.status = ?");
        values.push(Value::Text(status.to_uppercase()));
    }
    if let Some(loc) = filter.location_id.as_deref().filter(|s| !s.is_empty()) {
        where_sql.push_str(" AND (t.from_location_id = ? OR t.to_location_id = ?)");
        values.push(Value::Text(loc.to_string()));
        values.push(Value::Text(loc.to_string()));
    }
    if let Some(search) = filter.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        where_sql.push_str(" AND (t.transfer_no LIKE ? ESCAPE '\\' OR t.notes LIKE ? ESCAPE '\\')");
        let pattern = format!("%{}%", escape_like(search));
        values.push(Value::Text(pattern.clone()));
        values.push(Value::Text(pattern));
    }

    let total: i64 = conn.query_row(
        &format!("SELECT COUNT(*) FROM stock_transfers t {where_sql}"),
        params_from_iter(values.iter()),
        |r| r.get(0),
    )?;
    let mut list_values = values.clone();
    list_values.push(Value::Integer(limit));
    list_values.push(Value::Integer(offset));
    let mut stmt = conn.prepare(&format!(
        "{SUMMARY_SELECT} {where_sql} ORDER BY t.created_at DESC, t.id DESC LIMIT ? OFFSET ?"
    ))?;
    let rows = stmt.query_map(params_from_iter(list_values.iter()), map_summary)?;
    Ok(TransferPage {
        items: rows.collect::<Result<Vec<_>, _>>()?,
        total,
    })
}

pub(crate) fn fetch_transfer_detail(conn: &Connection, transfer_id: &str, show_cost: bool) -> AppResult<TransferDetailDto> {
    let summary = conn
        .query_row(&format!("{SUMMARY_SELECT} WHERE t.id = ?1"), params![transfer_id], map_summary)
        .optional()?
        .ok_or_else(|| AppError::NotFound("Stock transfer not found".into()))?;

    #[allow(clippy::type_complexity)]
    let (created_by, approved_by_name, approved_at, dispatched_by_name, received_by_name, cancelled_by_name, cancelled_at, cancel_reason): (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    ) = conn.query_row(
        "SELECT t.created_by, ua.full_name, t.approved_at, ud.full_name, ur.full_name, uc.full_name,
                t.cancelled_at, t.cancel_reason
         FROM stock_transfers t
         LEFT JOIN users ua ON ua.id = t.approved_by
         LEFT JOIN users ud ON ud.id = t.dispatched_by
         LEFT JOIN users ur ON ur.id = t.received_by
         LEFT JOIN users uc ON uc.id = t.cancelled_by
         WHERE t.id = ?1",
        params![transfer_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
    )?;

    let mut item_stmt = conn.prepare(
        "SELECT i.id, i.variant_id, v.sku, p.name, v.size, v.colour, i.requested_qty, i.dispatched_qty,
                i.received_qty, i.unit_cost_paisa, i.discrepancy_note, COALESCE(b.on_hand_qty, 0)
         FROM stock_transfer_items i
         JOIN product_variants v ON v.id = i.variant_id
         JOIN products p ON p.id = v.product_id
         JOIN stock_transfers t ON t.id = i.transfer_id
         LEFT JOIN inventory_balances b ON b.variant_id = i.variant_id AND b.location_id = t.from_location_id
         WHERE i.transfer_id = ?1
         ORDER BY v.sku",
    )?;
    let items = item_stmt
        .query_map(params![transfer_id], |r| {
            Ok(TransferItemDto {
                id: r.get(0)?,
                variant_id: r.get(1)?,
                sku: r.get(2)?,
                product_name: r.get(3)?,
                size: r.get(4)?,
                colour: r.get(5)?,
                requested_qty: r.get(6)?,
                dispatched_qty: r.get(7)?,
                received_qty: r.get(8)?,
                unit_cost_paisa: if show_cost { Some(r.get(9)?) } else { None },
                discrepancy_note: r.get(10)?,
                source_on_hand: r.get(11)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut event_stmt = conn.prepare(
        "SELECT e.id, e.event_type, u.full_name, l.code, e.notes, e.created_at
         FROM stock_transfer_events e
         JOIN users u ON u.id = e.actor_user_id
         JOIN locations l ON l.id = e.location_id
         WHERE e.transfer_id = ?1
         ORDER BY e.created_at, e.id",
    )?;
    let events = event_stmt
        .query_map(params![transfer_id], |r| {
            Ok(TransferEventDto {
                id: r.get(0)?,
                event_type: r.get(1)?,
                actor_name: r.get(2)?,
                location_code: r.get(3)?,
                notes: r.get(4)?,
                created_at: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(TransferDetailDto {
        summary,
        created_by,
        approved_by_name,
        approved_at,
        dispatched_by_name,
        received_by_name,
        cancelled_by_name,
        cancelled_at,
        cancel_reason,
        items,
        events,
    })
}

pub fn get_transfer(conn: &Connection, session_token: &str, transfer_id: &str) -> AppResult<TransferDetailDto> {
    let ctx = require_permission(conn, session_token, "transfers.view")?;
    fetch_transfer_detail(conn, transfer_id, has_perm(&ctx, "catalog.view_cost"))
}

// ---------------------------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------------------------

pub fn create_transfer(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: CreateTransferInput,
) -> AppResult<TransferDetailDto> {
    let ctx = require_permission(conn, session_token, "transfers.create")?;
    let notes = require_text("Notes", &input.notes, 0, 500)?;
    validate_items(&input.items)?;
    if input.from_location_id == input.to_location_id {
        return Err(AppError::Validation("Source and destination must be different locations".into()));
    }

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for (label, loc) in [("Source", &input.from_location_id), ("Destination", &input.to_location_id)] {
        let active: Option<i64> = tx
            .query_row("SELECT is_active FROM locations WHERE id = ?1", params![loc], |r| r.get(0))
            .optional()?;
        match active {
            None => return Err(AppError::NotFound(format!("{label} location not found"))),
            Some(0) => return Err(AppError::Validation(format!("{label} location is inactive"))),
            Some(_) => {}
        }
    }
    let assigned: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM user_locations WHERE user_id = ?1 AND location_id IN (?2, ?3))",
        params![ctx.user_id, input.from_location_id, input.to_location_id],
        |r| r.get(0),
    )?;
    if !assigned {
        return Err(AppError::Forbidden("transfers.create (not assigned to source or destination)".into()));
    }

    let transfer_id = new_id();
    let transfer_no = next_document_no(&tx, &ctx.location_id, "TRF")?;
    let now = utc_now_iso();
    tx.execute(
        "INSERT INTO stock_transfers (id, transfer_no, from_location_id, to_location_id, status, notes, created_by, created_at, updated_at, version)
         VALUES (?1, ?2, ?3, ?4, 'DRAFT', ?5, ?6, ?7, ?7, 1)",
        params![transfer_id, transfer_no, input.from_location_id, input.to_location_id, notes, ctx.user_id, now],
    )?;
    insert_items(&tx, &transfer_id, &input.items)?;
    record_event(&tx, &transfer_id, "CREATED", &ctx, device_id, &notes)?;
    let after = json!({
        "transferNo": transfer_no,
        "fromLocationId": input.from_location_id,
        "toLocationId": input.to_location_id,
        "status": "DRAFT",
        "notes": notes,
        "items": items_json(&input.items),
    });
    audit_transfer(&tx, &ctx, device_id, None, "TRANSFER_CREATED", &transfer_id, None, &after)?;
    tx.commit()?;

    fetch_transfer_detail(conn, &transfer_id, has_perm(&ctx, "catalog.view_cost"))
}

pub fn update_transfer_draft(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: UpdateTransferDraftInput,
) -> AppResult<TransferDetailDto> {
    let ctx = require_permission(conn, session_token, "transfers.create")?;
    let notes = require_text("Notes", &input.notes, 0, 500)?;
    validate_items(&input.items)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let header = load_header(&tx, &input.transfer_id)?;
    require_status(&header, &["DRAFT"], "edit")?;
    if header.created_by != ctx.user_id && !has_perm(&ctx, "transfers.approve") {
        return Err(AppError::Forbidden("transfers.approve (only the creator or an approver can edit a draft)".into()));
    }

    let before_items: Vec<JsonValue> = load_items(&tx, &input.transfer_id)?
        .iter()
        .map(|i| json!({ "variantId": i.variant_id, "sku": i.sku, "qty": i.requested_qty }))
        .collect();
    tx.execute("DELETE FROM stock_transfer_items WHERE transfer_id = ?1", params![input.transfer_id])?;
    insert_items(&tx, &input.transfer_id, &input.items)?;
    tx.execute(
        "UPDATE stock_transfers SET notes = ?1, updated_at = ?2, version = version + 1 WHERE id = ?3",
        params![notes, utc_now_iso(), input.transfer_id],
    )?;
    record_event(&tx, &input.transfer_id, "UPDATED", &ctx, device_id, &notes)?;
    let before = json!({ "items": before_items });
    let after = json!({ "notes": notes, "items": items_json(&input.items) });
    audit_transfer(&tx, &ctx, device_id, None, "TRANSFER_UPDATED", &input.transfer_id, Some(&before), &after)?;
    tx.commit()?;

    fetch_transfer_detail(conn, &input.transfer_id, has_perm(&ctx, "catalog.view_cost"))
}

pub fn approve_transfer(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: TransferNoteInput,
) -> AppResult<TransferDetailDto> {
    let ctx = require_permission(conn, session_token, "transfers.approve")?;
    let notes = require_text("Notes", &input.notes, 0, 500)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let header = load_header(&tx, &input.transfer_id)?;
    require_status(&header, &["DRAFT"], "approve")?;
    if load_items(&tx, &input.transfer_id)?.is_empty() {
        return Err(AppError::Validation("Cannot approve a transfer with no items".into()));
    }
    let now = utc_now_iso();
    tx.execute(
        "UPDATE stock_transfers SET status = 'APPROVED', approved_by = ?1, approved_at = ?2, updated_at = ?2, version = version + 1
         WHERE id = ?3",
        params![ctx.user_id, now, input.transfer_id],
    )?;
    record_event(&tx, &input.transfer_id, "APPROVED", &ctx, device_id, &notes)?;
    audit_transfer(
        &tx,
        &ctx,
        device_id,
        None,
        "TRANSFER_APPROVED",
        &input.transfer_id,
        Some(&json!({ "status": "DRAFT" })),
        &json!({ "status": "APPROVED", "notes": notes }),
    )?;
    tx.commit()?;

    fetch_transfer_detail(conn, &input.transfer_id, has_perm(&ctx, "catalog.view_cost"))
}

pub fn dispatch_transfer(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: DispatchTransferInput,
) -> AppResult<TransferDetailDto> {
    let ctx = require_permission(conn, session_token, "transfers.dispatch")?;
    let notes = require_text("Notes", &input.notes, 0, 500)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let header = load_header(&tx, &input.transfer_id)?;
    require_status(&header, &["APPROVED"], "dispatch")?;
    if ctx.location_id != header.from_location_id {
        return Err(AppError::Validation(format!(
            "Dispatch must be performed while signed in at the source location ({})",
            location_code(&tx, &header.from_location_id)?
        )));
    }

    let items = load_items(&tx, &input.transfer_id)?;
    let mut qty_by_item: HashMap<&str, i64> = HashMap::new();
    for line in &input.items {
        if qty_by_item.insert(line.item_id.as_str(), line.dispatched_qty).is_some() {
            return Err(AppError::Validation("Each transfer line may be dispatched only once".into()));
        }
    }
    for line in &input.items {
        if !items.iter().any(|i| i.id == line.item_id) {
            return Err(AppError::Validation("Dispatch line does not belong to this transfer".into()));
        }
    }

    let mut total = 0i64;
    let mut audit_lines = Vec::new();
    for item in &items {
        let qty = *qty_by_item.get(item.id.as_str()).ok_or_else(|| {
            AppError::Validation(format!("Dispatch quantity missing for SKU {}", item.sku))
        })?;
        if qty < 0 || qty > item.requested_qty {
            return Err(AppError::Validation(format!(
                "Dispatch quantity for SKU {} must be between 0 and {}",
                item.sku, item.requested_qty
            )));
        }
        total += qty;
        let unit_cost: i64 = tx.query_row(
            "SELECT cost_price_paisa FROM product_variants WHERE id = ?1",
            params![item.variant_id],
            |r| r.get(0),
        )?;
        if qty > 0 {
            apply_movement(
                &tx,
                &MovementInput {
                    location_id: &header.from_location_id,
                    variant_id: &item.variant_id,
                    bucket: StockBucket::OnHand,
                    movement_type: movement_types::TRANSFER_OUT,
                    qty_delta: -qty,
                    unit_cost_paisa: unit_cost,
                    reference_type: REF_TYPE,
                    reference_id: &input.transfer_id,
                    reference_no: &header.transfer_no,
                    notes: &notes,
                    created_by: &ctx.user_id,
                    device_id,
                    allow_negative: false,
                },
            )?;
            apply_movement(
                &tx,
                &MovementInput {
                    location_id: &header.to_location_id,
                    variant_id: &item.variant_id,
                    bucket: StockBucket::InTransit,
                    movement_type: movement_types::TRANSFER_IN_TRANSIT,
                    qty_delta: qty,
                    unit_cost_paisa: unit_cost,
                    reference_type: REF_TYPE,
                    reference_id: &input.transfer_id,
                    reference_no: &header.transfer_no,
                    notes: &notes,
                    created_by: &ctx.user_id,
                    device_id,
                    allow_negative: false,
                },
            )?;
        }
        tx.execute(
            "UPDATE stock_transfer_items SET dispatched_qty = ?1, unit_cost_paisa = ?2 WHERE id = ?3",
            params![qty, unit_cost, item.id],
        )?;
        audit_lines.push(json!({ "sku": item.sku, "requested": item.requested_qty, "dispatched": qty }));
    }
    if total == 0 {
        return Err(AppError::Validation("Dispatch at least one unit".into()));
    }

    let now = utc_now_iso();
    tx.execute(
        "UPDATE stock_transfers SET status = 'DISPATCHED', dispatched_by = ?1, dispatched_at = ?2, updated_at = ?2, version = version + 1
         WHERE id = ?3",
        params![ctx.user_id, now, input.transfer_id],
    )?;
    record_event(&tx, &input.transfer_id, "DISPATCHED", &ctx, device_id, &notes)?;
    audit_transfer(
        &tx,
        &ctx,
        device_id,
        None,
        "TRANSFER_DISPATCHED",
        &input.transfer_id,
        Some(&json!({ "status": "APPROVED" })),
        &json!({ "status": "DISPATCHED", "notes": notes, "lines": audit_lines }),
    )?;
    tx.commit()?;

    fetch_transfer_detail(conn, &input.transfer_id, has_perm(&ctx, "catalog.view_cost"))
}

pub fn receive_transfer(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: ReceiveTransferInput,
) -> AppResult<TransferDetailDto> {
    let ctx = require_permission(conn, session_token, "transfers.receive")?;
    let notes = require_text("Notes", &input.notes, 0, 500)?;
    let delivery_comment = require_text(
        "Delivery comment",
        input.delivery_comment.as_deref().unwrap_or(""),
        0,
        500,
    )?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let header = load_header(&tx, &input.transfer_id)?;
    require_status(&header, &["DISPATCHED"], "receive")?;
    if ctx.location_id != header.to_location_id {
        return Err(AppError::Validation(format!(
            "Receiving must be performed while signed in at the destination location ({})",
            location_code(&tx, &header.to_location_id)?
        )));
    }

    let items = load_items(&tx, &input.transfer_id)?;
    let mut lines: HashMap<&str, &ReceiveItemInput> = HashMap::new();
    for line in &input.items {
        if lines.insert(line.item_id.as_str(), line).is_some() {
            return Err(AppError::Validation("Each transfer line may be received only once".into()));
        }
        if !items.iter().any(|i| i.id == line.item_id) {
            return Err(AppError::Validation("Receive line does not belong to this transfer".into()));
        }
    }

    // Validate every line before touching stock.
    let mut plan: Vec<(&ItemRow, i64, String)> = Vec::new();
    let mut has_shortage = false;
    for item in &items {
        if item.dispatched_qty == 0 {
            continue;
        }
        let line = lines.get(item.id.as_str()).ok_or_else(|| {
            AppError::Validation(format!("Received quantity missing for SKU {}", item.sku))
        })?;
        if line.received_qty < 0 || line.received_qty > item.dispatched_qty {
            return Err(AppError::Validation(format!(
                "Received quantity for SKU {} must be between 0 and {} (dispatched)",
                item.sku, item.dispatched_qty
            )));
        }
        let note = line.discrepancy_note.trim().to_string();
        if line.received_qty < item.dispatched_qty {
            has_shortage = true;
            if note.chars().count() < 3 {
                return Err(AppError::Validation(format!(
                    "Explain the shortage for SKU {} ({} dispatched, {} received)",
                    item.sku, item.dispatched_qty, line.received_qty
                )));
            }
        }
        if note.chars().count() > 300 {
            return Err(AppError::Validation("Discrepancy note must be at most 300 characters".into()));
        }
        plan.push((item, line.received_qty, note));
    }

    let approval_id = if has_shortage {
        authorize_restricted_action(
            &tx,
            &ctx,
            input.manager_approval_id.as_deref(),
            "TRANSFER_SHORTAGE",
            "stock_transfer",
            &input.transfer_id,
        )?
    } else {
        None
    };

    let mut audit_lines = Vec::new();
    for (item, received, note) in &plan {
        let shortage = item.dispatched_qty - received;
        if *received > 0 {
            apply_movement(
                &tx,
                &MovementInput {
                    location_id: &header.to_location_id,
                    variant_id: &item.variant_id,
                    bucket: StockBucket::InTransit,
                    movement_type: movement_types::TRANSFER_RECEIVED,
                    qty_delta: -received,
                    unit_cost_paisa: item.unit_cost_paisa,
                    reference_type: REF_TYPE,
                    reference_id: &input.transfer_id,
                    reference_no: &header.transfer_no,
                    notes: &notes,
                    created_by: &ctx.user_id,
                    device_id,
                    allow_negative: false,
                },
            )?;
            apply_movement(
                &tx,
                &MovementInput {
                    location_id: &header.to_location_id,
                    variant_id: &item.variant_id,
                    bucket: StockBucket::OnHand,
                    movement_type: movement_types::TRANSFER_IN,
                    qty_delta: *received,
                    unit_cost_paisa: item.unit_cost_paisa,
                    reference_type: REF_TYPE,
                    reference_id: &input.transfer_id,
                    reference_no: &header.transfer_no,
                    notes: &notes,
                    created_by: &ctx.user_id,
                    device_id,
                    allow_negative: false,
                },
            )?;
        }
        if shortage > 0 {
            apply_movement(
                &tx,
                &MovementInput {
                    location_id: &header.to_location_id,
                    variant_id: &item.variant_id,
                    bucket: StockBucket::InTransit,
                    movement_type: movement_types::TRANSFER_SHORTAGE,
                    qty_delta: -shortage,
                    unit_cost_paisa: item.unit_cost_paisa,
                    reference_type: REF_TYPE,
                    reference_id: &input.transfer_id,
                    reference_no: &header.transfer_no,
                    notes: note,
                    created_by: &ctx.user_id,
                    device_id,
                    allow_negative: false,
                },
            )?;
        }
        tx.execute(
            "UPDATE stock_transfer_items SET received_qty = ?1, discrepancy_note = ?2 WHERE id = ?3",
            params![received, note, item.id],
        )?;
        audit_lines.push(json!({
            "sku": item.sku,
            "dispatched": item.dispatched_qty,
            "received": received,
            "shortage": shortage,
            "note": note,
        }));
    }

    let now = utc_now_iso();
    tx.execute(
        "UPDATE stock_transfers SET status = 'RECEIVED', received_by = ?1, received_at = ?2, receive_approval_id = ?3,
                delivery_comment = ?4, updated_at = ?2, version = version + 1
         WHERE id = ?5",
        params![ctx.user_id, now, approval_id, delivery_comment, input.transfer_id],
    )?;
    record_event(&tx, &input.transfer_id, "RECEIVED", &ctx, device_id, &notes)?;
    audit_transfer(
        &tx,
        &ctx,
        device_id,
        approval_id.as_deref(),
        "TRANSFER_RECEIVED",
        &input.transfer_id,
        Some(&json!({ "status": "DISPATCHED" })),
        &json!({ "status": "RECEIVED", "notes": notes, "deliveryComment": delivery_comment, "hasShortage": has_shortage, "lines": audit_lines }),
    )?;
    tx.commit()?;

    fetch_transfer_detail(conn, &input.transfer_id, has_perm(&ctx, "catalog.view_cost"))
}

pub fn cancel_transfer(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: CancelTransferInput,
) -> AppResult<TransferDetailDto> {
    let ctx = authenticate_session(conn, session_token)?;
    let reason = require_text("Cancellation reason", &input.reason, 3, 300)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let header = load_header(&tx, &input.transfer_id)?;
    require_status(&header, &["DRAFT", "APPROVED"], "cancel")?;
    let creator_cancelling_draft = header.status == "DRAFT"
        && header.created_by == ctx.user_id
        && has_perm(&ctx, "transfers.create");
    if !has_perm(&ctx, "transfers.approve") && !creator_cancelling_draft {
        return Err(AppError::Forbidden("transfers.approve".into()));
    }

    let now = utc_now_iso();
    tx.execute(
        "UPDATE stock_transfers SET status = 'CANCELLED', cancelled_by = ?1, cancelled_at = ?2, cancel_reason = ?3,
                updated_at = ?2, version = version + 1
         WHERE id = ?4",
        params![ctx.user_id, now, reason, input.transfer_id],
    )?;
    record_event(&tx, &input.transfer_id, "CANCELLED", &ctx, device_id, &reason)?;
    audit_transfer(
        &tx,
        &ctx,
        device_id,
        None,
        "TRANSFER_CANCELLED",
        &input.transfer_id,
        Some(&json!({ "status": header.status })),
        &json!({ "status": "CANCELLED", "reason": reason }),
    )?;
    tx.commit()?;

    fetch_transfer_detail(conn, &input.transfer_id, has_perm(&ctx, "catalog.view_cost"))
}
