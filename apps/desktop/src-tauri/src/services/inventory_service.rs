//! Per-location stock: the immutable movement ledger, cached balances, adjustments,
//! low-stock queries, and ledger integrity verification.

use std::collections::HashSet;

use rusqlite::{params, params_from_iter, types::Value, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::audit::{record_audit, AuditEntry};
use crate::auth::require_permission;
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::services::common::{
    authorize_restricted_action, check_qty, has_perm, like_terms, next_document_no, page_bounds,
    require_text, MAX_DOC_LINES, VARIANT_SEARCH_PARAMS, VARIANT_SEARCH_SQL,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockBucket {
    OnHand,
    InTransit,
}

impl StockBucket {
    pub fn as_str(self) -> &'static str {
        match self {
            StockBucket::OnHand => "ON_HAND",
            StockBucket::InTransit => "IN_TRANSIT",
        }
    }

    fn column(self) -> &'static str {
        match self {
            StockBucket::OnHand => "on_hand_qty",
            StockBucket::InTransit => "in_transit_qty",
        }
    }

    fn label(self) -> &'static str {
        match self {
            StockBucket::OnHand => "on-hand",
            StockBucket::InTransit => "in-transit",
        }
    }
}

/// Movement type codes written to `stock_movements.movement_type`.
pub mod movement_types {
    pub const OPENING: &str = "OPENING";
    pub const ADJUSTMENT_IN: &str = "ADJUSTMENT_IN";
    pub const ADJUSTMENT_OUT: &str = "ADJUSTMENT_OUT";
    pub const TRANSFER_OUT: &str = "TRANSFER_OUT";
    pub const TRANSFER_IN_TRANSIT: &str = "TRANSFER_IN_TRANSIT";
    pub const TRANSFER_RECEIVED: &str = "TRANSFER_RECEIVED";
    pub const TRANSFER_SHORTAGE: &str = "TRANSFER_SHORTAGE";
    pub const TRANSFER_IN: &str = "TRANSFER_IN";
    pub const SALE_OUT: &str = "SALE_OUT";
    pub const PRODUCTION_IN: &str = "PRODUCTION_IN";
    pub const RETURN_IN: &str = "RETURN_IN";
}

pub struct MovementInput<'a> {
    pub location_id: &'a str,
    pub variant_id: &'a str,
    pub bucket: StockBucket,
    pub movement_type: &'a str,
    pub qty_delta: i64,
    pub unit_cost_paisa: i64,
    pub reference_type: &'a str,
    pub reference_id: &'a str,
    pub reference_no: &'a str,
    pub notes: &'a str,
    pub created_by: &'a str,
    pub device_id: &'a str,
    /// When false, the movement is rejected if it would make the balance negative.
    pub allow_negative: bool,
}

/// Records one immutable stock movement and updates the cached balance in the caller's
/// transaction. Returns the new quantity of the affected bucket.
pub fn apply_movement(conn: &Connection, m: &MovementInput<'_>) -> AppResult<i64> {
    if m.qty_delta == 0 {
        return Err(AppError::Validation("Stock movement quantity cannot be zero".into()));
    }
    if m.unit_cost_paisa < 0 {
        return Err(AppError::Validation("Unit cost cannot be negative".into()));
    }
    let now = utc_now_iso();

    conn.execute(
        "INSERT INTO inventory_balances (location_id, variant_id, on_hand_qty, in_transit_qty, updated_at)
         VALUES (?1, ?2, 0, 0, ?3)
         ON CONFLICT(location_id, variant_id) DO NOTHING",
        params![m.location_id, m.variant_id, now],
    )?;

    let col = m.bucket.column();
    let current: i64 = conn.query_row(
        &format!("SELECT {col} FROM inventory_balances WHERE location_id = ?1 AND variant_id = ?2"),
        params![m.location_id, m.variant_id],
        |r| r.get(0),
    )?;
    let new_qty = current
        .checked_add(m.qty_delta)
        .ok_or_else(|| AppError::Validation("Stock quantity overflow".into()))?;

    if new_qty < 0 && (m.bucket == StockBucket::InTransit || !m.allow_negative) {
        let sku: String = conn
            .query_row("SELECT sku FROM product_variants WHERE id = ?1", params![m.variant_id], |r| r.get(0))
            .optional()?
            .unwrap_or_else(|| m.variant_id.to_string());
        let location: String = conn
            .query_row("SELECT code FROM locations WHERE id = ?1", params![m.location_id], |r| r.get(0))
            .optional()?
            .unwrap_or_else(|| m.location_id.to_string());
        return Err(AppError::Validation(format!(
            "Insufficient {} stock for SKU {sku} at {location}: available {current}, required {}",
            m.bucket.label(),
            -m.qty_delta
        )));
    }

    conn.execute(
        &format!(
            "UPDATE inventory_balances SET {col} = ?1, updated_at = ?2 WHERE location_id = ?3 AND variant_id = ?4"
        ),
        params![new_qty, now, m.location_id, m.variant_id],
    )?;

    conn.execute(
        "INSERT INTO stock_movements (
            id, location_id, variant_id, bucket, movement_type, qty_delta, unit_cost_paisa,
            reference_type, reference_id, reference_no, notes, created_by, device_id, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            new_id(),
            m.location_id,
            m.variant_id,
            m.bucket.as_str(),
            m.movement_type,
            m.qty_delta,
            m.unit_cost_paisa,
            m.reference_type,
            m.reference_id,
            m.reference_no,
            m.notes,
            m.created_by,
            m.device_id,
            now
        ],
    )?;

    Ok(new_qty)
}

// ---------------------------------------------------------------------------------------------
// Stock levels
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StockLevelFilter {
    pub location_id: Option<String>,
    pub search: Option<String>,
    pub category_id: Option<String>,
    pub low_stock_only: Option<bool>,
    pub include_zero: Option<bool>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockLevelDto {
    pub location_id: String,
    pub location_code: String,
    pub location_name: String,
    pub location_type: String,
    pub variant_id: String,
    pub sku: String,
    pub product_id: String,
    pub product_name: String,
    pub category_name: String,
    pub size: String,
    pub colour: String,
    pub on_hand_qty: i64,
    pub in_transit_qty: i64,
    pub reorder_level: i64,
    pub is_low_stock: bool,
    pub retail_price_paisa: i64,
    pub cost_price_paisa: Option<i64>,
    pub stock_value_paisa: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockLevelPage {
    pub items: Vec<StockLevelDto>,
    pub total: i64,
    pub total_on_hand: i64,
    pub total_in_transit: i64,
    pub total_value_paisa: Option<i64>,
}

pub fn list_stock_levels(
    conn: &Connection,
    session_token: &str,
    filter: StockLevelFilter,
) -> AppResult<StockLevelPage> {
    let ctx = require_permission(conn, session_token, "inventory.view")?;
    let show_cost = has_perm(&ctx, "catalog.view_cost");
    let (limit, offset) = page_bounds(filter.limit, filter.offset, 100, 500);

    let mut where_sql = String::from(
        " WHERE l.is_active = 1
          AND ((v.is_active = 1 AND p.is_active = 1) OR COALESCE(b.on_hand_qty, 0) <> 0 OR COALESCE(b.in_transit_qty, 0) <> 0)",
    );
    let mut values: Vec<Value> = Vec::new();

    if let Some(loc) = filter.location_id.as_deref().filter(|s| !s.is_empty()) {
        where_sql.push_str(" AND l.id = ?");
        values.push(Value::Text(loc.to_string()));
    }
    if let Some(cat) = filter.category_id.as_deref().filter(|s| !s.is_empty()) {
        where_sql.push_str(" AND p.category_id = ?");
        values.push(Value::Text(cat.to_string()));
    }
    for term in like_terms(filter.search.as_deref()) {
        where_sql.push_str(" AND ");
        where_sql.push_str(VARIANT_SEARCH_SQL);
        for _ in 0..VARIANT_SEARCH_PARAMS {
            values.push(Value::Text(term.clone()));
        }
    }
    if filter.low_stock_only.unwrap_or(false) {
        where_sql.push_str(
            " AND v.is_active = 1 AND v.reorder_level > 0 AND COALESCE(b.on_hand_qty, 0) <= v.reorder_level",
        );
    } else if !filter.include_zero.unwrap_or(false) {
        where_sql.push_str(" AND (COALESCE(b.on_hand_qty, 0) <> 0 OR COALESCE(b.in_transit_qty, 0) <> 0)");
    }

    let from_sql = " FROM locations l
        CROSS JOIN product_variants v
        JOIN products p ON p.id = v.product_id
        JOIN categories c ON c.id = p.category_id
        LEFT JOIN inventory_balances b ON b.location_id = l.id AND b.variant_id = v.id";

    let (total, total_on_hand, total_in_transit, total_value): (i64, i64, i64, i64) = conn.query_row(
        &format!(
            "SELECT COUNT(*), COALESCE(SUM(COALESCE(b.on_hand_qty, 0)), 0),
                    COALESCE(SUM(COALESCE(b.in_transit_qty, 0)), 0),
                    COALESCE(SUM(COALESCE(b.on_hand_qty, 0) * v.cost_price_paisa), 0)
             {from_sql} {where_sql}"
        ),
        params_from_iter(values.iter()),
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;

    let list_sql = format!(
        "SELECT l.id, l.code, l.name, l.location_type, v.id, v.sku, p.id, p.name, c.name, v.size, v.colour,
                COALESCE(b.on_hand_qty, 0), COALESCE(b.in_transit_qty, 0), v.reorder_level,
                v.retail_price_paisa, v.cost_price_paisa, (v.is_active = 1 AND p.is_active = 1)
         {from_sql} {where_sql}
         ORDER BY l.code, p.name COLLATE NOCASE, v.size COLLATE NOCASE, v.colour COLLATE NOCASE, v.sku
         LIMIT ? OFFSET ?"
    );
    let mut list_values = values.clone();
    list_values.push(Value::Integer(limit));
    list_values.push(Value::Integer(offset));

    let mut stmt = conn.prepare(&list_sql)?;
    let rows = stmt.query_map(params_from_iter(list_values.iter()), |r| {
        let on_hand: i64 = r.get(11)?;
        let reorder: i64 = r.get(13)?;
        let cost: i64 = r.get(15)?;
        let active = r.get::<_, i64>(16)? == 1;
        Ok(StockLevelDto {
            location_id: r.get(0)?,
            location_code: r.get(1)?,
            location_name: r.get(2)?,
            location_type: r.get(3)?,
            variant_id: r.get(4)?,
            sku: r.get(5)?,
            product_id: r.get(6)?,
            product_name: r.get(7)?,
            category_name: r.get(8)?,
            size: r.get(9)?,
            colour: r.get(10)?,
            on_hand_qty: on_hand,
            in_transit_qty: r.get(12)?,
            reorder_level: reorder,
            is_low_stock: active && reorder > 0 && on_hand <= reorder,
            retail_price_paisa: r.get(14)?,
            cost_price_paisa: show_cost.then_some(cost),
            stock_value_paisa: show_cost.then_some(on_hand * cost),
        })
    })?;

    Ok(StockLevelPage {
        items: rows.collect::<Result<Vec<_>, _>>()?,
        total,
        total_on_hand,
        total_in_transit,
        total_value_paisa: show_cost.then_some(total_value),
    })
}

/// Number of active variants at or below their reorder level at a location.
pub fn count_low_stock(conn: &Connection, session_token: &str, location_id: Option<String>) -> AppResult<i64> {
    let ctx = require_permission(conn, session_token, "inventory.view")?;
    let location_id = location_id.filter(|s| !s.is_empty()).unwrap_or(ctx.location_id);
    let count: i64 = conn.query_row(
        "SELECT COUNT(*)
         FROM product_variants v
         JOIN products p ON p.id = v.product_id
         LEFT JOIN inventory_balances b ON b.variant_id = v.id AND b.location_id = ?1
         WHERE v.is_active = 1 AND p.is_active = 1 AND v.reorder_level > 0
           AND COALESCE(b.on_hand_qty, 0) <= v.reorder_level",
        params![location_id],
        |r| r.get(0),
    )?;
    Ok(count)
}

// ---------------------------------------------------------------------------------------------
// Movement ledger
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MovementFilter {
    pub location_id: Option<String>,
    pub variant_id: Option<String>,
    pub movement_type: Option<String>,
    pub reference_id: Option<String>,
    pub search: Option<String>,
    /// Inclusive lower bound (UTC ISO-8601).
    pub from_utc: Option<String>,
    /// Exclusive upper bound (UTC ISO-8601).
    pub to_utc: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovementDto {
    pub id: String,
    pub created_at: String,
    pub location_id: String,
    pub location_code: String,
    pub location_name: String,
    pub variant_id: String,
    pub sku: String,
    pub product_name: String,
    pub size: String,
    pub colour: String,
    pub bucket: String,
    pub movement_type: String,
    pub qty_delta: i64,
    pub unit_cost_paisa: Option<i64>,
    pub reference_type: String,
    pub reference_id: String,
    pub reference_no: String,
    pub notes: String,
    pub created_by_name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovementPage {
    pub items: Vec<MovementDto>,
    pub total: i64,
}

pub fn list_movements(conn: &Connection, session_token: &str, filter: MovementFilter) -> AppResult<MovementPage> {
    let ctx = require_permission(conn, session_token, "inventory.view")?;
    let show_cost = has_perm(&ctx, "catalog.view_cost");
    let (limit, offset) = page_bounds(filter.limit, filter.offset, 100, 500);

    let mut where_sql = String::from(" WHERE 1 = 1");
    let mut values: Vec<Value> = Vec::new();
    let mut push_eq = |clause: &str, v: &Option<String>, where_sql: &mut String| {
        if let Some(val) = v.as_deref().filter(|s| !s.is_empty()) {
            where_sql.push_str(clause);
            values.push(Value::Text(val.to_string()));
        }
    };
    push_eq(" AND m.location_id = ?", &filter.location_id, &mut where_sql);
    push_eq(" AND m.variant_id = ?", &filter.variant_id, &mut where_sql);
    push_eq(" AND m.movement_type = ?", &filter.movement_type, &mut where_sql);
    push_eq(" AND m.reference_id = ?", &filter.reference_id, &mut where_sql);
    push_eq(" AND m.created_at >= ?", &filter.from_utc, &mut where_sql);
    push_eq(" AND m.created_at < ?", &filter.to_utc, &mut where_sql);
    for term in like_terms(filter.search.as_deref()) {
        where_sql.push_str(
            " AND (m.reference_no LIKE ? ESCAPE '\\' OR v.sku LIKE ? ESCAPE '\\' OR p.name LIKE ? ESCAPE '\\' OR m.notes LIKE ? ESCAPE '\\')",
        );
        for _ in 0..4 {
            values.push(Value::Text(term.clone()));
        }
    }

    let from_sql = " FROM stock_movements m
        JOIN locations l ON l.id = m.location_id
        JOIN product_variants v ON v.id = m.variant_id
        JOIN products p ON p.id = v.product_id
        JOIN users u ON u.id = m.created_by";

    let total: i64 = conn.query_row(
        &format!("SELECT COUNT(*) {from_sql} {where_sql}"),
        params_from_iter(values.iter()),
        |r| r.get(0),
    )?;

    let list_sql = format!(
        "SELECT m.id, m.created_at, m.location_id, l.code, l.name, m.variant_id, v.sku, p.name, v.size, v.colour,
                m.bucket, m.movement_type, m.qty_delta, m.unit_cost_paisa, m.reference_type, m.reference_id,
                m.reference_no, m.notes, u.full_name
         {from_sql} {where_sql}
         ORDER BY m.created_at DESC, m.id DESC
         LIMIT ? OFFSET ?"
    );
    let mut list_values = values.clone();
    list_values.push(Value::Integer(limit));
    list_values.push(Value::Integer(offset));

    let mut stmt = conn.prepare(&list_sql)?;
    let rows = stmt.query_map(params_from_iter(list_values.iter()), |r| {
        Ok(MovementDto {
            id: r.get(0)?,
            created_at: r.get(1)?,
            location_id: r.get(2)?,
            location_code: r.get(3)?,
            location_name: r.get(4)?,
            variant_id: r.get(5)?,
            sku: r.get(6)?,
            product_name: r.get(7)?,
            size: r.get(8)?,
            colour: r.get(9)?,
            bucket: r.get(10)?,
            movement_type: r.get(11)?,
            qty_delta: r.get(12)?,
            unit_cost_paisa: if show_cost { Some(r.get(13)?) } else { None },
            reference_type: r.get(14)?,
            reference_id: r.get(15)?,
            reference_no: r.get(16)?,
            notes: r.get(17)?,
            created_by_name: r.get(18)?,
        })
    })?;

    Ok(MovementPage {
        items: rows.collect::<Result<Vec<_>, _>>()?,
        total,
    })
}

// ---------------------------------------------------------------------------------------------
// Stock adjustments
// ---------------------------------------------------------------------------------------------

pub const ADJUSTMENT_REASONS: &[&str] = &[
    "OPENING_STOCK",
    "COUNT_VARIANCE",
    "DAMAGE",
    "SHRINKAGE",
    "SAMPLE",
    "FOUND",
    "OTHER",
];

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentItemInput {
    pub variant_id: String,
    pub qty_delta: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAdjustmentInput {
    pub reason_code: String,
    pub notes: String,
    pub items: Vec<AdjustmentItemInput>,
    pub manager_approval_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentResultDto {
    pub id: String,
    pub adjustment_no: String,
    pub location_id: String,
    pub reason_code: String,
    pub item_count: usize,
    pub created_at: String,
}

/// Creates a stock adjustment at the user's signed-in location. Adjustments are permanent and
/// immutable; a mistake is corrected by a further adjustment. Users without
/// `auth.manager_approve` must supply a fresh, unused manager approval for `STOCK_ADJUSTMENT`.
pub fn create_adjustment(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: CreateAdjustmentInput,
) -> AppResult<AdjustmentResultDto> {
    let ctx = require_permission(conn, session_token, "inventory.adjust")?;

    let reason = input.reason_code.trim().to_uppercase();
    if !ADJUSTMENT_REASONS.contains(&reason.as_str()) {
        return Err(AppError::Validation(format!("Unknown adjustment reason '{reason}'")));
    }
    let notes = require_text("Adjustment notes", &input.notes, 3, 500)?;
    if input.items.is_empty() {
        return Err(AppError::Validation("Add at least one SKU to the adjustment".into()));
    }
    if input.items.len() > MAX_DOC_LINES {
        return Err(AppError::Validation(format!(
            "An adjustment can have at most {MAX_DOC_LINES} lines"
        )));
    }
    let is_opening = reason == "OPENING_STOCK";
    let mut seen: HashSet<&str> = HashSet::new();
    for item in &input.items {
        if !seen.insert(item.variant_id.as_str()) {
            return Err(AppError::Validation("Each SKU may appear only once per adjustment".into()));
        }
        if item.qty_delta == 0 {
            return Err(AppError::Validation("Adjustment quantity cannot be zero".into()));
        }
        check_qty("Adjustment quantity", item.qty_delta.abs(), 1)?;
        if is_opening && item.qty_delta < 0 {
            return Err(AppError::Validation("Opening stock quantities must be positive".into()));
        }
    }

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let adjustment_id = new_id();
    let approval_id = authorize_restricted_action(
        &tx,
        &ctx,
        input.manager_approval_id.as_deref(),
        "STOCK_ADJUSTMENT",
        "stock_adjustment",
        &adjustment_id,
    )?;
    let adjustment_no = next_document_no(&tx, &ctx.location_id, "ADJ")?;
    let now = utc_now_iso();

    tx.execute(
        "INSERT INTO stock_adjustments (id, adjustment_no, location_id, reason_code, notes, manager_approval_id, created_by, device_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![adjustment_id, adjustment_no, ctx.location_id, reason, notes, approval_id, ctx.user_id, device_id, now],
    )?;

    let mut audit_items = Vec::with_capacity(input.items.len());
    for item in &input.items {
        let variant: Option<(i64, String)> = tx
            .query_row(
                "SELECT cost_price_paisa, sku FROM product_variants WHERE id = ?1",
                params![item.variant_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((unit_cost, sku)) = variant else {
            return Err(AppError::NotFound(format!("SKU {} not found", item.variant_id)));
        };

        tx.execute(
            "INSERT INTO stock_adjustment_items (id, adjustment_id, variant_id, qty_delta, unit_cost_paisa)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![new_id(), adjustment_id, item.variant_id, item.qty_delta, unit_cost],
        )?;

        let movement_type = if is_opening {
            movement_types::OPENING
        } else if item.qty_delta > 0 {
            movement_types::ADJUSTMENT_IN
        } else {
            movement_types::ADJUSTMENT_OUT
        };
        let new_qty = apply_movement(
            &tx,
            &MovementInput {
                location_id: &ctx.location_id,
                variant_id: &item.variant_id,
                bucket: StockBucket::OnHand,
                movement_type,
                qty_delta: item.qty_delta,
                unit_cost_paisa: unit_cost,
                reference_type: "STOCK_ADJUSTMENT",
                reference_id: &adjustment_id,
                reference_no: &adjustment_no,
                notes: &notes,
                created_by: &ctx.user_id,
                device_id,
                allow_negative: false,
            },
        )?;
        audit_items.push(json!({
            "variantId": item.variant_id,
            "sku": sku,
            "qtyDelta": item.qty_delta,
            "newOnHand": new_qty,
            "unitCostPaisa": unit_cost,
        }));
    }

    let after = json!({
        "adjustmentNo": adjustment_no,
        "locationId": ctx.location_id,
        "reasonCode": reason,
        "notes": notes,
        "items": audit_items,
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: approval_id.as_deref(),
            action: "STOCK_ADJUSTMENT_CREATED",
            entity_type: "stock_adjustment",
            entity_id: &adjustment_id,
            before: None,
            after: Some(&after),
        },
    )?;
    tx.commit()?;

    Ok(AdjustmentResultDto {
        id: adjustment_id,
        adjustment_no,
        location_id: ctx.location_id,
        reason_code: reason,
        item_count: input.items.len(),
        created_at: now,
    })
}

// ---------------------------------------------------------------------------------------------
// Ledger integrity
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerMismatchDto {
    pub location_id: String,
    pub variant_id: String,
    pub sku: String,
    pub balance_on_hand: i64,
    pub ledger_on_hand: i64,
    pub balance_in_transit: i64,
    pub ledger_in_transit: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerVerificationDto {
    pub checked_at: String,
    pub movement_count: i64,
    pub balance_rows: i64,
    pub mismatches: Vec<LedgerMismatchDto>,
}

/// Compares every cached balance against the sum of the immutable movement ledger.
pub fn find_ledger_mismatches(conn: &Connection) -> AppResult<Vec<LedgerMismatchDto>> {
    let mut stmt = conn.prepare(
        "WITH ledger AS (
            SELECT location_id, variant_id,
                   SUM(CASE WHEN bucket = 'ON_HAND' THEN qty_delta ELSE 0 END) AS on_hand,
                   SUM(CASE WHEN bucket = 'IN_TRANSIT' THEN qty_delta ELSE 0 END) AS in_transit
            FROM stock_movements
            GROUP BY location_id, variant_id
         ),
         keys AS (
            SELECT location_id, variant_id FROM ledger
            UNION
            SELECT location_id, variant_id FROM inventory_balances
         )
         SELECT k.location_id, k.variant_id, COALESCE(pv.sku, ''),
                COALESCE(b.on_hand_qty, 0), COALESCE(lg.on_hand, 0),
                COALESCE(b.in_transit_qty, 0), COALESCE(lg.in_transit, 0)
         FROM keys k
         LEFT JOIN ledger lg ON lg.location_id = k.location_id AND lg.variant_id = k.variant_id
         LEFT JOIN inventory_balances b ON b.location_id = k.location_id AND b.variant_id = k.variant_id
         LEFT JOIN product_variants pv ON pv.id = k.variant_id
         WHERE COALESCE(b.on_hand_qty, 0) <> COALESCE(lg.on_hand, 0)
            OR COALESCE(b.in_transit_qty, 0) <> COALESCE(lg.in_transit, 0)",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(LedgerMismatchDto {
            location_id: r.get(0)?,
            variant_id: r.get(1)?,
            sku: r.get(2)?,
            balance_on_hand: r.get(3)?,
            ledger_on_hand: r.get(4)?,
            balance_in_transit: r.get(5)?,
            ledger_in_transit: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn verify_inventory_ledger(conn: &Connection, session_token: &str) -> AppResult<LedgerVerificationDto> {
    require_permission(conn, session_token, "inventory.view")?;
    let movement_count: i64 = conn.query_row("SELECT COUNT(*) FROM stock_movements", [], |r| r.get(0))?;
    let balance_rows: i64 = conn.query_row("SELECT COUNT(*) FROM inventory_balances", [], |r| r.get(0))?;
    Ok(LedgerVerificationDto {
        checked_at: utc_now_iso(),
        movement_count,
        balance_rows,
        mismatches: find_ledger_mismatches(conn)?,
    })
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchStockCellDto {
    pub location_id: String,
    pub location_code: String,
    pub location_name: String,
    pub location_type: String,
    pub on_hand_qty: i64,
    pub in_transit_qty: i64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrossBranchSkuDto {
    pub variant_id: String,
    pub sku: String,
    pub product_name: String,
    pub category_name: String,
    pub size: String,
    pub colour: String,
    pub current_location_on_hand: i64,
    pub total_network_on_hand: i64,
    pub locations: Vec<BranchStockCellDto>,
}

/// Shows stock for every matching SKU across Industry/Warehouse and all Outlets.
/// When `only_out_of_stock_here` is true, returns SKUs with `<= 0` at the signed-in location
/// so an outlet manager can immediately see which warehouse or other outlet has stock.
pub fn get_cross_branch_availability(
    conn: &Connection,
    session_token: &str,
    search: Option<String>,
    only_out_of_stock_here: bool,
    limit: Option<i64>,
) -> AppResult<Vec<CrossBranchSkuDto>> {
    let ctx = require_permission(conn, session_token, "inventory.view")?;
    let limit = limit.unwrap_or(50).clamp(1, 200);

    let mut where_sql = String::from(" WHERE v.is_active = 1 AND p.is_active = 1");
    let mut values: Vec<Value> = Vec::new();
    for term in like_terms(search.as_deref()) {
        where_sql.push_str(" AND ");
        where_sql.push_str(VARIANT_SEARCH_SQL);
        for _ in 0..VARIANT_SEARCH_PARAMS {
            values.push(Value::Text(term.clone()));
        }
    }
    if only_out_of_stock_here {
        where_sql.push_str(
            " AND COALESCE((SELECT b.on_hand_qty FROM inventory_balances b WHERE b.variant_id = v.id AND b.location_id = ?), 0) <= 0",
        );
        values.push(Value::Text(ctx.location_id.clone()));
    }
    values.push(Value::Integer(limit));

    let sql = format!(
        "SELECT v.id, v.sku, p.name, c.name, v.size, v.colour
         FROM product_variants v
         JOIN products p ON p.id = v.product_id
         JOIN categories c ON c.id = p.category_id
         {where_sql}
         ORDER BY p.name COLLATE NOCASE, v.sku
         LIMIT ?"
    );
    let mut stmt = conn.prepare(&sql)?;
    let variants = stmt
        .query_map(params_from_iter(values.iter()), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut loc_stmt = conn.prepare(
        "SELECT l.id, l.code, l.name, l.location_type,
                COALESCE(b.on_hand_qty, 0), COALESCE(b.in_transit_qty, 0)
         FROM locations l
         LEFT JOIN inventory_balances b ON b.location_id = l.id AND b.variant_id = ?1
         WHERE l.is_active = 1
         ORDER BY CASE l.location_type WHEN 'FACTORY' THEN 1 WHEN 'WAREHOUSE' THEN 2 ELSE 3 END, l.code",
    )?;

    let mut out = Vec::with_capacity(variants.len());
    for (variant_id, sku, product_name, category_name, size, colour) in variants {
        let cells = loc_stmt
            .query_map(params![variant_id], |r| {
                Ok(BranchStockCellDto {
                    location_id: r.get(0)?,
                    location_code: r.get(1)?,
                    location_name: r.get(2)?,
                    location_type: r.get(3)?,
                    on_hand_qty: r.get(4)?,
                    in_transit_qty: r.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let current_location_on_hand = cells
            .iter()
            .find(|c| c.location_id == ctx.location_id)
            .map(|c| c.on_hand_qty)
            .unwrap_or(0);
        let total_network_on_hand = cells.iter().map(|c| c.on_hand_qty).sum();
        out.push(CrossBranchSkuDto {
            variant_id,
            sku,
            product_name,
            category_name,
            size,
            colour,
            current_location_on_hand,
            total_network_on_hand,
            locations: cells,
        });
    }
    Ok(out)
}
