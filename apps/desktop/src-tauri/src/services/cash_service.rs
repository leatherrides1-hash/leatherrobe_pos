//! Cashier shifts (cash sessions), drawer movements and shift closing.
//!
//! Expected cash = opening float + cash applied to invoices + paid-in − paid-out − safe drops.
//! Cash given back as change never counts because only the applied amount is recorded as sales.

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::audit::{record_audit, AuditEntry};
use crate::auth::{authenticate_session, require_permission, AuthContext};
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::money::format_pkr;
use crate::services::common::{
    authorize_restricted_action, check_money, has_perm, next_document_no, page_bounds, require_text,
};

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CashSessionDto {
    pub id: String,
    pub session_no: String,
    pub location_id: String,
    pub location_code: String,
    pub cashier_user_id: String,
    pub cashier_name: String,
    pub status: String,
    pub opened_at: String,
    pub opening_float_paisa: i64,
    pub closed_at: Option<String>,
    pub closed_by_name: Option<String>,
    pub expected_cash_paisa: Option<i64>,
    pub counted_cash_paisa: Option<i64>,
    pub variance_paisa: Option<i64>,
    pub close_note: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MethodTotalDto {
    pub method: String,
    pub amount_paisa: i64,
    pub payment_count: i64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DrawerMovementDto {
    pub id: String,
    pub movement_type: String,
    pub amount_paisa: i64,
    pub reason: String,
    pub created_by_name: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CashSessionSummaryDto {
    pub session: CashSessionDto,
    pub sale_count: i64,
    pub gross_paisa: i64,
    pub discount_paisa: i64,
    pub net_sales_paisa: i64,
    pub payments: Vec<MethodTotalDto>,
    pub cash_sales_paisa: i64,
    pub cash_refunds_paisa: i64,
    pub cash_expenses_paisa: i64,
    pub paid_in_paisa: i64,
    pub paid_out_paisa: i64,
    pub safe_drop_paisa: i64,
    pub expected_cash_paisa: i64,
    pub movements: Vec<DrawerMovementDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashSessionPage {
    pub items: Vec<CashSessionDto>,
    pub total: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSessionInput {
    pub opening_float_paisa: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddMovementInput {
    pub movement_type: String,
    pub amount_paisa: i64,
    pub reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloseSessionInput {
    pub session_id: String,
    pub counted_cash_paisa: i64,
    pub note: String,
    pub manager_approval_id: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SessionListFilter {
    pub status: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

const SESSION_SELECT: &str = "SELECT s.id, s.session_no, s.location_id, l.code, s.cashier_user_id, u.full_name,
        s.status, s.opened_at, s.opening_float_paisa, s.closed_at, cu.full_name,
        s.expected_cash_paisa, s.counted_cash_paisa, s.variance_paisa, s.close_note
     FROM cash_sessions s
     JOIN locations l ON l.id = s.location_id
     JOIN users u ON u.id = s.cashier_user_id
     LEFT JOIN users cu ON cu.id = s.closed_by";

fn map_session(r: &rusqlite::Row<'_>) -> rusqlite::Result<CashSessionDto> {
    Ok(CashSessionDto {
        id: r.get(0)?,
        session_no: r.get(1)?,
        location_id: r.get(2)?,
        location_code: r.get(3)?,
        cashier_user_id: r.get(4)?,
        cashier_name: r.get(5)?,
        status: r.get(6)?,
        opened_at: r.get(7)?,
        opening_float_paisa: r.get(8)?,
        closed_at: r.get(9)?,
        closed_by_name: r.get(10)?,
        expected_cash_paisa: r.get(11)?,
        counted_cash_paisa: r.get(12)?,
        variance_paisa: r.get(13)?,
        close_note: r.get(14)?,
    })
}

pub fn fetch_session(conn: &Connection, session_id: &str) -> AppResult<CashSessionDto> {
    conn.query_row(
        &format!("{SESSION_SELECT} WHERE s.id = ?1"),
        params![session_id],
        map_session,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Cash session not found".into()))
}

/// Expected cash currently in the drawer for a session.
pub fn expected_cash(conn: &Connection, session_id: &str) -> AppResult<i64> {
    Ok(build_summary(conn, session_id)?.expected_cash_paisa)
}

fn build_summary(conn: &Connection, session_id: &str) -> AppResult<CashSessionSummaryDto> {
    let session = fetch_session(conn, session_id)?;

    let (sale_count, gross, line_disc, inv_disc, net): (i64, i64, i64, i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(gross_paisa), 0), COALESCE(SUM(line_discount_paisa), 0),
                COALESCE(SUM(invoice_discount_paisa), 0), COALESCE(SUM(total_paisa), 0)
         FROM sales WHERE cash_session_id = ?1",
        params![session_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )?;

    let mut stmt = conn.prepare(
        "SELECT method, COALESCE(SUM(amount_paisa), 0), COUNT(*)
         FROM sale_payments WHERE cash_session_id = ?1
         GROUP BY method ORDER BY method",
    )?;
    let payments = stmt
        .query_map(params![session_id], |r| {
            Ok(MethodTotalDto {
                method: r.get(0)?,
                amount_paisa: r.get(1)?,
                payment_count: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let cash_sales = payments
        .iter()
        .find(|p| p.method == "CASH")
        .map(|p| p.amount_paisa)
        .unwrap_or(0);

    let mut move_stmt = conn.prepare(
        "SELECT m.id, m.movement_type, m.amount_paisa, m.reason, u.full_name, m.created_at
         FROM cash_drawer_movements m JOIN users u ON u.id = m.created_by
         WHERE m.cash_session_id = ?1
         ORDER BY m.created_at, m.id",
    )?;
    let movements = move_stmt
        .query_map(params![session_id], |r| {
            Ok(DrawerMovementDto {
                id: r.get(0)?,
                movement_type: r.get(1)?,
                amount_paisa: r.get(2)?,
                reason: r.get(3)?,
                created_by_name: r.get(4)?,
                created_at: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let sum_of = |kind: &str| -> i64 {
        movements
            .iter()
            .filter(|m| m.movement_type == kind)
            .map(|m| m.amount_paisa)
            .sum()
    };
    let (paid_in, paid_out, safe_drop) = (sum_of("PAID_IN"), sum_of("PAID_OUT"), sum_of("SAFE_DROP"));
    let cash_refunds: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_paisa), 0) FROM return_refunds WHERE cash_session_id = ?1 AND method = 'CASH'",
        params![session_id],
        |r| r.get(0),
    )?;
    let cash_expenses: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_paisa), 0) FROM expenses WHERE cash_session_id = ?1 AND payment_method = 'CASH'",
        params![session_id],
        |r| r.get(0),
    )?;

    let expected = session.opening_float_paisa + cash_sales + paid_in - paid_out - safe_drop - cash_refunds - cash_expenses;
    Ok(CashSessionSummaryDto {
        session,
        sale_count,
        gross_paisa: gross,
        discount_paisa: line_disc + inv_disc,
        net_sales_paisa: net,
        payments,
        cash_sales_paisa: cash_sales,
        cash_refunds_paisa: cash_refunds,
        cash_expenses_paisa: cash_expenses,
        paid_in_paisa: paid_in,
        paid_out_paisa: paid_out,
        safe_drop_paisa: safe_drop,
        expected_cash_paisa: expected,
        movements,
    })
}

fn open_session_at(conn: &Connection, location_id: &str) -> AppResult<Option<CashSessionDto>> {
    Ok(conn
        .query_row(
            &format!("{SESSION_SELECT} WHERE s.location_id = ?1 AND s.status = 'OPEN'"),
            params![location_id],
            map_session,
        )
        .optional()?)
}

fn can_operate_session(ctx: &AuthContext, session: &CashSessionDto) -> bool {
    session.cashier_user_id == ctx.user_id || has_perm(ctx, "auth.manager_approve")
}

/// The open shift at the signed-in location, if any. Visible to cashiers and shift managers.
pub fn get_active_session(conn: &Connection, session_token: &str) -> AppResult<Option<CashSessionDto>> {
    let ctx = authenticate_session(conn, session_token)?;
    if !has_perm(&ctx, "cash.manage") && !has_perm(&ctx, "pos.checkout") {
        return Err(AppError::Forbidden("cash.manage".into()));
    }
    open_session_at(conn, &ctx.location_id)
}

pub fn get_session_summary(
    conn: &Connection,
    session_token: &str,
    session_id: &str,
) -> AppResult<CashSessionSummaryDto> {
    let ctx = require_permission(conn, session_token, "cash.manage")?;
    let summary = build_summary(conn, session_id)?;
    if summary.session.location_id != ctx.location_id {
        return Err(AppError::Forbidden("cash.manage (other location)".into()));
    }
    Ok(summary)
}

pub fn list_sessions(
    conn: &Connection,
    session_token: &str,
    filter: SessionListFilter,
) -> AppResult<CashSessionPage> {
    let ctx = require_permission(conn, session_token, "cash.manage")?;
    let (limit, offset) = page_bounds(filter.limit, filter.offset, 30, 200);
    let status = filter
        .status
        .as_deref()
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty());

    let total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM cash_sessions WHERE location_id = ?1 AND (?2 IS NULL OR status = ?2)",
        params![ctx.location_id, status],
        |r| r.get(0),
    )?;
    let mut stmt = conn.prepare(&format!(
        "{SESSION_SELECT} WHERE s.location_id = ?1 AND (?2 IS NULL OR s.status = ?2)
         ORDER BY s.opened_at DESC, s.id DESC LIMIT ?3 OFFSET ?4"
    ))?;
    let items = stmt
        .query_map(params![ctx.location_id, status, limit, offset], map_session)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CashSessionPage { items, total })
}

pub fn open_session(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: OpenSessionInput,
) -> AppResult<CashSessionDto> {
    let ctx = require_permission(conn, session_token, "cash.manage")?;
    check_money("Opening float", input.opening_float_paisa)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(existing) = open_session_at(&tx, &ctx.location_id)? {
        return Err(AppError::Validation(format!(
            "Shift {} opened by {} is still open at this location. Close it before opening a new one.",
            existing.session_no, existing.cashier_name
        )));
    }

    let id = new_id();
    let session_no = next_document_no(&tx, &ctx.location_id, "CSH")?;
    let now = utc_now_iso();
    tx.execute(
        "INSERT INTO cash_sessions (id, session_no, location_id, device_id, cashier_user_id, status, opened_at, opening_float_paisa)
         VALUES (?1, ?2, ?3, ?4, ?5, 'OPEN', ?6, ?7)",
        params![id, session_no, ctx.location_id, device_id, ctx.user_id, now, input.opening_float_paisa],
    )?;
    let after = json!({
        "sessionNo": session_no,
        "openingFloatPaisa": input.opening_float_paisa,
        "cashierUserId": ctx.user_id,
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "CASH_SESSION_OPENED",
            entity_type: "cash_session",
            entity_id: &id,
            before: None,
            after: Some(&after),
        },
    )?;
    tx.commit()?;
    fetch_session(conn, &id)
}

pub fn add_drawer_movement(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: AddMovementInput,
) -> AppResult<CashSessionSummaryDto> {
    let ctx = require_permission(conn, session_token, "cash.manage")?;
    let kind = input.movement_type.trim().to_uppercase();
    if !matches!(kind.as_str(), "PAID_IN" | "PAID_OUT" | "SAFE_DROP") {
        return Err(AppError::Validation(
            "Movement type must be PAID_IN, PAID_OUT or SAFE_DROP".into(),
        ));
    }
    if input.amount_paisa <= 0 {
        return Err(AppError::Validation("Amount must be greater than zero".into()));
    }
    check_money("Amount", input.amount_paisa)?;
    let reason = require_text("Reason", &input.reason, 3, 200)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let session = open_session_at(&tx, &ctx.location_id)?
        .ok_or_else(|| AppError::Validation("There is no open shift at this location".into()))?;
    if !can_operate_session(&ctx, &session) {
        return Err(AppError::Validation(format!(
            "Shift {} belongs to {}. Only that cashier or a manager can record drawer movements.",
            session.session_no, session.cashier_name
        )));
    }
    if kind != "PAID_IN" {
        let expected = expected_cash(&tx, &session.id)?;
        if input.amount_paisa > expected {
            return Err(AppError::Validation(format!(
                "The drawer should only hold {}; cannot remove {}",
                format_pkr(expected),
                format_pkr(input.amount_paisa)
            )));
        }
    }

    let id = new_id();
    tx.execute(
        "INSERT INTO cash_drawer_movements (id, cash_session_id, location_id, movement_type, amount_paisa, reason, created_by, device_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![id, session.id, ctx.location_id, kind, input.amount_paisa, reason, ctx.user_id, device_id, utc_now_iso()],
    )?;
    let after = json!({
        "sessionNo": session.session_no,
        "movementType": kind,
        "amountPaisa": input.amount_paisa,
        "reason": reason,
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "CASH_DRAWER_MOVEMENT",
            entity_type: "cash_session",
            entity_id: &session.id,
            before: None,
            after: Some(&after),
        },
    )?;
    tx.commit()?;
    build_summary(conn, &session.id)
}

pub fn close_session(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: CloseSessionInput,
) -> AppResult<CashSessionSummaryDto> {
    let ctx = require_permission(conn, session_token, "cash.manage")?;
    check_money("Counted cash", input.counted_cash_paisa)?;
    let note = require_text("Closing note", &input.note, 0, 300)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let session = fetch_session(&tx, &input.session_id)?;
    if session.location_id != ctx.location_id {
        return Err(AppError::Forbidden("cash.manage (other location)".into()));
    }
    if session.status != "OPEN" {
        return Err(AppError::Validation(format!(
            "Shift {} is already closed",
            session.session_no
        )));
    }
    if !can_operate_session(&ctx, &session) {
        return Err(AppError::Validation(format!(
            "Shift {} belongs to {}. Only that cashier or a manager can close it.",
            session.session_no, session.cashier_name
        )));
    }

    let summary = build_summary(&tx, &session.id)?;
    let expected = summary.expected_cash_paisa;
    let variance = input.counted_cash_paisa - expected;

    let approval_id = if variance != 0 {
        if note.chars().count() < 3 {
            return Err(AppError::Validation(format!(
                "Counted cash differs from expected by {}. Explain the difference in the closing note.",
                format_pkr(variance.abs())
            )));
        }
        authorize_restricted_action(
            &tx,
            &ctx,
            input.manager_approval_id.as_deref(),
            "CASH_VARIANCE",
            "cash_session",
            &session.id,
        )?
    } else {
        None
    };

    let now = utc_now_iso();
    tx.execute(
        "UPDATE cash_sessions
         SET status = 'CLOSED', closed_at = ?1, closed_by = ?2, expected_cash_paisa = ?3,
             counted_cash_paisa = ?4, variance_paisa = ?5, close_note = ?6, close_approval_id = ?7
         WHERE id = ?8 AND status = 'OPEN'",
        params![now, ctx.user_id, expected, input.counted_cash_paisa, variance, note, approval_id, session.id],
    )?;
    let before = json!({ "status": "OPEN" });
    let after = json!({
        "status": "CLOSED",
        "sessionNo": session.session_no,
        "expectedCashPaisa": expected,
        "countedCashPaisa": input.counted_cash_paisa,
        "variancePaisa": variance,
        "saleCount": summary.sale_count,
        "netSalesPaisa": summary.net_sales_paisa,
        "note": note,
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: approval_id.as_deref(),
            action: "CASH_SESSION_CLOSED",
            entity_type: "cash_session",
            entity_id: &session.id,
            before: Some(&before),
            after: Some(&after),
        },
    )?;
    tx.commit()?;
    build_summary(conn, &session.id)
}
