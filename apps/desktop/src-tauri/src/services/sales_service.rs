//! POS checkout, split payments, receipts and sales history.
//!
//! A sale, its lines, its payments, its stock movements and its audit entry are written in ONE
//! SQLite transaction. Prices and costs always come from the catalog (never from the client),
//! and completed sales are immutable (engine-level triggers). A retried checkout carrying the
//! same `client_request_id` returns the original invoice instead of creating a second one.

use std::collections::HashSet;

use rusqlite::{params, params_from_iter, types::Value, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::audit::{record_audit, AuditEntry};
use crate::auth::{authenticate_session, require_permission, AuthContext};
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::money::format_pkr;
use crate::services::common::{
    authorize_restricted_action, check_money, check_qty, has_perm, like_terms, next_document_no,
    page_bounds, require_text, MAX_MONEY_PAISA,
};
use crate::services::inventory_service::{apply_movement, movement_types, MovementInput, StockBucket};
use crate::services::settings_service::load_receipt_settings;

pub const MAX_SALE_LINES: usize = 200;
pub const MAX_PAYMENT_LINES: usize = 8;
pub const PAYMENT_METHODS: &[&str] = &["CASH", "BANK_TRANSFER", "CARD", "JAZZCASH", "EASYPAISA"];

fn method_label(method: &str) -> &'static str {
    match method {
        "CASH" => "Cash",
        "BANK_TRANSFER" => "Bank Transfer",
        "CARD" => "Debit/Credit Card",
        "JAZZCASH" => "JazzCash",
        "EASYPAISA" => "Easypaisa",
        _ => "Payment",
    }
}

// ---------------------------------------------------------------------------------------------
// DTOs
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutLineInput {
    pub variant_id: String,
    pub qty: i64,
    pub line_discount_paisa: i64,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutPaymentInput {
    pub method: String,
    /// Amount applied to the invoice.
    pub amount_paisa: i64,
    /// Cash handed over by the customer (cash only). Defaults to `amount_paisa`.
    pub tendered_paisa: Option<i64>,
    pub reference_no: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutInput {
    pub client_request_id: String,
    pub customer_id: Option<String>,
    pub price_tier: String,
    pub lines: Vec<CheckoutLineInput>,
    pub invoice_discount_paisa: i64,
    pub payments: Vec<CheckoutPaymentInput>,
    pub notes: Option<String>,
    pub manager_approval_id: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptLineDto {
    pub line_no: i64,
    pub sku: String,
    pub name: String,
    pub size: String,
    pub colour: String,
    pub qty: i64,
    pub unit_price_paisa: i64,
    pub line_discount_paisa: i64,
    /// qty × unit price − line discount (before the invoice-level discount).
    pub line_total_paisa: i64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptPaymentDto {
    pub method: String,
    pub method_label: String,
    pub amount_paisa: i64,
    pub tendered_paisa: i64,
    pub reference_no: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptDto {
    pub sale_id: String,
    pub invoice_no: String,
    pub sold_at: String,
    pub location_code: String,
    pub location_name: String,
    pub store_name: String,
    pub address: String,
    pub phone: String,
    pub footer: String,
    pub paper_width_mm: i64,
    pub auto_print: bool,
    pub cashier_name: String,
    pub customer_name: Option<String>,
    pub customer_phone: Option<String>,
    pub price_tier: String,
    pub lines: Vec<ReceiptLineDto>,
    pub gross_paisa: i64,
    pub line_discount_paisa: i64,
    pub invoice_discount_paisa: i64,
    pub total_paisa: i64,
    pub payments: Vec<ReceiptPaymentDto>,
    pub change_paisa: i64,
    pub notes: String,
    /// How many times a receipt for this sale has already been printed.
    pub print_count: i64,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SaleListFilter {
    pub search: Option<String>,
    pub session_id: Option<String>,
    pub from_utc: Option<String>,
    pub to_utc: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleSummaryDto {
    pub id: String,
    pub invoice_no: String,
    pub sold_at: String,
    pub cashier_name: String,
    pub customer_name: Option<String>,
    pub total_paisa: i64,
    pub item_count: i64,
    pub payment_methods: Vec<String>,
    pub print_count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalePage {
    pub items: Vec<SaleSummaryDto>,
    pub total: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptPrintDto {
    pub is_reprint: bool,
    pub print_number: i64,
}

// ---------------------------------------------------------------------------------------------
// Pure helpers
// ---------------------------------------------------------------------------------------------

/// Splits `total` across `weights` proportionally using only integer arithmetic (largest
/// remainder method). The result always sums to exactly `total`, and no share exceeds its
/// weight provided `total <= sum(weights)`.
pub fn allocate_proportionally(total: i64, weights: &[i64]) -> Vec<i64> {
    let sum: i128 = weights.iter().map(|w| *w as i128).sum();
    if total <= 0 || sum <= 0 {
        return vec![0; weights.len()];
    }
    let mut shares: Vec<i64> = Vec::with_capacity(weights.len());
    let mut remainders: Vec<(i128, usize)> = Vec::with_capacity(weights.len());
    for (i, w) in weights.iter().enumerate() {
        let product = (total as i128) * (*w as i128);
        shares.push((product / sum) as i64);
        remainders.push((product % sum, i));
    }
    let mut leftover = total - shares.iter().sum::<i64>();
    remainders.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, idx) in remainders {
        if leftover == 0 {
            break;
        }
        shares[idx] += 1;
        leftover -= 1;
    }
    shares
}

struct PricedLine {
    variant_id: String,
    sku: String,
    name: String,
    size: String,
    colour: String,
    qty: i64,
    unit_price: i64,
    unit_cost: i64,
    line_discount: i64,
    gross: i64,
    line_total: i64,
}

struct CleanPayment {
    method: String,
    amount: i64,
    tendered: i64,
    reference: String,
}

fn clean_payments(input: &[CheckoutPaymentInput]) -> AppResult<Vec<CleanPayment>> {
    if input.is_empty() {
        return Err(AppError::Validation("Add at least one payment".into()));
    }
    if input.len() > MAX_PAYMENT_LINES {
        return Err(AppError::Validation(format!(
            "A sale can have at most {MAX_PAYMENT_LINES} payment lines"
        )));
    }
    let mut out = Vec::with_capacity(input.len());
    for p in input {
        let method = p.method.trim().to_uppercase();
        if !PAYMENT_METHODS.contains(&method.as_str()) {
            return Err(AppError::Validation(format!("Unknown payment method '{method}'")));
        }
        if p.amount_paisa <= 0 {
            return Err(AppError::Validation("Payment amount must be greater than zero".into()));
        }
        check_money("Payment amount", p.amount_paisa)?;
        let tendered = p.tendered_paisa.unwrap_or(p.amount_paisa);
        check_money("Amount received", tendered)?;
        let reference = require_text("Payment reference", p.reference_no.as_deref().unwrap_or(""), 0, 60)?;
        if method == "CASH" {
            if tendered < p.amount_paisa {
                return Err(AppError::Validation(
                    "Cash received is less than the cash amount applied".into(),
                ));
            }
        } else {
            if tendered != p.amount_paisa {
                return Err(AppError::Validation(format!(
                    "{} payments must be for the exact amount (no change)",
                    method_label(&method)
                )));
            }
            if reference.chars().count() < 3 {
                return Err(AppError::Validation(format!(
                    "{} payment needs a reference / transaction number",
                    method_label(&method)
                )));
            }
        }
        out.push(CleanPayment {
            method,
            amount: p.amount_paisa,
            tendered,
            reference,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// Checkout
// ---------------------------------------------------------------------------------------------

pub fn checkout(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: CheckoutInput,
) -> AppResult<ReceiptDto> {
    let ctx = require_permission(conn, session_token, "pos.checkout")?;

    // ---- Static validation (no database access) ----
    let request_id = require_text("Request ID", &input.client_request_id, 8, 64)?;
    let tier = input.price_tier.trim().to_uppercase();
    if !matches!(tier.as_str(), "RETAIL" | "WHOLESALE") {
        return Err(AppError::Validation("Price tier must be RETAIL or WHOLESALE".into()));
    }
    if tier == "WHOLESALE" && !has_perm(&ctx, "pos.wholesale") {
        return Err(AppError::Forbidden("pos.wholesale".into()));
    }
    let notes = require_text("Notes", input.notes.as_deref().unwrap_or(""), 0, 300)?;

    if input.lines.is_empty() {
        return Err(AppError::Validation("Add at least one item to the sale".into()));
    }
    if input.lines.len() > MAX_SALE_LINES {
        return Err(AppError::Validation(format!(
            "A sale can have at most {MAX_SALE_LINES} lines"
        )));
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for line in &input.lines {
        if !seen.insert(line.variant_id.as_str()) {
            return Err(AppError::Validation("Each SKU may appear only once per sale".into()));
        }
        check_qty("Quantity", line.qty, 1)?;
        check_money("Line discount", line.line_discount_paisa)?;
    }
    check_money("Invoice discount", input.invoice_discount_paisa)?;
    let payments = clean_payments(&input.payments)?;

    // ---- Everything below is one atomic transaction ----
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

    // Idempotent replay: same request returns the original invoice.
    let existing: Option<(String, String, String)> = tx
        .query_row(
            "SELECT id, location_id, cashier_user_id FROM sales WHERE client_request_id = ?1",
            params![request_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    if let Some((sale_id, location_id, cashier_id)) = existing {
        if location_id == ctx.location_id && cashier_id == ctx.user_id {
            return build_receipt(&tx, &sale_id);
        }
        return Err(AppError::Conflict("This request ID belongs to a different sale".into()));
    }

    // Open shift owned by this cashier.
    let shift: Option<(String, String, String)> = tx
        .query_row(
            "SELECT s.id, s.cashier_user_id, u.full_name
             FROM cash_sessions s JOIN users u ON u.id = s.cashier_user_id
             WHERE s.location_id = ?1 AND s.status = 'OPEN'",
            params![ctx.location_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((cash_session_id, shift_cashier, shift_cashier_name)) = shift else {
        return Err(AppError::Validation(
            "Open a cash shift before selling".into(),
        ));
    };
    if shift_cashier != ctx.user_id {
        return Err(AppError::Validation(format!(
            "The open shift at this location belongs to {shift_cashier_name}. Close it (or sign in as that cashier) before selling."
        )));
    }

    // Customer (optional).
    let customer_id = input
        .customer_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if let Some(cid) = &customer_id {
        let active: Option<i64> = tx
            .query_row("SELECT is_active FROM customers WHERE id = ?1", params![cid], |r| r.get(0))
            .optional()?;
        match active {
            None => return Err(AppError::NotFound("Customer not found".into())),
            Some(0) => return Err(AppError::Validation("Customer is inactive".into())),
            Some(_) => {}
        }
    }

    // Price every line from the catalog.
    let mut priced: Vec<PricedLine> = Vec::with_capacity(input.lines.len());
    for line in &input.lines {
        let row = tx
            .query_row(
                "SELECT v.sku, p.name, v.size, v.colour, v.cost_price_paisa, v.retail_price_paisa,
                        v.wholesale_price_paisa, (v.is_active = 1 AND p.is_active = 1)
                 FROM product_variants v JOIN products p ON p.id = v.product_id
                 WHERE v.id = ?1",
                params![line.variant_id],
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
            return Err(AppError::NotFound(format!("SKU {} not found", line.variant_id)));
        };
        if active != 1 {
            return Err(AppError::Validation(format!("SKU {sku} is inactive and cannot be sold")));
        }
        let unit_price = if tier == "WHOLESALE" { wholesale } else { retail };
        if unit_price <= 0 {
            return Err(AppError::Validation(format!(
                "SKU {sku} has no {} price set",
                tier.to_lowercase()
            )));
        }
        let gross_wide = (line.qty as i128) * (unit_price as i128);
        if gross_wide > MAX_MONEY_PAISA as i128 {
            return Err(AppError::Validation(format!("Line amount for SKU {sku} is too large")));
        }
        let gross = gross_wide as i64;
        if line.line_discount_paisa > gross {
            return Err(AppError::Validation(format!(
                "Discount on SKU {sku} cannot exceed the line amount"
            )));
        }
        priced.push(PricedLine {
            variant_id: line.variant_id.clone(),
            sku,
            name,
            size,
            colour,
            qty: line.qty,
            unit_price,
            unit_cost: cost,
            line_discount: line.line_discount_paisa,
            gross,
            line_total: gross - line.line_discount_paisa,
        });
    }

    // Totals (integer paisa only).
    let gross_wide: i128 = priced.iter().map(|l| l.gross as i128).sum();
    if gross_wide > MAX_MONEY_PAISA as i128 {
        return Err(AppError::Validation("Sale total is too large".into()));
    }
    let gross_total = gross_wide as i64;
    let line_discount_total: i64 = priced.iter().map(|l| l.line_discount).sum();
    let subtotal = gross_total - line_discount_total;
    let invoice_discount = input.invoice_discount_paisa;
    if invoice_discount > subtotal {
        return Err(AppError::Validation(
            "Invoice discount cannot exceed the sale amount".into(),
        ));
    }
    let total = subtotal - invoice_discount;
    if total <= 0 {
        return Err(AppError::Validation("Sale total must be greater than zero".into()));
    }
    let total_cost_wide: i128 = priced.iter().map(|l| (l.qty as i128) * (l.unit_cost as i128)).sum();
    let total_cost = i64::try_from(total_cost_wide)
        .map_err(|_| AppError::Validation("Sale cost is too large".into()))?;

    // Discount authority: beyond the role's cap a manager must approve (managers themselves
    // are exempt because they hold the approval authority).
    let sale_id = new_id();
    let total_discount = line_discount_total + invoice_discount;
    let exceeds_cap = (total_discount as i128) * 10_000 > (ctx.max_discount_bps as i128) * (gross_total as i128);
    let approval_id = if total_discount > 0 && exceeds_cap {
        authorize_restricted_action(
            &tx,
            &ctx,
            input.manager_approval_id.as_deref(),
            "POS_DISCOUNT",
            "sale",
            &sale_id,
        )?
    } else {
        None
    };

    // Payments must settle the invoice exactly.
    let applied: i64 = payments.iter().map(|p| p.amount).sum();
    if applied != total {
        return Err(AppError::Validation(format!(
            "Payments total {} but the invoice total is {}",
            format_pkr(applied),
            format_pkr(total)
        )));
    }
    let change: i64 = payments.iter().map(|p| p.tendered - p.amount).sum();

    // Persist.
    let invoice_no = next_document_no(&tx, &ctx.location_id, "INV")?;
    let now = utc_now_iso();
    tx.execute(
        "INSERT INTO sales (
            id, invoice_no, client_request_id, location_id, device_id, cash_session_id, cashier_user_id,
            customer_id, price_tier, gross_paisa, line_discount_paisa, invoice_discount_paisa, total_paisa,
            total_cost_paisa, change_paisa, discount_approval_id, notes, sold_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            sale_id,
            invoice_no,
            request_id,
            ctx.location_id,
            device_id,
            cash_session_id,
            ctx.user_id,
            customer_id,
            tier,
            gross_total,
            line_discount_total,
            invoice_discount,
            total,
            total_cost,
            change,
            approval_id,
            notes,
            now
        ],
    )?;

    let weights: Vec<i64> = priced.iter().map(|l| l.line_total).collect();
    let allocations = allocate_proportionally(invoice_discount, &weights);
    for (idx, line) in priced.iter().enumerate() {
        let alloc = allocations[idx];
        tx.execute(
            "INSERT INTO sale_items (
                id, sale_id, line_no, variant_id, sku, product_name, size, colour, qty, unit_price_paisa,
                unit_cost_paisa, line_discount_paisa, invoice_discount_alloc_paisa, line_net_paisa
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                new_id(),
                sale_id,
                (idx + 1) as i64,
                line.variant_id,
                line.sku,
                line.name,
                line.size,
                line.colour,
                line.qty,
                line.unit_price,
                line.unit_cost,
                line.line_discount,
                alloc,
                line.line_total - alloc
            ],
        )?;

        apply_movement(
            &tx,
            &MovementInput {
                location_id: &ctx.location_id,
                variant_id: &line.variant_id,
                bucket: StockBucket::OnHand,
                movement_type: movement_types::SALE_OUT,
                qty_delta: -line.qty,
                unit_cost_paisa: line.unit_cost,
                reference_type: "SALE",
                reference_id: &sale_id,
                reference_no: &invoice_no,
                notes: "",
                created_by: &ctx.user_id,
                device_id,
                allow_negative: false,
            },
        )?;
    }

    for p in &payments {
        tx.execute(
            "INSERT INTO sale_payments (id, sale_id, location_id, cash_session_id, method, amount_paisa, tendered_paisa, reference_no, paid_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![new_id(), sale_id, ctx.location_id, cash_session_id, p.method, p.amount, p.tendered, p.reference, now],
        )?;
    }

    let after = json!({
        "invoiceNo": invoice_no,
        "cashSessionId": cash_session_id,
        "customerId": customer_id,
        "priceTier": tier,
        "grossPaisa": gross_total,
        "lineDiscountPaisa": line_discount_total,
        "invoiceDiscountPaisa": invoice_discount,
        "totalPaisa": total,
        "changePaisa": change,
        "lines": priced.iter().map(|l| json!({
            "sku": l.sku, "qty": l.qty, "unitPricePaisa": l.unit_price, "lineDiscountPaisa": l.line_discount
        })).collect::<Vec<_>>(),
        "payments": payments.iter().map(|p| json!({
            "method": p.method, "amountPaisa": p.amount, "tenderedPaisa": p.tendered, "reference": p.reference
        })).collect::<Vec<_>>(),
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: approval_id.as_deref(),
            action: "SALE_COMPLETED",
            entity_type: "sale",
            entity_id: &sale_id,
            before: None,
            after: Some(&after),
        },
    )?;

    tx.commit()?;
    build_receipt(conn, &sale_id)
}

// ---------------------------------------------------------------------------------------------
// Receipts and history
// ---------------------------------------------------------------------------------------------

pub fn build_receipt(conn: &Connection, sale_id: &str) -> AppResult<ReceiptDto> {
    #[allow(clippy::type_complexity)]
    let head = conn
        .query_row(
            "SELECT s.invoice_no, s.sold_at, s.location_id, l.code, l.name, u.full_name, c.name, c.phone,
                    s.price_tier, s.gross_paisa, s.line_discount_paisa, s.invoice_discount_paisa,
                    s.total_paisa, s.change_paisa, s.notes,
                    (SELECT COUNT(*) FROM sale_receipt_prints rp WHERE rp.sale_id = s.id)
             FROM sales s
             JOIN locations l ON l.id = s.location_id
             JOIN users u ON u.id = s.cashier_user_id
             LEFT JOIN customers c ON c.id = s.customer_id
             WHERE s.id = ?1",
            params![sale_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                    r.get::<_, String>(8)?,
                    r.get::<_, i64>(9)?,
                    r.get::<_, i64>(10)?,
                    r.get::<_, i64>(11)?,
                    r.get::<_, i64>(12)?,
                    r.get::<_, i64>(13)?,
                    r.get::<_, String>(14)?,
                    r.get::<_, i64>(15)?,
                ))
            },
        )
        .optional()?;
    let Some((
        invoice_no,
        sold_at,
        location_id,
        location_code,
        location_name,
        cashier_name,
        customer_name,
        customer_phone,
        price_tier,
        gross_paisa,
        line_discount_paisa,
        invoice_discount_paisa,
        total_paisa,
        change_paisa,
        notes,
        print_count,
    )) = head
    else {
        return Err(AppError::NotFound("Sale not found".into()));
    };

    let mut line_stmt = conn.prepare(
        "SELECT line_no, sku, product_name, size, colour, qty, unit_price_paisa, line_discount_paisa
         FROM sale_items WHERE sale_id = ?1 ORDER BY line_no",
    )?;
    let lines = line_stmt
        .query_map(params![sale_id], |r| {
            let qty: i64 = r.get(5)?;
            let unit: i64 = r.get(6)?;
            let disc: i64 = r.get(7)?;
            Ok(ReceiptLineDto {
                line_no: r.get(0)?,
                sku: r.get(1)?,
                name: r.get(2)?,
                size: r.get(3)?,
                colour: r.get(4)?,
                qty,
                unit_price_paisa: unit,
                line_discount_paisa: disc,
                line_total_paisa: qty * unit - disc,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut pay_stmt = conn.prepare(
        "SELECT method, amount_paisa, tendered_paisa, reference_no
         FROM sale_payments WHERE sale_id = ?1 ORDER BY rowid",
    )?;
    let payments = pay_stmt
        .query_map(params![sale_id], |r| {
            let method: String = r.get(0)?;
            Ok(ReceiptPaymentDto {
                method_label: method_label(&method).to_string(),
                method,
                amount_paisa: r.get(1)?,
                tendered_paisa: r.get(2)?,
                reference_no: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let settings = load_receipt_settings(conn, &location_id)?;
    Ok(ReceiptDto {
        sale_id: sale_id.to_string(),
        invoice_no,
        sold_at,
        location_code,
        location_name,
        store_name: settings.store_name,
        address: settings.address,
        phone: settings.phone,
        footer: settings.footer,
        paper_width_mm: settings.paper_width_mm,
        auto_print: settings.auto_print,
        cashier_name,
        customer_name,
        customer_phone,
        price_tier,
        lines,
        gross_paisa,
        line_discount_paisa,
        invoice_discount_paisa,
        total_paisa,
        payments,
        change_paisa,
        notes,
        print_count,
    })
}

fn require_sales_access(conn: &Connection, session_token: &str) -> AppResult<AuthContext> {
    let ctx = authenticate_session(conn, session_token)?;
    if !has_perm(&ctx, "pos.checkout") && !has_perm(&ctx, "sales.view") {
        return Err(AppError::Forbidden("sales.view".into()));
    }
    Ok(ctx)
}

/// A user may open a sale from their own location; cashiers only see their own sales unless
/// they also hold `sales.view`.
fn authorize_sale_access(conn: &Connection, ctx: &AuthContext, sale_id: &str) -> AppResult<()> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT location_id, cashier_user_id FROM sales WHERE id = ?1",
            params![sale_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((location_id, cashier_id)) = row else {
        return Err(AppError::NotFound("Sale not found".into()));
    };
    if location_id != ctx.location_id {
        return Err(AppError::Forbidden("sales.view (other location)".into()));
    }
    if cashier_id != ctx.user_id && !has_perm(ctx, "sales.view") {
        return Err(AppError::Forbidden("sales.view".into()));
    }
    Ok(())
}

pub fn get_receipt(conn: &Connection, session_token: &str, sale_id: &str) -> AppResult<ReceiptDto> {
    let ctx = require_sales_access(conn, session_token)?;
    authorize_sale_access(conn, &ctx, sale_id)?;
    build_receipt(conn, sale_id)
}

pub fn list_sales(conn: &Connection, session_token: &str, filter: SaleListFilter) -> AppResult<SalePage> {
    let ctx = require_sales_access(conn, session_token)?;
    let (limit, offset) = page_bounds(filter.limit, filter.offset, 50, 200);

    let mut where_sql = String::from(" WHERE s.location_id = ?");
    let mut values: Vec<Value> = vec![Value::Text(ctx.location_id.clone())];
    if !has_perm(&ctx, "sales.view") {
        where_sql.push_str(" AND s.cashier_user_id = ?");
        values.push(Value::Text(ctx.user_id.clone()));
    }
    let mut push_text = |clause: &str, v: &Option<String>, where_sql: &mut String| {
        if let Some(val) = v.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            where_sql.push_str(clause);
            values.push(Value::Text(val.to_string()));
        }
    };
    push_text(" AND s.cash_session_id = ?", &filter.session_id, &mut where_sql);
    push_text(" AND s.sold_at >= ?", &filter.from_utc, &mut where_sql);
    push_text(" AND s.sold_at < ?", &filter.to_utc, &mut where_sql);
    for term in like_terms(filter.search.as_deref()) {
        where_sql.push_str(
            " AND (s.invoice_no LIKE ? ESCAPE '\\' OR c.name LIKE ? ESCAPE '\\' OR c.phone LIKE ? ESCAPE '\\')",
        );
        for _ in 0..3 {
            values.push(Value::Text(term.clone()));
        }
    }

    let from_sql = " FROM sales s
        JOIN users u ON u.id = s.cashier_user_id
        LEFT JOIN customers c ON c.id = s.customer_id";
    let total: i64 = conn.query_row(
        &format!("SELECT COUNT(*) {from_sql} {where_sql}"),
        params_from_iter(values.iter()),
        |r| r.get(0),
    )?;

    let mut list_values = values.clone();
    list_values.push(Value::Integer(limit));
    list_values.push(Value::Integer(offset));
    let mut stmt = conn.prepare(&format!(
        "SELECT s.id, s.invoice_no, s.sold_at, u.full_name, c.name, s.total_paisa,
                (SELECT COALESCE(SUM(i.qty), 0) FROM sale_items i WHERE i.sale_id = s.id),
                (SELECT group_concat(DISTINCT p.method) FROM sale_payments p WHERE p.sale_id = s.id),
                (SELECT COUNT(*) FROM sale_receipt_prints rp WHERE rp.sale_id = s.id)
         {from_sql} {where_sql}
         ORDER BY s.sold_at DESC, s.id DESC
         LIMIT ? OFFSET ?"
    ))?;
    let items = stmt
        .query_map(params_from_iter(list_values.iter()), |r| {
            let methods: Option<String> = r.get(7)?;
            Ok(SaleSummaryDto {
                id: r.get(0)?,
                invoice_no: r.get(1)?,
                sold_at: r.get(2)?,
                cashier_name: r.get(3)?,
                customer_name: r.get(4)?,
                total_paisa: r.get(5)?,
                item_count: r.get(6)?,
                payment_methods: methods
                    .map(|m| m.split(',').map(str::to_string).collect())
                    .unwrap_or_default(),
                print_count: r.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(SalePage { items, total })
}

/// Records that a receipt was sent to the printer; the second and later prints are reprints
/// and are labelled DUPLICATE on paper.
pub fn record_receipt_print(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    sale_id: &str,
) -> AppResult<ReceiptPrintDto> {
    let ctx = require_sales_access(conn, session_token)?;
    authorize_sale_access(conn, &ctx, sale_id)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let previous: i64 = tx.query_row(
        "SELECT COUNT(*) FROM sale_receipt_prints WHERE sale_id = ?1",
        params![sale_id],
        |r| r.get(0),
    )?;
    let is_reprint = previous > 0;
    tx.execute(
        "INSERT INTO sale_receipt_prints (id, sale_id, printed_by, device_id, is_reprint, printed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![new_id(), sale_id, ctx.user_id, device_id, is_reprint as i64, utc_now_iso()],
    )?;
    let after = json!({ "printNumber": previous + 1, "isReprint": is_reprint });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: if is_reprint { "RECEIPT_REPRINTED" } else { "RECEIPT_PRINTED" },
            entity_type: "sale",
            entity_id: sale_id,
            before: None,
            after: Some(&after),
        },
    )?;
    tx.commit()?;
    Ok(ReceiptPrintDto {
        is_reprint,
        print_number: previous + 1,
    })
}

#[cfg(test)]
mod tests {
    use super::allocate_proportionally;

    #[test]
    fn allocation_sums_exactly_and_never_exceeds_weights() {
        let weights = [333, 333, 334];
        let shares = allocate_proportionally(100, &weights);
        assert_eq!(shares.iter().sum::<i64>(), 100);
        for (s, w) in shares.iter().zip(weights.iter()) {
            assert!(s <= w);
        }

        // Discount equal to the whole amount takes every paisa from every line.
        assert_eq!(allocate_proportionally(1000, &[250, 750]), vec![250, 750]);
        // Nothing to allocate.
        assert_eq!(allocate_proportionally(0, &[10, 20]), vec![0, 0]);
        // Odd split is deterministic: the extra paisa goes to the largest remainder first.
        assert_eq!(allocate_proportionally(1, &[1, 1]), vec![1, 0]);
        assert_eq!(allocate_proportionally(5, &[1, 1, 1]), vec![2, 2, 1]);
    }
}
