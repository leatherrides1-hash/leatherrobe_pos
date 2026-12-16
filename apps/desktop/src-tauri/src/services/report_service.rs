//! Admin KPI Dashboard and all 10 required Sales, Profit, Expense, Payment, and Inventory Reports.
//! Every calculation uses whole-paisa integer arithmetic.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::auth::require_permission;
use crate::error::AppResult;
use crate::services::common::has_perm;

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReportFilter {
    pub from_date: String,
    pub to_date: String,
    pub location_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyTrendPoint {
    pub date: String,
    pub net_sales_paisa: i64,
    pub invoice_count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopSkuPoint {
    pub sku: String,
    pub product_name: String,
    pub units_sold: i64,
    pub net_sales_paisa: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminDashboardDto {
    pub today_sales_paisa: i64,
    pub today_invoices: i64,
    pub month_sales_paisa: i64,
    pub month_returns_paisa: i64,
    pub month_expenses_paisa: i64,
    pub month_gross_profit_paisa: Option<i64>,
    pub low_stock_count: i64,
    pub open_transfers_count: i64,
    pub open_shift_expected_cash_paisa: Option<i64>,
    pub last_7_days: Vec<DailyTrendPoint>,
    pub top_skus: Vec<TopSkuPoint>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodSalesRow {
    pub period: String,
    pub invoice_count: i64,
    pub gross_paisa: i64,
    pub discount_paisa: i64,
    pub net_sales_paisa: i64,
    pub returns_paisa: i64,
    pub net_after_returns_paisa: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchSalesRow {
    pub location_code: String,
    pub location_name: String,
    pub invoice_count: i64,
    pub net_sales_paisa: i64,
    pub returns_paisa: i64,
    pub expenses_paisa: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductSalesRow {
    pub sku: String,
    pub product_name: String,
    pub category_name: String,
    pub units_sold: i64,
    pub net_revenue_paisa: i64,
    pub cogs_paisa: Option<i64>,
    pub gross_profit_paisa: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashierSalesRow {
    pub username: String,
    pub full_name: String,
    pub invoice_count: i64,
    pub net_sales_paisa: i64,
    pub avg_ticket_paisa: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrossProfitReportDto {
    pub gross_sales_paisa: i64,
    pub discounts_paisa: i64,
    pub net_sales_paisa: i64,
    pub returns_paisa: i64,
    pub net_revenue_paisa: i64,
    pub cogs_paisa: i64,
    pub returned_cost_paisa: i64,
    pub net_cogs_paisa: i64,
    pub gross_profit_paisa: i64,
    pub gross_margin_bps: i64,
    pub expenses_paisa: i64,
    pub net_operating_profit_paisa: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseCategorySummaryRow {
    pub category_name: String,
    pub expense_count: i64,
    pub total_paisa: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentReconciliationRow {
    pub method: String,
    pub sales_inflow_paisa: i64,
    pub return_outflow_paisa: i64,
    pub expense_outflow_paisa: i64,
    pub net_paisa: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockValuationRow {
    pub location_code: String,
    pub sku: String,
    pub product_name: String,
    pub category_name: String,
    pub on_hand_qty: i64,
    pub in_transit_qty: i64,
    pub unit_cost_paisa: i64,
    pub retail_price_paisa: i64,
    pub total_cost_paisa: i64,
    pub total_retail_paisa: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnRefundReportRow {
    pub return_no: String,
    pub original_invoice_no: String,
    pub return_type: String,
    pub reason: String,
    pub refund_total_paisa: i64,
    pub cashier_name: String,
    pub returned_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferReportRow {
    pub transfer_no: String,
    pub from_code: String,
    pub to_code: String,
    pub status: String,
    pub total_requested: i64,
    pub total_dispatched: i64,
    pub total_received: i64,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovementReportRow {
    pub created_at: String,
    pub location_code: String,
    pub sku: String,
    pub product_name: String,
    pub movement_type: String,
    pub bucket: String,
    pub qty_delta: i64,
    pub reference_no: String,
}

fn loc_opt(loc: &Option<String>) -> Option<&str> {
    loc.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

pub fn get_admin_dashboard(
    conn: &Connection,
    session_token: &str,
    location_id: Option<String>,
) -> AppResult<AdminDashboardDto> {
    let ctx = require_permission(conn, session_token, "reports.view")?;
    let show_profit = has_perm(&ctx, "reports.profit");
    let loc = loc_opt(&location_id);

    // Local PKT (+05:00) date and month prefix
    let today_pkt: String = conn.query_row(
        "SELECT date('now', '+5 hours')",
        [],
        |r| r.get(0),
    )?;
    let month_prefix = &today_pkt[..7];

    let (today_sales_paisa, today_invoices): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(total_paisa), 0), COUNT(*)
         FROM sales
         WHERE (?1 IS NULL OR location_id = ?1)
           AND date(sold_at, '+5 hours') = ?2",
        params![loc, today_pkt],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;

    let (month_sales_paisa, month_cogs): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(total_paisa), 0), COALESCE(SUM(total_cost_paisa), 0)
         FROM sales
         WHERE (?1 IS NULL OR location_id = ?1)
           AND substr(date(sold_at, '+5 hours'), 1, 7) = ?2",
        params![loc, month_prefix],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;

    let month_returns_paisa: i64 = conn.query_row(
        "SELECT COALESCE(SUM(refund_total_paisa), 0)
         FROM sales_returns
         WHERE (?1 IS NULL OR location_id = ?1)
           AND substr(date(returned_at, '+5 hours'), 1, 7) = ?2",
        params![loc, month_prefix],
        |r| r.get(0),
    )?;

    let month_expenses_paisa: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_paisa), 0)
         FROM expenses
         WHERE (?1 IS NULL OR location_id = ?1)
           AND substr(expense_date, 1, 7) = ?2",
        params![loc, month_prefix],
        |r| r.get(0),
    )?;

    let low_stock_count: i64 = conn.query_row(
        "SELECT COUNT(*)
         FROM locations l
         CROSS JOIN product_variants v
         JOIN products p ON p.id = v.product_id
         LEFT JOIN inventory_balances b ON b.location_id = l.id AND b.variant_id = v.id
         WHERE l.is_active = 1 AND v.is_active = 1 AND p.is_active = 1
           AND v.reorder_level > 0
           AND (?1 IS NULL OR l.id = ?1)
           AND COALESCE(b.on_hand_qty, 0) <= v.reorder_level",
        params![loc],
        |r| r.get(0),
    )?;

    let open_transfers_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM stock_transfers
         WHERE status IN ('DRAFT', 'APPROVED', 'DISPATCHED')
           AND (?1 IS NULL OR from_location_id = ?1 OR to_location_id = ?1)",
        params![loc],
        |r| r.get(0),
    )?;

    let open_shift_id: Option<String> = conn
        .query_row(
            "SELECT id FROM cash_sessions WHERE location_id = ?1 AND status = 'OPEN'",
            params![loc.unwrap_or(&ctx.location_id)],
            |r| r.get(0),
        )
        .ok();
    let open_shift_expected_cash_paisa = match open_shift_id {
        Some(sid) => Some(crate::services::cash_service::expected_cash(conn, &sid)?),
        None => None,
    };

    let mut trend_stmt = conn.prepare(
        "SELECT date(sold_at, '+5 hours') AS d, COALESCE(SUM(total_paisa), 0), COUNT(*)
         FROM sales
         WHERE (?1 IS NULL OR location_id = ?1)
           AND date(sold_at, '+5 hours') >= date('now', '+5 hours', '-6 days')
         GROUP BY d
         ORDER BY d",
    )?;
    let last_7_days = trend_stmt
        .query_map(params![loc], |r| {
            Ok(DailyTrendPoint {
                date: r.get(0)?,
                net_sales_paisa: r.get(1)?,
                invoice_count: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut top_stmt = conn.prepare(
        "SELECT si.sku, si.product_name, SUM(si.qty) AS units, SUM(si.line_net_paisa) AS rev
         FROM sale_items si
         JOIN sales s ON s.id = si.sale_id
         WHERE (?1 IS NULL OR s.location_id = ?1)
           AND substr(date(s.sold_at, '+5 hours'), 1, 7) = ?2
         GROUP BY si.sku, si.product_name
         ORDER BY units DESC, rev DESC
         LIMIT 5",
    )?;
    let top_skus = top_stmt
        .query_map(params![loc, month_prefix], |r| {
            Ok(TopSkuPoint {
                sku: r.get(0)?,
                product_name: r.get(1)?,
                units_sold: r.get(2)?,
                net_sales_paisa: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(AdminDashboardDto {
        today_sales_paisa,
        today_invoices,
        month_sales_paisa,
        month_returns_paisa,
        month_expenses_paisa,
        month_gross_profit_paisa: show_profit.then_some(month_sales_paisa - month_returns_paisa - month_cogs),
        low_stock_count,
        open_transfers_count,
        open_shift_expected_cash_paisa,
        last_7_days,
        top_skus,
    })
}

pub fn report_period_sales(
    conn: &Connection,
    session_token: &str,
    filter: &ReportFilter,
    monthly: bool,
) -> AppResult<Vec<PeriodSalesRow>> {
    require_permission(conn, session_token, "reports.view")?;
    let loc = loc_opt(&filter.location_id);
    let expr_sale = if monthly {
        "substr(date(sold_at, '+5 hours'), 1, 7)"
    } else {
        "date(sold_at, '+5 hours')"
    };
    let expr_ret = if monthly {
        "substr(date(returned_at, '+5 hours'), 1, 7)"
    } else {
        "date(returned_at, '+5 hours')"
    };

    let sql = format!(
        "WITH s AS (
            SELECT {expr_sale} AS p, COUNT(*) AS cnt, SUM(gross_paisa) AS g,
                   SUM(line_discount_paisa + invoice_discount_paisa) AS d, SUM(total_paisa) AS n
            FROM sales
            WHERE (?1 IS NULL OR location_id = ?1)
              AND date(sold_at, '+5 hours') BETWEEN ?2 AND ?3
            GROUP BY p
         ),
         r AS (
            SELECT {expr_ret} AS p, SUM(refund_total_paisa) AS ret
            FROM sales_returns
            WHERE (?1 IS NULL OR location_id = ?1)
              AND date(returned_at, '+5 hours') BETWEEN ?2 AND ?3
            GROUP BY p
         )
         SELECT s.p, s.cnt, s.g, s.d, s.n, COALESCE(r.ret, 0)
         FROM s LEFT JOIN r ON r.p = s.p
         ORDER BY s.p DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![loc, filter.from_date, filter.to_date], |r| {
        let net: i64 = r.get(4)?;
        let ret: i64 = r.get(5)?;
        Ok(PeriodSalesRow {
            period: r.get(0)?,
            invoice_count: r.get(1)?,
            gross_paisa: r.get(2)?,
            discount_paisa: r.get(3)?,
            net_sales_paisa: net,
            returns_paisa: ret,
            net_after_returns_paisa: net - ret,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn report_branch_sales(
    conn: &Connection,
    session_token: &str,
    filter: &ReportFilter,
) -> AppResult<Vec<BranchSalesRow>> {
    require_permission(conn, session_token, "reports.view")?;
    let mut stmt = conn.prepare(
        "SELECT l.code, l.name,
                COALESCE((SELECT COUNT(*) FROM sales s WHERE s.location_id = l.id AND date(s.sold_at, '+5 hours') BETWEEN ?1 AND ?2), 0),
                COALESCE((SELECT SUM(s.total_paisa) FROM sales s WHERE s.location_id = l.id AND date(s.sold_at, '+5 hours') BETWEEN ?1 AND ?2), 0),
                COALESCE((SELECT SUM(sr.refund_total_paisa) FROM sales_returns sr WHERE sr.location_id = l.id AND date(sr.returned_at, '+5 hours') BETWEEN ?1 AND ?2), 0),
                COALESCE((SELECT SUM(e.amount_paisa) FROM expenses e WHERE e.location_id = l.id AND e.expense_date BETWEEN ?1 AND ?2), 0)
         FROM locations l
         WHERE l.is_active = 1
         ORDER BY l.code",
    )?;
    let rows = stmt.query_map(params![filter.from_date, filter.to_date], |r| {
        Ok(BranchSalesRow {
            location_code: r.get(0)?,
            location_name: r.get(1)?,
            invoice_count: r.get(2)?,
            net_sales_paisa: r.get(3)?,
            returns_paisa: r.get(4)?,
            expenses_paisa: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn report_product_sales(
    conn: &Connection,
    session_token: &str,
    filter: &ReportFilter,
) -> AppResult<Vec<ProductSalesRow>> {
    let ctx = require_permission(conn, session_token, "reports.view")?;
    let show_profit = has_perm(&ctx, "reports.profit");
    let loc = loc_opt(&filter.location_id);
    let mut stmt = conn.prepare(
        "SELECT si.sku, si.product_name, c.name, SUM(si.qty), SUM(si.line_net_paisa),
                SUM(si.qty * si.unit_cost_paisa)
         FROM sale_items si
         JOIN sales s ON s.id = si.sale_id
         JOIN product_variants pv ON pv.id = si.variant_id
         JOIN products p ON p.id = pv.product_id
         JOIN categories c ON c.id = p.category_id
         WHERE (?1 IS NULL OR s.location_id = ?1)
           AND date(s.sold_at, '+5 hours') BETWEEN ?2 AND ?3
         GROUP BY si.sku, si.product_name, c.name
         ORDER BY SUM(si.line_net_paisa) DESC",
    )?;
    let rows = stmt.query_map(params![loc, filter.from_date, filter.to_date], |r| {
        let rev: i64 = r.get(4)?;
        let cogs: i64 = r.get(5)?;
        Ok(ProductSalesRow {
            sku: r.get(0)?,
            product_name: r.get(1)?,
            category_name: r.get(2)?,
            units_sold: r.get(3)?,
            net_revenue_paisa: rev,
            cogs_paisa: show_profit.then_some(cogs),
            gross_profit_paisa: show_profit.then_some(rev - cogs),
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn report_cashier_sales(
    conn: &Connection,
    session_token: &str,
    filter: &ReportFilter,
) -> AppResult<Vec<CashierSalesRow>> {
    require_permission(conn, session_token, "reports.view")?;
    let loc = loc_opt(&filter.location_id);
    let mut stmt = conn.prepare(
        "SELECT u.username, u.full_name, COUNT(*), SUM(s.total_paisa)
         FROM sales s JOIN users u ON u.id = s.cashier_user_id
         WHERE (?1 IS NULL OR s.location_id = ?1)
           AND date(s.sold_at, '+5 hours') BETWEEN ?2 AND ?3
         GROUP BY u.id, u.username, u.full_name
         ORDER BY SUM(s.total_paisa) DESC",
    )?;
    let rows = stmt.query_map(params![loc, filter.from_date, filter.to_date], |r| {
        let cnt: i64 = r.get(2)?;
        let net: i64 = r.get(3)?;
        Ok(CashierSalesRow {
            username: r.get(0)?,
            full_name: r.get(1)?,
            invoice_count: cnt,
            net_sales_paisa: net,
            avg_ticket_paisa: if cnt > 0 { net / cnt } else { 0 },
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn report_gross_profit(
    conn: &Connection,
    session_token: &str,
    filter: &ReportFilter,
) -> AppResult<GrossProfitReportDto> {
    require_permission(conn, session_token, "reports.profit")?;
    let loc = loc_opt(&filter.location_id);
    let (gross_sales, discounts, net_sales, cogs): (i64, i64, i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(gross_paisa), 0),
                COALESCE(SUM(line_discount_paisa + invoice_discount_paisa), 0),
                COALESCE(SUM(total_paisa), 0),
                COALESCE(SUM(total_cost_paisa), 0)
         FROM sales
         WHERE (?1 IS NULL OR location_id = ?1)
           AND date(sold_at, '+5 hours') BETWEEN ?2 AND ?3",
        params![loc, filter.from_date, filter.to_date],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;

    let returns_paisa: i64 = conn.query_row(
        "SELECT COALESCE(SUM(refund_total_paisa), 0)
         FROM sales_returns
         WHERE (?1 IS NULL OR location_id = ?1)
           AND date(returned_at, '+5 hours') BETWEEN ?2 AND ?3",
        params![loc, filter.from_date, filter.to_date],
        |r| r.get(0),
    )?;

    let returned_cost_paisa: i64 = conn.query_row(
        "SELECT COALESCE(SUM(sri.qty * si.unit_cost_paisa), 0)
         FROM sales_return_items sri
         JOIN sales_returns sr ON sr.id = sri.sales_return_id
         JOIN sale_items si ON si.id = sri.original_sale_item_id
         WHERE (?1 IS NULL OR sr.location_id = ?1)
           AND date(sr.returned_at, '+5 hours') BETWEEN ?2 AND ?3
           AND sri.restock_flag = 1",
        params![loc, filter.from_date, filter.to_date],
        |r| r.get(0),
    )?;

    let expenses_paisa: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_paisa), 0)
         FROM expenses
         WHERE (?1 IS NULL OR location_id = ?1)
           AND expense_date BETWEEN ?2 AND ?3",
        params![loc, filter.from_date, filter.to_date],
        |r| r.get(0),
    )?;

    let net_revenue = net_sales - returns_paisa;
    let net_cogs = cogs - returned_cost_paisa;
    let gross_profit = net_revenue - net_cogs;
    let margin_bps = if net_revenue > 0 {
        ((gross_profit as i128) * 10_000 / (net_revenue as i128)) as i64
    } else {
        0
    };

    Ok(GrossProfitReportDto {
        gross_sales_paisa: gross_sales,
        discounts_paisa: discounts,
        net_sales_paisa: net_sales,
        returns_paisa,
        net_revenue_paisa: net_revenue,
        cogs_paisa: cogs,
        returned_cost_paisa,
        net_cogs_paisa: net_cogs,
        gross_profit_paisa: gross_profit,
        gross_margin_bps: margin_bps,
        expenses_paisa,
        net_operating_profit_paisa: gross_profit - expenses_paisa,
    })
}

pub fn report_expenses(
    conn: &Connection,
    session_token: &str,
    filter: &ReportFilter,
) -> AppResult<Vec<ExpenseCategorySummaryRow>> {
    require_permission(conn, session_token, "reports.view")?;
    let loc = loc_opt(&filter.location_id);
    let mut stmt = conn.prepare(
        "SELECT c.name, COUNT(*), SUM(e.amount_paisa)
         FROM expenses e JOIN expense_categories c ON c.id = e.category_id
         WHERE (?1 IS NULL OR e.location_id = ?1)
           AND e.expense_date BETWEEN ?2 AND ?3
         GROUP BY c.id, c.name
         ORDER BY SUM(e.amount_paisa) DESC",
    )?;
    let rows = stmt.query_map(params![loc, filter.from_date, filter.to_date], |r| {
        Ok(ExpenseCategorySummaryRow {
            category_name: r.get(0)?,
            expense_count: r.get(1)?,
            total_paisa: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn report_payment_reconciliation(
    conn: &Connection,
    session_token: &str,
    filter: &ReportFilter,
) -> AppResult<Vec<PaymentReconciliationRow>> {
    require_permission(conn, session_token, "reports.view")?;
    let loc = loc_opt(&filter.location_id);
    let mut rows = Vec::new();
    for m in ["CASH", "CARD", "JAZZCASH", "EASYPAISA", "BANK_TRANSFER"] {
        let inflow: i64 = conn.query_row(
            "SELECT COALESCE(SUM(amount_paisa), 0)
             FROM sale_payments
             WHERE method = ?1 AND (?2 IS NULL OR location_id = ?2)
               AND date(paid_at, '+5 hours') BETWEEN ?3 AND ?4",
            params![m, loc, filter.from_date, filter.to_date],
            |r| r.get(0),
        )?;
        let ret_out: i64 = conn.query_row(
            "SELECT COALESCE(SUM(amount_paisa), 0)
             FROM return_refunds
             WHERE method = ?1 AND (?2 IS NULL OR location_id = ?2)
               AND date(refunded_at, '+5 hours') BETWEEN ?3 AND ?4",
            params![m, loc, filter.from_date, filter.to_date],
            |r| r.get(0),
        )?;
        let exp_out: i64 = conn.query_row(
            "SELECT COALESCE(SUM(amount_paisa), 0)
             FROM expenses
             WHERE payment_method = ?1 AND (?2 IS NULL OR location_id = ?2)
               AND expense_date BETWEEN ?3 AND ?4",
            params![m, loc, filter.from_date, filter.to_date],
            |r| r.get(0),
        )?;
        rows.push(PaymentReconciliationRow {
            method: m.to_string(),
            sales_inflow_paisa: inflow,
            return_outflow_paisa: ret_out,
            expense_outflow_paisa: exp_out,
            net_paisa: inflow - ret_out - exp_out,
        });
    }
    Ok(rows)
}

pub fn report_stock_valuation(
    conn: &Connection,
    session_token: &str,
    location_id: Option<String>,
) -> AppResult<Vec<StockValuationRow>> {
    require_permission(conn, session_token, "reports.profit")?;
    let loc = loc_opt(&location_id);
    let mut stmt = conn.prepare(
        "SELECT l.code, v.sku, p.name, c.name, b.on_hand_qty, b.in_transit_qty,
                v.cost_price_paisa, v.retail_price_paisa
         FROM inventory_balances b
         JOIN locations l ON l.id = b.location_id
         JOIN product_variants v ON v.id = b.variant_id
         JOIN products p ON p.id = v.product_id
         JOIN categories c ON c.id = p.category_id
         WHERE (?1 IS NULL OR l.id = ?1)
           AND (b.on_hand_qty <> 0 OR b.in_transit_qty <> 0)
         ORDER BY l.code, v.sku",
    )?;
    let rows = stmt.query_map(params![loc], |r| {
        let on_hand: i64 = r.get(4)?;
        let cost: i64 = r.get(6)?;
        let retail: i64 = r.get(7)?;
        Ok(StockValuationRow {
            location_code: r.get(0)?,
            sku: r.get(1)?,
            product_name: r.get(2)?,
            category_name: r.get(3)?,
            on_hand_qty: on_hand,
            in_transit_qty: r.get(5)?,
            unit_cost_paisa: cost,
            retail_price_paisa: retail,
            total_cost_paisa: on_hand * cost,
            total_retail_paisa: on_hand * retail,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn report_returns_refunds(
    conn: &Connection,
    session_token: &str,
    filter: &ReportFilter,
) -> AppResult<Vec<ReturnRefundReportRow>> {
    require_permission(conn, session_token, "reports.view")?;
    let loc = loc_opt(&filter.location_id);
    let mut stmt = conn.prepare(
        "SELECT sr.return_no, s.invoice_no, sr.return_type, sr.reason, sr.refund_total_paisa,
                u.full_name, sr.returned_at
         FROM sales_returns sr
         JOIN sales s ON s.id = sr.original_sale_id
         JOIN users u ON u.id = sr.cashier_user_id
         WHERE (?1 IS NULL OR sr.location_id = ?1)
           AND date(sr.returned_at, '+5 hours') BETWEEN ?2 AND ?3
         ORDER BY sr.returned_at DESC",
    )?;
    let rows = stmt.query_map(params![loc, filter.from_date, filter.to_date], |r| {
        Ok(ReturnRefundReportRow {
            return_no: r.get(0)?,
            original_invoice_no: r.get(1)?,
            return_type: r.get(2)?,
            reason: r.get(3)?,
            refund_total_paisa: r.get(4)?,
            cashier_name: r.get(5)?,
            returned_at: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn report_transfer_history(
    conn: &Connection,
    session_token: &str,
    filter: &ReportFilter,
) -> AppResult<Vec<TransferReportRow>> {
    require_permission(conn, session_token, "reports.view")?;
    let loc = loc_opt(&filter.location_id);
    let mut stmt = conn.prepare(
        "SELECT t.transfer_no, lf.code, lt.code, t.status,
                (SELECT COALESCE(SUM(i.requested_qty), 0) FROM stock_transfer_items i WHERE i.transfer_id = t.id),
                (SELECT COALESCE(SUM(i.dispatched_qty), 0) FROM stock_transfer_items i WHERE i.transfer_id = t.id),
                (SELECT COALESCE(SUM(i.received_qty), 0) FROM stock_transfer_items i WHERE i.transfer_id = t.id),
                t.created_at
         FROM stock_transfers t
         JOIN locations lf ON lf.id = t.from_location_id
         JOIN locations lt ON lt.id = t.to_location_id
         WHERE (?1 IS NULL OR t.from_location_id = ?1 OR t.to_location_id = ?1)
           AND date(t.created_at, '+5 hours') BETWEEN ?2 AND ?3
         ORDER BY t.created_at DESC",
    )?;
    let rows = stmt.query_map(params![loc, filter.from_date, filter.to_date], |r| {
        Ok(TransferReportRow {
            transfer_no: r.get(0)?,
            from_code: r.get(1)?,
            to_code: r.get(2)?,
            status: r.get(3)?,
            total_requested: r.get(4)?,
            total_dispatched: r.get(5)?,
            total_received: r.get(6)?,
            created_at: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn report_stock_movements(
    conn: &Connection,
    session_token: &str,
    filter: &ReportFilter,
) -> AppResult<Vec<MovementReportRow>> {
    require_permission(conn, session_token, "reports.view")?;
    let loc = loc_opt(&filter.location_id);
    let mut stmt = conn.prepare(
        "SELECT m.created_at, l.code, v.sku, p.name, m.movement_type, m.bucket, m.qty_delta, m.reference_no
         FROM stock_movements m
         JOIN locations l ON l.id = m.location_id
         JOIN product_variants v ON v.id = m.variant_id
         JOIN products p ON p.id = v.product_id
         WHERE (?1 IS NULL OR m.location_id = ?1)
           AND date(m.created_at, '+5 hours') BETWEEN ?2 AND ?3
         ORDER BY m.created_at DESC, m.id DESC
         LIMIT 500",
    )?;
    let rows = stmt.query_map(params![loc, filter.from_date, filter.to_date], |r| {
        Ok(MovementReportRow {
            created_at: r.get(0)?,
            location_code: r.get(1)?,
            sku: r.get(2)?,
            product_name: r.get(3)?,
            movement_type: r.get(4)?,
            bucket: r.get(5)?,
            qty_delta: r.get(6)?,
            reference_no: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}
