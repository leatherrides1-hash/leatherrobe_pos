//! In-house Factory Production Intake (finished goods made by workers → Factory stock).

use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::audit::{record_audit, AuditEntry};
use crate::auth::require_permission;
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::services::common::{check_money, check_qty, has_perm, next_document_no, page_bounds, require_text, MAX_DOC_LINES};
use crate::services::inventory_service::{apply_movement, movement_types, MovementInput, StockBucket};

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProductionItemInput {
    pub variant_id: String,
    pub qty: i64,
    /// Optional override of unit cost in paisa; defaults to the variant's catalog cost.
    pub unit_cost_paisa: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordProductionInput {
    pub worker_employee_id: Option<String>,
    pub notes: String,
    pub items: Vec<ProductionItemInput>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductionBatchSummaryDto {
    pub id: String,
    pub batch_no: String,
    pub location_code: String,
    pub location_name: String,
    pub worker_name: Option<String>,
    pub notes: String,
    pub item_count: i64,
    pub total_units: i64,
    pub total_cost_paisa: Option<i64>,
    pub produced_at: String,
    pub created_by_name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductionBatchItemDto {
    pub id: String,
    pub variant_id: String,
    pub sku: String,
    pub product_name: String,
    pub size: String,
    pub colour: String,
    pub qty: i64,
    pub unit_cost_paisa: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductionBatchDetailDto {
    pub summary: ProductionBatchSummaryDto,
    pub items: Vec<ProductionBatchItemDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductionBatchPage {
    pub items: Vec<ProductionBatchSummaryDto>,
    pub total: i64,
}

pub fn list_production_batches(
    conn: &Connection,
    session_token: &str,
    limit: Option<i64>,
    offset: Option<i64>,
) -> AppResult<ProductionBatchPage> {
    let ctx = require_permission(conn, session_token, "inventory.view")?;
    let show_cost = has_perm(&ctx, "catalog.view_cost");
    let (limit, offset) = page_bounds(limit, offset, 50, 200);

    let total: i64 = conn.query_row("SELECT COUNT(*) FROM production_batches", [], |r| r.get(0))?;
    let mut stmt = conn.prepare(
        "SELECT b.id, b.batch_no, l.code, l.name, e.full_name, b.notes,
                (SELECT COUNT(*) FROM production_batch_items i WHERE i.batch_id = b.id),
                (SELECT COALESCE(SUM(i.qty), 0) FROM production_batch_items i WHERE i.batch_id = b.id),
                (SELECT COALESCE(SUM(i.qty * i.unit_cost_paisa), 0) FROM production_batch_items i WHERE i.batch_id = b.id),
                b.produced_at, u.full_name
         FROM production_batches b
         JOIN locations l ON l.id = b.location_id
         JOIN users u ON u.id = b.created_by
         LEFT JOIN employees e ON e.id = b.worker_employee_id
         ORDER BY b.produced_at DESC, b.id DESC
         LIMIT ?1 OFFSET ?2",
    )?;
    let items = stmt
        .query_map(params![limit, offset], |r| {
            let cost: i64 = r.get(8)?;
            Ok(ProductionBatchSummaryDto {
                id: r.get(0)?,
                batch_no: r.get(1)?,
                location_code: r.get(2)?,
                location_name: r.get(3)?,
                worker_name: r.get(4)?,
                notes: r.get(5)?,
                item_count: r.get(6)?,
                total_units: r.get(7)?,
                total_cost_paisa: show_cost.then_some(cost),
                produced_at: r.get(9)?,
                created_by_name: r.get(10)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(ProductionBatchPage { items, total })
}

pub fn get_production_batch(
    conn: &Connection,
    session_token: &str,
    batch_id: &str,
) -> AppResult<ProductionBatchDetailDto> {
    let ctx = require_permission(conn, session_token, "inventory.view")?;
    let show_cost = has_perm(&ctx, "catalog.view_cost");

    let summary = conn
        .query_row(
            "SELECT b.id, b.batch_no, l.code, l.name, e.full_name, b.notes,
                    (SELECT COUNT(*) FROM production_batch_items i WHERE i.batch_id = b.id),
                    (SELECT COALESCE(SUM(i.qty), 0) FROM production_batch_items i WHERE i.batch_id = b.id),
                    (SELECT COALESCE(SUM(i.qty * i.unit_cost_paisa), 0) FROM production_batch_items i WHERE i.batch_id = b.id),
                    b.produced_at, u.full_name
             FROM production_batches b
             JOIN locations l ON l.id = b.location_id
             JOIN users u ON u.id = b.created_by
             LEFT JOIN employees e ON e.id = b.worker_employee_id
             WHERE b.id = ?1",
            params![batch_id],
            |r| {
                let cost: i64 = r.get(8)?;
                Ok(ProductionBatchSummaryDto {
                    id: r.get(0)?,
                    batch_no: r.get(1)?,
                    location_code: r.get(2)?,
                    location_name: r.get(3)?,
                    worker_name: r.get(4)?,
                    notes: r.get(5)?,
                    item_count: r.get(6)?,
                    total_units: r.get(7)?,
                    total_cost_paisa: show_cost.then_some(cost),
                    produced_at: r.get(9)?,
                    created_by_name: r.get(10)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("Production batch not found".into()))?;

    let mut stmt = conn.prepare(
        "SELECT i.id, i.variant_id, v.sku, p.name, v.size, v.colour, i.qty, i.unit_cost_paisa
         FROM production_batch_items i
         JOIN product_variants v ON v.id = i.variant_id
         JOIN products p ON p.id = v.product_id
         WHERE i.batch_id = ?1
         ORDER BY v.sku",
    )?;
    let items = stmt
        .query_map(params![batch_id], |r| {
            Ok(ProductionBatchItemDto {
                id: r.get(0)?,
                variant_id: r.get(1)?,
                sku: r.get(2)?,
                product_name: r.get(3)?,
                size: r.get(4)?,
                colour: r.get(5)?,
                qty: r.get(6)?,
                unit_cost_paisa: if show_cost { Some(r.get(7)?) } else { None },
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(ProductionBatchDetailDto { summary, items })
}

/// Records finished leather goods produced by in-house workers directly into Factory stock.
pub fn record_production(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: RecordProductionInput,
) -> AppResult<ProductionBatchDetailDto> {
    let ctx = require_permission(conn, session_token, "production.manage")?;
    if ctx.location_type != "FACTORY" {
        return Err(AppError::Validation(
            "Production intake can only be recorded while signed in to a FACTORY location".into(),
        ));
    }

    let notes = require_text("Production notes", &input.notes, 0, 400)?;
    if input.items.is_empty() {
        return Err(AppError::Validation("Add at least one produced SKU".into()));
    }
    if input.items.len() > MAX_DOC_LINES {
        return Err(AppError::Validation(format!(
            "A production batch can have at most {MAX_DOC_LINES} lines"
        )));
    }
    let show_cost = has_perm(&ctx, "catalog.view_cost");
    let mut seen: HashSet<&str> = HashSet::new();
    for item in &input.items {
        if !seen.insert(item.variant_id.as_str()) {
            return Err(AppError::Validation("Each SKU may appear only once per production batch".into()));
        }
        check_qty("Produced quantity", item.qty, 1)?;
        if let Some(cost) = item.unit_cost_paisa {
            if !show_cost {
                return Err(AppError::Forbidden("catalog.view_cost".into()));
            }
            check_money("Unit cost", cost)?;
        }
    }

    let worker_id = input
        .worker_employee_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(wid) = &worker_id {
        let active: Option<i64> = tx
            .query_row("SELECT is_active FROM employees WHERE id = ?1", params![wid], |r| r.get(0))
            .optional()?;
        match active {
            None => return Err(AppError::NotFound("Selected worker employee not found".into())),
            Some(0) => return Err(AppError::Validation("Selected worker is inactive".into())),
            Some(_) => {}
        }
    }

    let batch_id = new_id();
    let batch_no = next_document_no(&tx, &ctx.location_id, "PRD")?;
    let now = utc_now_iso();
    tx.execute(
        "INSERT INTO production_batches (id, batch_no, location_id, worker_employee_id, notes, produced_at, created_by, device_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?6)",
        params![batch_id, batch_no, ctx.location_id, worker_id, notes, now, ctx.user_id, device_id],
    )?;

    let mut audit_items = Vec::with_capacity(input.items.len());
    for item in &input.items {
        let row: Option<(String, i64, i64)> = tx
            .query_row(
                "SELECT v.sku, v.cost_price_paisa, (v.is_active = 1 AND p.is_active = 1)
                 FROM product_variants v JOIN products p ON p.id = v.product_id WHERE v.id = ?1",
                params![item.variant_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((sku, catalog_cost, active)) = row else {
            return Err(AppError::NotFound(format!("SKU {} not found", item.variant_id)));
        };
        if active != 1 {
            return Err(AppError::Validation(format!("SKU {sku} is inactive")));
        }
        let unit_cost = item.unit_cost_paisa.unwrap_or(catalog_cost);
        tx.execute(
            "INSERT INTO production_batch_items (id, batch_id, variant_id, qty, unit_cost_paisa)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![new_id(), batch_id, item.variant_id, item.qty, unit_cost],
        )?;

        apply_movement(
            &tx,
            &MovementInput {
                location_id: &ctx.location_id,
                variant_id: &item.variant_id,
                bucket: StockBucket::OnHand,
                movement_type: movement_types::PRODUCTION_IN,
                qty_delta: item.qty,
                unit_cost_paisa: unit_cost,
                reference_type: "PRODUCTION_BATCH",
                reference_id: &batch_id,
                reference_no: &batch_no,
                notes: &notes,
                created_by: &ctx.user_id,
                device_id,
                allow_negative: false,
            },
        )?;
        audit_items.push(json!({
            "sku": sku,
            "qty": item.qty,
            "unitCostPaisa": unit_cost,
        }));
    }

    let after = json!({
        "batchNo": batch_no,
        "workerEmployeeId": worker_id,
        "notes": notes,
        "items": audit_items,
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "PRODUCTION_RECORDED",
            entity_type: "production_batch",
            entity_id: &batch_id,
            before: None,
            after: Some(&after),
        },
    )?;
    tx.commit()?;
    get_production_batch(conn, session_token, &batch_id)
}
