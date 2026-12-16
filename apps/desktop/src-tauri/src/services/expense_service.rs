//! Branch expenses, expense categories, and bank/digital payment records & reconciliation.

use rusqlite::{params, params_from_iter, types::Value, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::audit::{record_audit, AuditEntry};
use crate::auth::{authenticate_session, require_permission};
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::money::format_pkr;
use crate::services::cash_service::expected_cash;
use crate::services::common::{check_money, has_perm, like_terms, next_document_no, page_bounds, require_text};
use crate::services::sales_service::PAYMENT_METHODS;

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseCategoryDto {
    pub id: String,
    pub name: String,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateExpenseInput {
    pub category_id: String,
    pub payment_method: String,
    pub amount_paisa: i64,
    pub paid_to: String,
    pub reference_no: Option<String>,
    pub description: String,
    pub expense_date: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseDto {
    pub id: String,
    pub expense_no: String,
    pub location_code: String,
    pub category_name: String,
    pub payment_method: String,
    pub amount_paisa: i64,
    pub paid_to: String,
    pub reference_no: String,
    pub description: String,
    pub expense_date: String,
    pub created_by_name: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpensePage {
    pub items: Vec<ExpenseDto>,
    pub total: i64,
    pub total_amount_paisa: i64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BankDigitalAccountDto {
    pub id: String,
    pub location_id: Option<String>,
    pub location_code: Option<String>,
    pub account_type: String,
    pub account_name: String,
    pub account_number: String,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveBankDigitalAccountInput {
    pub account_id: Option<String>,
    pub location_id: Option<String>,
    pub account_type: String,
    pub account_name: String,
    pub account_number: String,
    pub is_active: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DigitalPaymentLedgerItem {
    pub id: String,
    pub source_type: String,
    pub reference_doc: String,
    pub method: String,
    pub direction: String,
    pub amount_paisa: i64,
    pub reference_no: String,
    pub occurred_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DigitalMethodSummary {
    pub method: String,
    pub inflows_paisa: i64,
    pub outflows_paisa: i64,
    pub net_paisa: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DigitalLedgerResponse {
    pub summaries: Vec<DigitalMethodSummary>,
    pub items: Vec<DigitalPaymentLedgerItem>,
}

pub fn list_expense_categories(conn: &Connection, session_token: &str) -> AppResult<Vec<ExpenseCategoryDto>> {
    let ctx = authenticate_session(conn, session_token)?;
    if !has_perm(&ctx, "expenses.manage") && !has_perm(&ctx, "reports.view") {
        return Err(AppError::Forbidden("expenses.manage".into()));
    }
    let mut stmt = conn.prepare(
        "SELECT id, name, is_active FROM expense_categories WHERE is_active = 1 ORDER BY name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(ExpenseCategoryDto {
            id: r.get(0)?,
            name: r.get(1)?,
            is_active: r.get::<_, i64>(2)? == 1,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn create_expense_category(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    name: String,
) -> AppResult<ExpenseCategoryDto> {
    let ctx = require_permission(conn, session_token, "expenses.manage")?;
    let clean = require_text("Category name", &name, 2, 60)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM expense_categories WHERE name = ?1 COLLATE NOCASE)",
        params![clean],
        |r| r.get(0),
    )?;
    if exists {
        return Err(AppError::Conflict(format!("Expense category '{clean}' already exists")));
    }

    let id = new_id();
    let now = utc_now_iso();
    tx.execute(
        "INSERT INTO expense_categories (id, name, is_active, created_at) VALUES (?1, ?2, 1, ?3)",
        params![id, clean, now],
    )?;
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "EXPENSE_CATEGORY_CREATED",
            entity_type: "expense_category",
            entity_id: &id,
            before: None,
            after: Some(&json!({ "name": clean })),
        },
    )?;
    tx.commit()?;
    Ok(ExpenseCategoryDto {
        id,
        name: clean,
        is_active: true,
    })
}

pub fn list_expenses(
    conn: &Connection,
    session_token: &str,
    category_id: Option<String>,
    search: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> AppResult<ExpensePage> {
    let ctx = require_permission(conn, session_token, "expenses.manage")?;
    let (limit, offset) = page_bounds(limit, offset, 50, 200);

    let mut where_sql = String::from(" WHERE e.location_id = ?");
    let mut values: Vec<Value> = vec![Value::Text(ctx.location_id.clone())];
    if let Some(cid) = category_id.as_deref().filter(|s| !s.is_empty()) {
        where_sql.push_str(" AND e.category_id = ?");
        values.push(Value::Text(cid.to_string()));
    }
    for term in like_terms(search.as_deref()) {
        where_sql.push_str(
            " AND (e.expense_no LIKE ? ESCAPE '\\' OR e.paid_to LIKE ? ESCAPE '\\' OR e.description LIKE ? ESCAPE '\\' OR c.name LIKE ? ESCAPE '\\')",
        );
        for _ in 0..4 {
            values.push(Value::Text(term.clone()));
        }
    }

    let from_sql = " FROM expenses e
        JOIN locations l ON l.id = e.location_id
        JOIN expense_categories c ON c.id = e.category_id
        JOIN users u ON u.id = e.created_by";

    let (total, total_amount_paisa): (i64, i64) = conn.query_row(
        &format!("SELECT COUNT(*), COALESCE(SUM(e.amount_paisa), 0) {from_sql} {where_sql}"),
        params_from_iter(values.iter()),
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;

    let mut list_values = values.clone();
    list_values.push(Value::Integer(limit));
    list_values.push(Value::Integer(offset));
    let mut stmt = conn.prepare(&format!(
        "SELECT e.id, e.expense_no, l.code, c.name, e.payment_method, e.amount_paisa,
                e.paid_to, e.reference_no, e.description, e.expense_date, u.full_name, e.created_at
         {from_sql} {where_sql}
         ORDER BY e.expense_date DESC, e.created_at DESC
         LIMIT ? OFFSET ?"
    ))?;
    let items = stmt
        .query_map(params_from_iter(list_values.iter()), |r| {
            Ok(ExpenseDto {
                id: r.get(0)?,
                expense_no: r.get(1)?,
                location_code: r.get(2)?,
                category_name: r.get(3)?,
                payment_method: r.get(4)?,
                amount_paisa: r.get(5)?,
                paid_to: r.get(6)?,
                reference_no: r.get(7)?,
                description: r.get(8)?,
                expense_date: r.get(9)?,
                created_by_name: r.get(10)?,
                created_at: r.get(11)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(ExpensePage {
        items,
        total,
        total_amount_paisa,
    })
}

pub fn create_expense(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: CreateExpenseInput,
) -> AppResult<ExpenseDto> {
    let ctx = require_permission(conn, session_token, "expenses.manage")?;
    let method = input.payment_method.trim().to_uppercase();
    if !PAYMENT_METHODS.contains(&method.as_str()) {
        return Err(AppError::Validation(format!("Unknown payment method '{method}'")));
    }
    if input.amount_paisa <= 0 {
        return Err(AppError::Validation("Expense amount must be greater than zero".into()));
    }
    check_money("Expense amount", input.amount_paisa)?;
    let paid_to = require_text("Paid to", &input.paid_to, 0, 100)?;
    let description = require_text("Description", &input.description, 3, 300)?;
    let expense_date = require_text("Expense date", &input.expense_date, 8, 20)?;
    let reference = require_text("Reference", input.reference_no.as_deref().unwrap_or(""), 0, 60)?;
    if method != "CASH" && reference.chars().count() < 3 {
        return Err(AppError::Validation(format!(
            "{method} expense requires a reference / transaction number"
        )));
    }

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let cat_name: Option<String> = tx
        .query_row(
            "SELECT name FROM expense_categories WHERE id = ?1 AND is_active = 1",
            params![input.category_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(category_name) = cat_name else {
        return Err(AppError::NotFound("Expense category not found".into()));
    };

    // If paid in CASH while a cash shift is open at this location, link it and ensure drawer has funds.
    let cash_session_id: Option<String> = if method == "CASH" {
        let open_id: Option<String> = tx
            .query_row(
                "SELECT id FROM cash_sessions WHERE location_id = ?1 AND status = 'OPEN'",
                params![ctx.location_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(sid) = &open_id {
            let avail = expected_cash(&tx, sid)?;
            if input.amount_paisa > avail {
                return Err(AppError::Validation(format!(
                    "Cash drawer only holds {}; cannot pay cash expense of {}",
                    format_pkr(avail),
                    format_pkr(input.amount_paisa)
                )));
            }
        }
        open_id
    } else {
        None
    };

    let id = new_id();
    let expense_no = next_document_no(&tx, &ctx.location_id, "EXP")?;
    let now = utc_now_iso();
    tx.execute(
        "INSERT INTO expenses (
            id, expense_no, location_id, cash_session_id, category_id, payment_method,
            amount_paisa, paid_to, reference_no, description, expense_date, created_by, device_id, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            id, expense_no, ctx.location_id, cash_session_id, input.category_id, method,
            input.amount_paisa, paid_to, reference, description, expense_date, ctx.user_id, device_id, now
        ],
    )?;

    let after = json!({
        "expenseNo": expense_no,
        "category": category_name,
        "method": method,
        "amountPaisa": input.amount_paisa,
        "paidTo": paid_to,
        "description": description,
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "EXPENSE_CREATED",
            entity_type: "expense",
            entity_id: &id,
            before: None,
            after: Some(&after),
        },
    )?;
    tx.commit()?;

    Ok(ExpenseDto {
        id,
        expense_no,
        location_code: ctx.location_code,
        category_name,
        payment_method: method,
        amount_paisa: input.amount_paisa,
        paid_to,
        reference_no: reference,
        description,
        expense_date,
        created_by_name: ctx.full_name,
        created_at: now,
    })
}

pub fn list_bank_digital_accounts(
    conn: &Connection,
    session_token: &str,
) -> AppResult<Vec<BankDigitalAccountDto>> {
    let ctx = authenticate_session(conn, session_token)?;
    if !has_perm(&ctx, "expenses.manage") && !has_perm(&ctx, "reports.view") && !has_perm(&ctx, "settings.manage") {
        return Err(AppError::Forbidden("expenses.manage".into()));
    }
    let mut stmt = conn.prepare(
        "SELECT a.id, a.location_id, l.code, a.account_type, a.account_name, a.account_number, a.is_active
         FROM bank_digital_accounts a
         LEFT JOIN locations l ON l.id = a.location_id
         ORDER BY a.account_type, a.account_name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(BankDigitalAccountDto {
            id: r.get(0)?,
            location_id: r.get(1)?,
            location_code: r.get(2)?,
            account_type: r.get(3)?,
            account_name: r.get(4)?,
            account_number: r.get(5)?,
            is_active: r.get::<_, i64>(6)? == 1,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn save_bank_digital_account(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: SaveBankDigitalAccountInput,
) -> AppResult<BankDigitalAccountDto> {
    let ctx = require_permission(conn, session_token, "expenses.manage")?;
    let account_type = input.account_type.trim().to_uppercase();
    if !matches!(account_type.as_str(), "BANK" | "CARD_POS" | "JAZZCASH" | "EASYPAISA") {
        return Err(AppError::Validation(
            "Account type must be BANK, CARD_POS, JAZZCASH, or EASYPAISA".into(),
        ));
    }
    let account_name = require_text("Account name", &input.account_name, 2, 100)?;
    let account_number = require_text("Account number", &input.account_number, 0, 60)?;
    let loc_id = input.location_id.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let now = utc_now_iso();
    let (id, action) = match input.account_id.as_deref().filter(|s| !s.is_empty()) {
        None => {
            let id = new_id();
            tx.execute(
                "INSERT INTO bank_digital_accounts (id, location_id, account_type, account_name, account_number, is_active, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                params![id, loc_id, account_type, account_name, account_number, input.is_active as i64, now],
            )?;
            (id, "DIGITAL_ACCOUNT_CREATED")
        }
        Some(aid) => {
            tx.execute(
                "UPDATE bank_digital_accounts
                 SET location_id = ?1, account_type = ?2, account_name = ?3, account_number = ?4, is_active = ?5, updated_at = ?6
                 WHERE id = ?7",
                params![loc_id, account_type, account_name, account_number, input.is_active as i64, now, aid],
            )?;
            (aid.to_string(), "DIGITAL_ACCOUNT_UPDATED")
        }
    };
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action,
            entity_type: "bank_digital_account",
            entity_id: &id,
            before: None,
            after: Some(&json!({ "accountType": account_type, "accountName": account_name })),
        },
    )?;
    tx.commit()?;

    Ok(conn.query_row(
        "SELECT a.id, a.location_id, l.code, a.account_type, a.account_name, a.account_number, a.is_active
         FROM bank_digital_accounts a LEFT JOIN locations l ON l.id = a.location_id WHERE a.id = ?1",
        params![id],
        |r| {
            Ok(BankDigitalAccountDto {
                id: r.get(0)?,
                location_id: r.get(1)?,
                location_code: r.get(2)?,
                account_type: r.get(3)?,
                account_name: r.get(4)?,
                account_number: r.get(5)?,
                is_active: r.get::<_, i64>(6)? == 1,
            })
        },
    )?)
}

pub fn list_digital_ledger(
    conn: &Connection,
    session_token: &str,
    method_filter: Option<String>,
) -> AppResult<DigitalLedgerResponse> {
    let ctx = authenticate_session(conn, session_token)?;
    if !has_perm(&ctx, "expenses.manage") && !has_perm(&ctx, "reports.view") {
        return Err(AppError::Forbidden("reports.view".into()));
    }

    let method = method_filter
        .as_deref()
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty());

    let mut stmt = conn.prepare(
        "SELECT id, source_type, reference_doc, method, direction, amount_paisa, reference_no, occurred_at
         FROM (
            SELECT sp.id, 'SALE' AS source_type, s.invoice_no AS reference_doc, sp.method, 'INFLOW' AS direction,
                   sp.amount_paisa, sp.reference_no, sp.paid_at AS occurred_at
            FROM sale_payments sp JOIN sales s ON s.id = sp.sale_id
            WHERE sp.location_id = ?1 AND sp.method <> 'CASH'
            UNION ALL
            SELECT rr.id, 'REFUND' AS source_type, sr.return_no AS reference_doc, rr.method, 'OUTFLOW' AS direction,
                   rr.amount_paisa, rr.reference_no, rr.refunded_at AS occurred_at
            FROM return_refunds rr JOIN sales_returns sr ON sr.id = rr.sales_return_id
            WHERE rr.location_id = ?1 AND rr.method <> 'CASH'
            UNION ALL
            SELECT e.id, 'EXPENSE' AS source_type, e.expense_no AS reference_doc, e.payment_method AS method, 'OUTFLOW' AS direction,
                   e.amount_paisa, e.reference_no, e.created_at AS occurred_at
            FROM expenses e
            WHERE e.location_id = ?1 AND e.payment_method <> 'CASH'
         )
         WHERE (?2 IS NULL OR method = ?2)
         ORDER BY occurred_at DESC
         LIMIT 200",
    )?;
    let items = stmt
        .query_map(params![ctx.location_id, method], |r| {
            Ok(DigitalPaymentLedgerItem {
                id: r.get(0)?,
                source_type: r.get(1)?,
                reference_doc: r.get(2)?,
                method: r.get(3)?,
                direction: r.get(4)?,
                amount_paisa: r.get(5)?,
                reference_no: r.get(6)?,
                occurred_at: r.get(7)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut summaries = Vec::new();
    for m in ["BANK_TRANSFER", "CARD", "JAZZCASH", "EASYPAISA"] {
        let inflows: i64 = conn.query_row(
            "SELECT COALESCE(SUM(amount_paisa), 0) FROM sale_payments WHERE location_id = ?1 AND method = ?2",
            params![ctx.location_id, m],
            |r| r.get(0),
        )?;
        let out_ref: i64 = conn.query_row(
            "SELECT COALESCE(SUM(amount_paisa), 0) FROM return_refunds WHERE location_id = ?1 AND method = ?2",
            params![ctx.location_id, m],
            |r| r.get(0),
        )?;
        let out_exp: i64 = conn.query_row(
            "SELECT COALESCE(SUM(amount_paisa), 0) FROM expenses WHERE location_id = ?1 AND payment_method = ?2",
            params![ctx.location_id, m],
            |r| r.get(0),
        )?;
        let outflows = out_ref + out_exp;
        summaries.push(DigitalMethodSummary {
            method: m.to_string(),
            inflows_paisa: inflows,
            outflows_paisa: outflows,
            net_paisa: inflows - outflows,
        });
    }

    Ok(DigitalLedgerResponse { summaries, items })
}
