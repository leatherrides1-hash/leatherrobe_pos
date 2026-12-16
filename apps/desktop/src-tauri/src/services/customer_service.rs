//! Minimal customer records needed by the POS (search + quick add). The full customer
//! management screens (edit, history, balances) arrive in Phase 4.

use rusqlite::{params, params_from_iter, types::Value, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::audit::{record_audit, AuditEntry};
use crate::auth::{authenticate_session, require_permission};
use crate::error::{is_constraint_violation, AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::services::common::{has_perm, like_terms, next_document_no, page_bounds, require_text, to_json};

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CustomerDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub phone: String,
    pub email: String,
    pub customer_type: String,
    pub address: String,
    pub city: String,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCustomerInput {
    pub customer_id: String,
    pub name: String,
    pub phone: String,
    pub email: Option<String>,
    pub customer_type: String,
    pub address: Option<String>,
    pub city: Option<String>,
    pub notes: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerListPage {
    pub items: Vec<CustomerDto>,
    pub total: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerSaleHistoryItem {
    pub sale_id: String,
    pub invoice_no: String,
    pub location_code: String,
    pub total_paisa: i64,
    pub sold_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerHistoryDto {
    pub customer: CustomerDto,
    pub visit_count: i64,
    pub total_spent_paisa: i64,
    pub recent_sales: Vec<CustomerSaleHistoryItem>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCustomerInput {
    pub name: String,
    pub phone: String,
    pub email: Option<String>,
    pub customer_type: String,
    pub address: Option<String>,
    pub city: Option<String>,
}

const CUSTOMER_SELECT: &str =
    "SELECT id, code, name, phone, email, customer_type, address, city, is_active FROM customers";

fn map_customer(r: &rusqlite::Row<'_>) -> rusqlite::Result<CustomerDto> {
    Ok(CustomerDto {
        id: r.get(0)?,
        code: r.get(1)?,
        name: r.get(2)?,
        phone: r.get(3)?,
        email: r.get(4)?,
        customer_type: r.get(5)?,
        address: r.get(6)?,
        city: r.get(7)?,
        is_active: r.get::<_, i64>(8)? == 1,
    })
}

/// Keeps digits and a single leading '+', so "0300-1234567" and "0300 1234567" are the same.
pub fn normalize_phone(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let plus = trimmed.starts_with('+');
    let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
    if !(7..=15).contains(&digits.len()) {
        return Err(AppError::Validation(
            "Phone number must contain 7 to 15 digits".into(),
        ));
    }
    Ok(if plus { format!("+{digits}") } else { digits })
}

pub fn search_customers(
    conn: &Connection,
    session_token: &str,
    query: &str,
    limit: Option<i64>,
) -> AppResult<Vec<CustomerDto>> {
    let ctx = authenticate_session(conn, session_token)?;
    if !has_perm(&ctx, "pos.checkout") && !has_perm(&ctx, "customers.manage") {
        return Err(AppError::Forbidden("customers.manage".into()));
    }
    let limit = limit.unwrap_or(15).clamp(1, 50);

    let mut sql = format!("{CUSTOMER_SELECT} WHERE is_active = 1");
    let mut values: Vec<Value> = Vec::new();
    for term in like_terms(Some(query)) {
        sql.push_str(
            " AND (name LIKE ? ESCAPE '\\' OR phone LIKE ? ESCAPE '\\' OR code LIKE ? ESCAPE '\\')",
        );
        for _ in 0..3 {
            values.push(Value::Text(term.clone()));
        }
    }
    sql.push_str(" ORDER BY name COLLATE NOCASE LIMIT ?");
    values.push(Value::Integer(limit));

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(values.iter()), map_customer)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_customer(conn: &Connection, customer_id: &str) -> AppResult<CustomerDto> {
    conn.query_row(
        &format!("{CUSTOMER_SELECT} WHERE id = ?1"),
        params![customer_id],
        map_customer,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Customer not found".into()))
}

pub fn create_customer(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: CreateCustomerInput,
) -> AppResult<CustomerDto> {
    let ctx = require_permission(conn, session_token, "customers.manage")?;
    let name = require_text("Customer name", &input.name, 2, 100)?;
    let phone = normalize_phone(&input.phone)?;
    let email = require_text("Email", input.email.as_deref().unwrap_or(""), 0, 100)?;
    let address = require_text("Address", input.address.as_deref().unwrap_or(""), 0, 300)?;
    let city = require_text("City", input.city.as_deref().unwrap_or(""), 0, 60)?;
    let customer_type = input.customer_type.trim().to_uppercase();
    if !matches!(customer_type.as_str(), "RETAIL" | "WHOLESALE") {
        return Err(AppError::Validation("Customer type must be RETAIL or WHOLESALE".into()));
    }

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !phone.is_empty() {
        let taken: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM customers WHERE phone = ?1)",
            params![phone],
            |r| r.get(0),
        )?;
        if taken {
            return Err(AppError::Conflict(format!(
                "A customer with phone {phone} already exists"
            )));
        }
    }

    let id = new_id();
    let code = next_document_no(&tx, &ctx.location_id, "CUS")?;
    let now = utc_now_iso();
    match tx.execute(
        "INSERT INTO customers (id, code, name, phone, email, customer_type, address, city, notes, is_active, created_by, created_at, updated_at, version)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, '', 1, ?9, ?10, ?10, 1)",
        params![id, code, name, phone, email, customer_type, address, city, ctx.user_id, now],
    ) {
        Ok(_) => {}
        Err(e) if is_constraint_violation(&e) => {
            return Err(AppError::Conflict("Customer already exists".into()))
        }
        Err(e) => return Err(e.into()),
    }

    let created = get_customer(&tx, &id)?;
    let after = to_json(&created)?;
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "CUSTOMER_CREATED",
            entity_type: "customer",
            entity_id: &id,
            before: None,
            after: Some(&after),
        },
    )?;
    tx.commit()?;
    Ok(created)
}

pub fn list_customers(
    conn: &Connection,
    session_token: &str,
    search: Option<String>,
    customer_type: Option<String>,
    include_inactive: bool,
    limit: Option<i64>,
    offset: Option<i64>,
) -> AppResult<CustomerListPage> {
    require_permission(conn, session_token, "customers.manage")?;
    let (limit, offset) = page_bounds(limit, offset, 50, 200);

    let mut where_sql = String::from(" WHERE (? = 1 OR is_active = 1)");
    let mut values: Vec<Value> = vec![Value::Integer(include_inactive as i64)];
    if let Some(ct) = customer_type.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        where_sql.push_str(" AND customer_type = ?");
        values.push(Value::Text(ct.to_uppercase()));
    }
    for term in like_terms(search.as_deref()) {
        where_sql.push_str(
            " AND (name LIKE ? ESCAPE '\\' OR phone LIKE ? ESCAPE '\\' OR code LIKE ? ESCAPE '\\' OR city LIKE ? ESCAPE '\\')",
        );
        for _ in 0..4 {
            values.push(Value::Text(term.clone()));
        }
    }

    let total: i64 = conn.query_row(
        &format!("SELECT COUNT(*) FROM customers {where_sql}"),
        params_from_iter(values.iter()),
        |r| r.get(0),
    )?;
    let mut list_values = values.clone();
    list_values.push(Value::Integer(limit));
    list_values.push(Value::Integer(offset));
    let mut stmt = conn.prepare(&format!(
        "{CUSTOMER_SELECT} {where_sql} ORDER BY name COLLATE NOCASE, code LIMIT ? OFFSET ?"
    ))?;
    let items = stmt
        .query_map(params_from_iter(list_values.iter()), map_customer)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CustomerListPage { items, total })
}

pub fn update_customer(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: UpdateCustomerInput,
) -> AppResult<CustomerDto> {
    let ctx = require_permission(conn, session_token, "customers.manage")?;
    let name = require_text("Customer name", &input.name, 2, 100)?;
    let phone = normalize_phone(&input.phone)?;
    let email = require_text("Email", input.email.as_deref().unwrap_or(""), 0, 100)?;
    let address = require_text("Address", input.address.as_deref().unwrap_or(""), 0, 300)?;
    let city = require_text("City", input.city.as_deref().unwrap_or(""), 0, 60)?;
    let notes = require_text("Notes", input.notes.as_deref().unwrap_or(""), 0, 300)?;
    let customer_type = input.customer_type.trim().to_uppercase();
    if !matches!(customer_type.as_str(), "RETAIL" | "WHOLESALE") {
        return Err(AppError::Validation("Customer type must be RETAIL or WHOLESALE".into()));
    }

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let prev = get_customer(&tx, &input.customer_id)?;
    if !phone.is_empty() {
        let taken: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM customers WHERE phone = ?1 AND id <> ?2)",
            params![phone, input.customer_id],
            |r| r.get(0),
        )?;
        if taken {
            return Err(AppError::Conflict(format!("Phone {phone} belongs to another customer")));
        }
    }

    tx.execute(
        "UPDATE customers
         SET name = ?1, phone = ?2, email = ?3, customer_type = ?4, address = ?5, city = ?6,
             notes = ?7, is_active = ?8, updated_at = ?9, version = version + 1
         WHERE id = ?10",
        params![
            name, phone, email, customer_type, address, city, notes,
            input.is_active as i64, utc_now_iso(), input.customer_id
        ],
    )?;
    let after = get_customer(&tx, &input.customer_id)?;
    let before_json = to_json(&prev)?;
    let after_json = to_json(&after)?;
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "CUSTOMER_UPDATED",
            entity_type: "customer",
            entity_id: &input.customer_id,
            before: Some(&before_json),
            after: Some(&after_json),
        },
    )?;
    tx.commit()?;
    Ok(after)
}

pub fn get_customer_history(
    conn: &Connection,
    session_token: &str,
    customer_id: &str,
) -> AppResult<CustomerHistoryDto> {
    require_permission(conn, session_token, "customers.manage")?;
    let customer = get_customer(conn, customer_id)?;
    let (visit_count, total_spent_paisa): (i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(total_paisa), 0) FROM sales WHERE customer_id = ?1",
        params![customer_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut stmt = conn.prepare(
        "SELECT s.id, s.invoice_no, l.code, s.total_paisa, s.sold_at
         FROM sales s JOIN locations l ON l.id = s.location_id
         WHERE s.customer_id = ?1
         ORDER BY s.sold_at DESC LIMIT 30",
    )?;
    let recent_sales = stmt
        .query_map(params![customer_id], |r| {
            Ok(CustomerSaleHistoryItem {
                sale_id: r.get(0)?,
                invoice_no: r.get(1)?,
                location_code: r.get(2)?,
                total_paisa: r.get(3)?,
                sold_at: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CustomerHistoryDto {
        customer,
        visit_count,
        total_spent_paisa,
        recent_sales,
    })
}
