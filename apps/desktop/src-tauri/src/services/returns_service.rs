//! Sales returns and exchanges against completed invoices.
//!
//! Every return/exchange is atomic, idempotent via `client_request_id`, requires `pos.return`
//! plus manager approval (`POS_RETURN`), caps returned quantities to remaining unreturned units,
//! optionally restocks returned units (`RETURN_IN`), and links cash refunds to the open shift.

use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::audit::{record_audit, AuditEntry};
use crate::auth::require_permission;
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::money::format_pkr;
use crate::services::cash_service::expected_cash;
use crate::services::common::{
    authorize_restricted_action, check_money, check_qty, next_document_no, page_bounds,
    require_text, MAX_MONEY_PAISA,
};
use crate::services::inventory_service::{apply_movement, movement_types, MovementInput, StockBucket};
use crate::services::sales_service::{allocate_proportionally, PAYMENT_METHODS};

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReturnableLineDto {
    pub sale_item_id: String,
    pub variant_id: String,
    pub sku: String,
    pub product_name: String,
    pub size: String,
    pub colour: String,
    pub sold_qty: i64,
    pub already_returned_qty: i64,
    pub remaining_qty: i64,
    pub line_net_paisa: i64,
    pub already_refunded_paisa: i64,
    pub remaining_refund_paisa: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnableSaleDto {
    pub sale_id: String,
    pub invoice_no: String,
    pub sold_at: String,
    pub cashier_name: String,
    pub customer_id: Option<String>,
    pub customer_name: Option<String>,
    pub price_tier: String,
    pub total_paisa: i64,
    pub lines: Vec<ReturnableLineDto>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReturnItemInput {
    pub original_sale_item_id: String,
    pub qty: i64,
    pub restock_flag: bool,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeItemInput {
    pub variant_id: String,
    pub qty: i64,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RefundPaymentInput {
    pub method: String,
    pub amount_paisa: i64,
    pub reference_no: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSalesReturnInput {
    pub client_request_id: String,
    pub original_sale_id: String,
    pub return_type: String,
    pub reason: String,
    pub items: Vec<ReturnItemInput>,
    pub refunds: Vec<RefundPaymentInput>,
    /// Replacement items when `return_type == "EXCHANGE"`.
    pub exchange_items: Vec<ExchangeItemInput>,
    /// Additional customer payment when replacement total > return credit.
    pub exchange_payments: Vec<RefundPaymentInput>,
    pub manager_approval_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesReturnSummaryDto {
    pub id: String,
    pub return_no: String,
    pub original_invoice_no: String,
    pub return_type: String,
    pub reason: String,
    pub refund_total_paisa: i64,
    pub exchange_invoice_no: Option<String>,
    pub cashier_name: String,
    pub returned_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesReturnPage {
    pub items: Vec<SalesReturnSummaryDto>,
    pub total: i64,
}

pub fn get_returnable_sale(
    conn: &Connection,
    session_token: &str,
    invoice_or_id: &str,
) -> AppResult<ReturnableSaleDto> {
    let ctx = require_permission(conn, session_token, "pos.return")?;
    let key = invoice_or_id.trim();
    if key.is_empty() {
        return Err(AppError::Validation("Enter an invoice number".into()));
    }

    let head = conn
        .query_row(
            "SELECT s.id, s.invoice_no, s.sold_at, u.full_name, s.customer_id, c.name, s.price_tier, s.total_paisa, s.location_id
             FROM sales s
             JOIN users u ON u.id = s.cashier_user_id
             LEFT JOIN customers c ON c.id = s.customer_id
             WHERE s.id = ?1 OR UPPER(s.invoice_no) = UPPER(?1)",
            params![key],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, String>(8)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("Invoice not found".into()))?;

    if head.8 != ctx.location_id {
        return Err(AppError::Forbidden("pos.return (invoice belongs to another location)".into()));
    }

    let mut stmt = conn.prepare(
        "SELECT si.id, si.variant_id, si.sku, si.product_name, si.size, si.colour,
                si.qty, si.line_net_paisa,
                COALESCE((SELECT SUM(ri.qty) FROM sales_return_items ri WHERE ri.original_sale_item_id = si.id), 0),
                COALESCE((SELECT SUM(ri.line_refund_paisa) FROM sales_return_items ri WHERE ri.original_sale_item_id = si.id), 0)
         FROM sale_items si
         WHERE si.sale_id = ?1
         ORDER BY si.line_no",
    )?;
    let lines = stmt
        .query_map(params![head.0], |r| {
            let sold_qty: i64 = r.get(6)?;
            let line_net: i64 = r.get(7)?;
            let ret_qty: i64 = r.get(8)?;
            let ret_paisa: i64 = r.get(9)?;
            Ok(ReturnableLineDto {
                sale_item_id: r.get(0)?,
                variant_id: r.get(1)?,
                sku: r.get(2)?,
                product_name: r.get(3)?,
                size: r.get(4)?,
                colour: r.get(5)?,
                sold_qty,
                already_returned_qty: ret_qty,
                remaining_qty: (sold_qty - ret_qty).max(0),
                line_net_paisa: line_net,
                already_refunded_paisa: ret_paisa,
                remaining_refund_paisa: (line_net - ret_paisa).max(0),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(ReturnableSaleDto {
        sale_id: head.0,
        invoice_no: head.1,
        sold_at: head.2,
        cashier_name: head.3,
        customer_id: head.4,
        customer_name: head.5,
        price_tier: head.6,
        total_paisa: head.7,
        lines,
    })
}

pub fn list_sales_returns(
    conn: &Connection,
    session_token: &str,
    limit: Option<i64>,
    offset: Option<i64>,
) -> AppResult<SalesReturnPage> {
    let ctx = require_permission(conn, session_token, "pos.return")?;
    let (limit, offset) = page_bounds(limit, offset, 50, 200);

    let total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sales_returns WHERE location_id = ?1",
        params![ctx.location_id],
        |r| r.get(0),
    )?;
    let mut stmt = conn.prepare(
        "SELECT sr.id, sr.return_no, s.invoice_no, sr.return_type, sr.reason, sr.refund_total_paisa,
                es.invoice_no, u.full_name, sr.returned_at
         FROM sales_returns sr
         JOIN sales s ON s.id = sr.original_sale_id
         JOIN users u ON u.id = sr.cashier_user_id
         LEFT JOIN sales es ON es.id = sr.exchange_sale_id
         WHERE sr.location_id = ?1
         ORDER BY sr.returned_at DESC, sr.id DESC
         LIMIT ?2 OFFSET ?3",
    )?;
    let items = stmt
        .query_map(params![ctx.location_id, limit, offset], |r| {
            Ok(SalesReturnSummaryDto {
                id: r.get(0)?,
                return_no: r.get(1)?,
                original_invoice_no: r.get(2)?,
                return_type: r.get(3)?,
                reason: r.get(4)?,
                refund_total_paisa: r.get(5)?,
                exchange_invoice_no: r.get(6)?,
                cashier_name: r.get(7)?,
                returned_at: r.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(SalesReturnPage { items, total })
}

fn validate_payment_lines(lines: &[RefundPaymentInput]) -> AppResult<Vec<(String, i64, String)>> {
    let mut out = Vec::with_capacity(lines.len());
    for p in lines {
        let method = p.method.trim().to_uppercase();
        if !PAYMENT_METHODS.contains(&method.as_str()) {
            return Err(AppError::Validation(format!("Unknown payment method '{method}'")));
        }
        if p.amount_paisa <= 0 {
            return Err(AppError::Validation("Payment/refund amount must be greater than zero".into()));
        }
        check_money("Payment/refund amount", p.amount_paisa)?;
        let reference = require_text("Reference", p.reference_no.as_deref().unwrap_or(""), 0, 60)?;
        if method != "CASH" && reference.chars().count() < 3 {
            return Err(AppError::Validation(format!(
                "{method} requires a reference / transaction number"
            )));
        }
        out.push((method, p.amount_paisa, reference));
    }
    Ok(out)
}

pub fn create_sales_return(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: CreateSalesReturnInput,
) -> AppResult<SalesReturnSummaryDto> {
    let ctx = require_permission(conn, session_token, "pos.return")?;
    let request_id = require_text("Request ID", &input.client_request_id, 8, 64)?;
    let return_type = input.return_type.trim().to_uppercase();
    if !matches!(return_type.as_str(), "RETURN" | "EXCHANGE") {
        return Err(AppError::Validation("Return type must be RETURN or EXCHANGE".into()));
    }
    let reason = require_text("Return reason", &input.reason, 3, 300)?;
    if input.items.is_empty() {
        return Err(AppError::Validation("Select at least one item to return".into()));
    }

    let mut seen_orig: HashSet<&str> = HashSet::new();
    for item in &input.items {
        if !seen_orig.insert(item.original_sale_item_id.as_str()) {
            return Err(AppError::Validation("Each invoice line may appear only once".into()));
        }
        check_qty("Return quantity", item.qty, 1)?;
    }

    if return_type == "EXCHANGE" && input.exchange_items.is_empty() {
        return Err(AppError::Validation("Select at least one replacement item for exchange".into()));
    }
    let mut seen_ex: HashSet<&str> = HashSet::new();
    for ex in &input.exchange_items {
        if !seen_ex.insert(ex.variant_id.as_str()) {
            return Err(AppError::Validation("Each replacement SKU may appear only once".into()));
        }
        check_qty("Exchange quantity", ex.qty, 1)?;
    }

    let refunds = validate_payment_lines(&input.refunds)?;
    let ex_payments = validate_payment_lines(&input.exchange_payments)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

    // Idempotency replay
    let existing: Option<(String, String)> = tx
        .query_row(
            "SELECT id, location_id FROM sales_returns WHERE client_request_id = ?1",
            params![request_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((ret_id, loc_id)) = existing {
        if loc_id != ctx.location_id {
            return Err(AppError::Conflict("Request ID belongs to another location".into()));
        }
        return fetch_return_summary(&tx, &ret_id);
    }

    let return_id = new_id();
    let approval_id = authorize_restricted_action(
        &tx,
        &ctx,
        input.manager_approval_id.as_deref(),
        "POS_RETURN",
        "sales_return",
        &return_id,
    )?;

    let orig_sale: Option<(String, String, Option<String>, String)> = tx
        .query_row(
            "SELECT invoice_no, location_id, customer_id, price_tier FROM sales WHERE id = ?1",
            params![input.original_sale_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((orig_invoice_no, orig_loc, orig_customer_id, orig_tier)) = orig_sale else {
        return Err(AppError::NotFound("Original sale not found".into()));
    };
    if orig_loc != ctx.location_id {
        return Err(AppError::Forbidden("pos.return (sale belongs to another location)".into()));
    }

    // Open cash session (needed if cash refund or exchange cash payment occurs)
    let open_shift: Option<String> = tx
        .query_row(
            "SELECT id FROM cash_sessions WHERE location_id = ?1 AND status = 'OPEN'",
            params![ctx.location_id],
            |r| r.get(0),
        )
        .optional()?;

    let mut return_credit: i64 = 0;
    struct PlannedReturnLine {
        orig_item_id: String,
        variant_id: String,
        sku: String,
        qty: i64,
        unit_cost: i64,
        unit_refund: i64,
        line_refund: i64,
        restock: bool,
    }
    let mut planned: Vec<PlannedReturnLine> = Vec::with_capacity(input.items.len());

    for item in &input.items {
        let row: Option<(String, String, String, i64, i64, i64, i64, i64)> = tx
            .query_row(
                "SELECT si.sale_id, si.variant_id, si.sku, si.qty, si.unit_cost_paisa, si.line_net_paisa,
                        COALESCE((SELECT SUM(ri.qty) FROM sales_return_items ri WHERE ri.original_sale_item_id = si.id), 0),
                        COALESCE((SELECT SUM(ri.line_refund_paisa) FROM sales_return_items ri WHERE ri.original_sale_item_id = si.id), 0)
                 FROM sale_items si WHERE si.id = ?1",
                params![item.original_sale_item_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
            )
            .optional()?;
        let Some((sale_id, variant_id, sku, sold_qty, unit_cost, line_net, ret_qty, ret_paisa)) = row else {
            return Err(AppError::NotFound("Original sale line not found".into()));
        };
        if sale_id != input.original_sale_id {
            return Err(AppError::Validation("Sale line does not belong to this invoice".into()));
        }
        let remaining_qty = sold_qty - ret_qty;
        if item.qty > remaining_qty {
            return Err(AppError::Validation(format!(
                "Cannot return {} of SKU {sku}; only {remaining_qty} remaining",
                item.qty
            )));
        }
        let remaining_paisa = line_net - ret_paisa;
        let line_refund = if item.qty == remaining_qty {
            remaining_paisa
        } else {
            ((remaining_paisa as i128) * (item.qty as i128) / (remaining_qty as i128)) as i64
        };
        let unit_refund = line_refund / item.qty;
        return_credit += line_refund;

        planned.push(PlannedReturnLine {
            orig_item_id: item.original_sale_item_id.clone(),
            variant_id,
            sku,
            qty: item.qty,
            unit_cost,
            unit_refund,
            line_refund,
            restock: item.restock_flag,
        });
    }

    // Handle optional exchange replacement items
    let mut exchange_sale_id: Option<String> = None;
    let mut exchange_invoice_no: Option<String> = None;
    let mut refund_total_paisa = return_credit;

    let now = utc_now_iso();
    let return_no = next_document_no(&tx, &ctx.location_id, "RET")?;

    if return_type == "EXCHANGE" {
        struct ExLine {
            variant_id: String,
            sku: String,
            name: String,
            size: String,
            colour: String,
            qty: i64,
            unit_price: i64,
            unit_cost: i64,
            gross: i64,
        }
        let mut ex_lines: Vec<ExLine> = Vec::with_capacity(input.exchange_items.len());
        let mut ex_total: i64 = 0;

        for ex in &input.exchange_items {
            let row = tx
                .query_row(
                    "SELECT v.sku, p.name, v.size, v.colour, v.cost_price_paisa, v.retail_price_paisa,
                            v.wholesale_price_paisa, (v.is_active = 1 AND p.is_active = 1)
                     FROM product_variants v JOIN products p ON p.id = v.product_id WHERE v.id = ?1",
                    params![ex.variant_id],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                            r.get::<_, String>(3)?,
                            r.get::<_, i64>(4)?,
                            r.get::<_, i64>(5)?,
                            r.get::<_, i64>(6)?,
                            r.get::<_, i64>(7)?,
                        ))
                    },
                )
                .optional()?;
            let Some((sku, name, size, colour, cost, retail, wholesale, active)) = row else {
                return Err(AppError::NotFound("Replacement SKU not found".into()));
            };
            if active != 1 {
                return Err(AppError::Validation(format!("Replacement SKU {sku} is inactive")));
            }
            let unit_price = if orig_tier == "WHOLESALE" { wholesale } else { retail };
            let gross = ((ex.qty as i128) * (unit_price as i128)) as i64;
            if gross > MAX_MONEY_PAISA {
                return Err(AppError::Validation("Exchange amount too large".into()));
            }
            ex_total += gross;
            ex_lines.push(ExLine {
                variant_id: ex.variant_id.clone(),
                sku,
                name,
                size,
                colour,
                qty: ex.qty,
                unit_price,
                unit_cost: cost,
                gross,
            });
        }

        // Net settlement:
        // - If ex_total > return_credit: customer pays (ex_total - return_credit) via exchange_payments; refunds must be empty.
        // - If return_credit > ex_total: store refunds (return_credit - ex_total) via refunds; exchange_payments must be empty.
        // - If equal: both empty.
        let diff = ex_total - return_credit;
        if diff > 0 {
            if !refunds.is_empty() {
                return Err(AppError::Validation("No refund is due when replacement items cost more".into()));
            }
            let paid: i64 = ex_payments.iter().map(|p| p.1).sum();
            if paid != diff {
                return Err(AppError::Validation(format!(
                    "Customer must pay difference of {} (paid {})",
                    format_pkr(diff),
                    format_pkr(paid)
                )));
            }
            refund_total_paisa = 0;
        } else if diff < 0 {
            if !ex_payments.is_empty() {
                return Err(AppError::Validation("No additional customer payment is needed".into()));
            }
            refund_total_paisa = -diff;
            let ref_sum: i64 = refunds.iter().map(|r| r.1).sum();
            if ref_sum != refund_total_paisa {
                return Err(AppError::Validation(format!(
                    "Refund lines must total {} (got {})",
                    format_pkr(refund_total_paisa),
                    format_pkr(ref_sum)
                )));
            }
        } else {
            if !refunds.is_empty() || !ex_payments.is_empty() {
                return Err(AppError::Validation("Even exchange requires zero payment or refund".into()));
            }
            refund_total_paisa = 0;
        }

        // Create linked exchange sale for replacement items (with credit treated as invoice discount if <= ex_total,
        // or exact replacement sale when diff >= 0; for clean accounting, record replacement sale at ex_total
        // with credit_applied = min(return_credit, ex_total) as invoice_discount_paisa? Wait: sales.total_paisa > 0 CHECK!
        // When diff <= 0, customer paid 0 new money for the replacement sale -> let's only create an exchange sale
        // when diff > 0 OR deduct stock directly with EXCHANGE_OUT movement if diff <= 0!).
        if diff > 0 {
            let Some(shift_id) = open_shift.as_deref() else {
                return Err(AppError::Validation(
                    "Open a cash shift before accepting an exchange balance payment".into(),
                ));
            };
            let ex_sale_id = new_id();
            let ex_inv_no = next_document_no(&tx, &ctx.location_id, "INV")?;
            let ex_cost: i64 = ex_lines.iter().map(|l| l.qty * l.unit_cost).sum();
            let credit_used = return_credit;
            tx.execute(
                "INSERT INTO sales (
                    id, invoice_no, client_request_id, location_id, device_id, cash_session_id, cashier_user_id,
                    customer_id, price_tier, gross_paisa, line_discount_paisa, invoice_discount_paisa, total_paisa,
                    total_cost_paisa, change_paisa, discount_approval_id, notes, sold_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 0, ?11, ?12, ?13, 0, ?14, ?15, ?16)",
                params![
                    ex_sale_id,
                    ex_inv_no,
                    format!("ex-{}", request_id),
                    ctx.location_id,
                    device_id,
                    shift_id,
                    ctx.user_id,
                    orig_customer_id,
                    orig_tier,
                    ex_total,
                    credit_used,
                    diff,
                    ex_cost,
                    approval_id,
                    format!("Exchange for {orig_invoice_no} ({return_no})"),
                    now
                ],
            )?;
            let weights: Vec<i64> = ex_lines.iter().map(|l| l.gross).collect();
            let allocs = allocate_proportionally(credit_used, &weights);
            for (idx, l) in ex_lines.iter().enumerate() {
                tx.execute(
                    "INSERT INTO sale_items (
                        id, sale_id, line_no, variant_id, sku, product_name, size, colour, qty,
                        unit_price_paisa, unit_cost_paisa, line_discount_paisa, invoice_discount_alloc_paisa, line_net_paisa
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0, ?12, ?13)",
                    params![
                        new_id(),
                        ex_sale_id,
                        (idx + 1) as i64,
                        l.variant_id,
                        l.sku,
                        l.name,
                        l.size,
                        l.colour,
                        l.qty,
                        l.unit_price,
                        l.unit_cost,
                        allocs[idx],
                        l.gross - allocs[idx]
                    ],
                )?;
                apply_movement(
                    &tx,
                    &MovementInput {
                        location_id: &ctx.location_id,
                        variant_id: &l.variant_id,
                        bucket: StockBucket::OnHand,
                        movement_type: movement_types::SALE_OUT,
                        qty_delta: -l.qty,
                        unit_cost_paisa: l.unit_cost,
                        reference_type: "SALE",
                        reference_id: &ex_sale_id,
                        reference_no: &ex_inv_no,
                        notes: &reason,
                        created_by: &ctx.user_id,
                        device_id,
                        allow_negative: false,
                    },
                )?;
            }
            for (method, amt, reference) in &ex_payments {
                tx.execute(
                    "INSERT INTO sale_payments (id, sale_id, location_id, cash_session_id, method, amount_paisa, tendered_paisa, reference_no, paid_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8)",
                    params![new_id(), ex_sale_id, ctx.location_id, shift_id, method, amt, reference, now],
                )?;
            }
            exchange_sale_id = Some(ex_sale_id);
            exchange_invoice_no = Some(ex_inv_no);
        } else {
            for l in &ex_lines {
                apply_movement(
                    &tx,
                    &MovementInput {
                        location_id: &ctx.location_id,
                        variant_id: &l.variant_id,
                        bucket: StockBucket::OnHand,
                        movement_type: "EXCHANGE_OUT",
                        qty_delta: -l.qty,
                        unit_cost_paisa: l.unit_cost,
                        reference_type: "SALES_RETURN",
                        reference_id: &return_id,
                        reference_no: &return_no,
                        notes: &reason,
                        created_by: &ctx.user_id,
                        device_id,
                        allow_negative: false,
                    },
                )?;
            }
        }
    } else {
        // Pure RETURN: refunds must equal refund_total_paisa
        let ref_sum: i64 = refunds.iter().map(|r| r.1).sum();
        if ref_sum != refund_total_paisa {
            return Err(AppError::Validation(format!(
                "Refund lines must total {} (got {})",
                format_pkr(refund_total_paisa),
                format_pkr(ref_sum)
            )));
        }
    }

    // Check cash drawer if any CASH refund
    let cash_refund_amt: i64 = refunds
        .iter()
        .filter(|r| r.0 == "CASH")
        .map(|r| r.1)
        .sum();
    if cash_refund_amt > 0 {
        let Some(shift_id) = open_shift.as_deref() else {
            return Err(AppError::Validation(
                "Open a cash shift before issuing a cash refund".into(),
            ));
        };
        let avail = expected_cash(&tx, shift_id)?;
        if cash_refund_amt > avail {
            return Err(AppError::Validation(format!(
                "Cash drawer only holds {}; cannot refund {}",
                format_pkr(avail),
                format_pkr(cash_refund_amt)
            )));
        }
    }

    tx.execute(
        "INSERT INTO sales_returns (
            id, return_no, client_request_id, original_sale_id, location_id, cash_session_id,
            cashier_user_id, manager_approval_id, return_type, reason, refund_total_paisa,
            exchange_sale_id, returned_at, device_id
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            return_id,
            return_no,
            request_id,
            input.original_sale_id,
            ctx.location_id,
            open_shift,
            ctx.user_id,
            approval_id,
            return_type,
            reason,
            refund_total_paisa,
            exchange_sale_id,
            now,
            device_id
        ],
    )?;

    for line in &planned {
        tx.execute(
            "INSERT INTO sales_return_items (
                id, sales_return_id, original_sale_item_id, variant_id, qty, unit_refund_paisa, line_refund_paisa, restock_flag
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                new_id(),
                return_id,
                line.orig_item_id,
                line.variant_id,
                line.qty,
                line.unit_refund,
                line.line_refund,
                line.restock as i64
            ],
        )?;

        if line.restock {
            apply_movement(
                &tx,
                &MovementInput {
                    location_id: &ctx.location_id,
                    variant_id: &line.variant_id,
                    bucket: StockBucket::OnHand,
                    movement_type: movement_types::RETURN_IN,
                    qty_delta: line.qty,
                    unit_cost_paisa: line.unit_cost,
                    reference_type: "SALES_RETURN",
                    reference_id: &return_id,
                    reference_no: &return_no,
                    notes: &reason,
                    created_by: &ctx.user_id,
                    device_id,
                    allow_negative: false,
                },
            )?;
        }
    }

    for (method, amt, reference) in &refunds {
        let sess = if method == "CASH" { open_shift.as_deref() } else { None };
        tx.execute(
            "INSERT INTO return_refunds (id, sales_return_id, location_id, cash_session_id, method, amount_paisa, reference_no, refunded_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![new_id(), return_id, ctx.location_id, sess, method, amt, reference, now],
        )?;
    }

    let after = json!({
        "returnNo": return_no,
        "originalInvoiceNo": orig_invoice_no,
        "returnType": return_type,
        "reason": reason,
        "refundTotalPaisa": refund_total_paisa,
        "exchangeInvoiceNo": exchange_invoice_no,
        "items": planned.iter().map(|l| json!({ "sku": l.sku, "qty": l.qty, "restock": l.restock })).collect::<Vec<_>>(),
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: approval_id.as_deref(),
            action: "SALES_RETURN_CREATED",
            entity_type: "sales_return",
            entity_id: &return_id,
            before: None,
            after: Some(&after),
        },
    )?;

    tx.commit()?;
    fetch_return_summary(conn, &return_id)
}

fn fetch_return_summary(conn: &Connection, return_id: &str) -> AppResult<SalesReturnSummaryDto> {
    conn.query_row(
        "SELECT sr.id, sr.return_no, s.invoice_no, sr.return_type, sr.reason, sr.refund_total_paisa,
                es.invoice_no, u.full_name, sr.returned_at
         FROM sales_returns sr
         JOIN sales s ON s.id = sr.original_sale_id
         JOIN users u ON u.id = sr.cashier_user_id
         LEFT JOIN sales es ON es.id = sr.exchange_sale_id
         WHERE sr.id = ?1",
        params![return_id],
        |r| {
            Ok(SalesReturnSummaryDto {
                id: r.get(0)?,
                return_no: r.get(1)?,
                original_invoice_no: r.get(2)?,
                return_type: r.get(3)?,
                reason: r.get(4)?,
                refund_total_paisa: r.get(5)?,
                exchange_invoice_no: r.get(6)?,
                cashier_name: r.get(7)?,
                returned_at: r.get(8)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Sales return not found".into()))
}
