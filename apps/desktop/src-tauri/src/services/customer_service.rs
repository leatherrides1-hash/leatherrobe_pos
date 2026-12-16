//! Minimal customer records needed by the POS (search + quick add). The full customer
//! management screens (edit, history, balances) arrive in Phase 4.

use rusqlite::{params, params_from_iter, types::Value, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::audit::{record_audit, AuditEntry};
use crate::auth::{authenticate_session, require_permission};
use crate::error::{is_constraint_violation, AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::services::common::{has_perm, like_terms, next_document_no, require_text, to_json};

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
