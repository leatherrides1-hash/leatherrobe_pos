//! Factory and retail employee management.

use rusqlite::{params, params_from_iter, types::Value, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::audit::{record_audit, AuditEntry};
use crate::auth::require_permission;
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::services::common::{check_money, like_terms, next_document_no, require_text, to_json};
use crate::services::customer_service::normalize_phone;

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EmployeeDto {
    pub id: String,
    pub employee_code: String,
    pub full_name: String,
    pub phone: String,
    pub cnic_last4: String,
    pub designation: String,
    pub location_id: String,
    pub location_code: String,
    pub location_name: String,
    pub user_id: Option<String>,
    pub username: Option<String>,
    pub hire_date: String,
    pub base_salary_paisa: i64,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveEmployeeInput {
    pub employee_id: Option<String>,
    pub full_name: String,
    pub phone: String,
    pub cnic_last4: Option<String>,
    pub designation: String,
    pub location_id: String,
    pub user_id: Option<String>,
    pub hire_date: String,
    pub base_salary_paisa: i64,
    pub is_active: bool,
}

const EMP_SELECT: &str = "SELECT e.id, e.employee_code, e.full_name, e.phone, e.cnic_last4, e.designation,
        e.location_id, l.code, l.name, e.user_id, u.username, e.hire_date, e.base_salary_paisa,
        e.is_active, e.created_at
     FROM employees e
     JOIN locations l ON l.id = e.location_id
     LEFT JOIN users u ON u.id = e.user_id";

fn map_employee(r: &rusqlite::Row<'_>) -> rusqlite::Result<EmployeeDto> {
    Ok(EmployeeDto {
        id: r.get(0)?,
        employee_code: r.get(1)?,
        full_name: r.get(2)?,
        phone: r.get(3)?,
        cnic_last4: r.get(4)?,
        designation: r.get(5)?,
        location_id: r.get(6)?,
        location_code: r.get(7)?,
        location_name: r.get(8)?,
        user_id: r.get(9)?,
        username: r.get(10)?,
        hire_date: r.get(11)?,
        base_salary_paisa: r.get(12)?,
        is_active: r.get::<_, i64>(13)? == 1,
        created_at: r.get(14)?,
    })
}

pub fn list_employees(
    conn: &Connection,
    session_token: &str,
    location_id: Option<String>,
    search: Option<String>,
    include_inactive: bool,
) -> AppResult<Vec<EmployeeDto>> {
    let ctx = crate::auth::authenticate_session(conn, session_token)?;
    if !crate::services::common::has_perm(&ctx, "employees.manage")
        && !crate::services::common::has_perm(&ctx, "production.manage")
    {
        return Err(AppError::Forbidden("employees.manage".into()));
    }

    let mut sql = format!("{EMP_SELECT} WHERE (? = 1 OR e.is_active = 1)");
    let mut values: Vec<Value> = vec![Value::Integer(include_inactive as i64)];
    if let Some(loc) = location_id.as_deref().filter(|s| !s.is_empty()) {
        sql.push_str(" AND e.location_id = ?");
        values.push(Value::Text(loc.to_string()));
    }
    for term in like_terms(search.as_deref()) {
        sql.push_str(
            " AND (e.full_name LIKE ? ESCAPE '\\' OR e.employee_code LIKE ? ESCAPE '\\' OR e.designation LIKE ? ESCAPE '\\' OR e.phone LIKE ? ESCAPE '\\')",
        );
        for _ in 0..4 {
            values.push(Value::Text(term.clone()));
        }
    }
    sql.push_str(" ORDER BY e.full_name COLLATE NOCASE, e.employee_code");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(values.iter()), map_employee)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn fetch_employee(conn: &Connection, id: &str) -> AppResult<EmployeeDto> {
    conn.query_row(&format!("{EMP_SELECT} WHERE e.id = ?1"), params![id], map_employee)
        .optional()?
        .ok_or_else(|| AppError::NotFound("Employee not found".into()))
}

pub fn save_employee(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: SaveEmployeeInput,
) -> AppResult<EmployeeDto> {
    let ctx = require_permission(conn, session_token, "employees.manage")?;
    let full_name = require_text("Full name", &input.full_name, 2, 100)?;
    let phone = normalize_phone(&input.phone)?;
    let designation = require_text("Designation", &input.designation, 2, 60)?;
    let hire_date = require_text("Hire date", &input.hire_date, 8, 20)?;
    check_money("Base salary", input.base_salary_paisa)?;

    let cnic_last4 = input.cnic_last4.as_deref().unwrap_or("").trim().to_string();
    if !cnic_last4.is_empty() && (cnic_last4.len() != 4 || !cnic_last4.chars().all(|c| c.is_ascii_digit())) {
        return Err(AppError::Validation("CNIC last 4 must be exactly 4 digits".into()));
    }

    let user_id = input.user_id.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let loc_ok: bool = tx
        .query_row("SELECT is_active = 1 FROM locations WHERE id = ?1", params![input.location_id], |r| r.get(0))
        .unwrap_or(false);
    if !loc_ok {
        return Err(AppError::Validation("Selected location is missing or inactive".into()));
    }

    if let Some(uid) = &user_id {
        let user_ok: bool = tx
            .query_row("SELECT EXISTS(SELECT 1 FROM users WHERE id = ?1)", params![uid], |r| r.get(0))?;
        if !user_ok {
            return Err(AppError::NotFound("Linked user account not found".into()));
        }
        let self_id = input.employee_id.as_deref().unwrap_or("");
        let taken: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM employees WHERE user_id = ?1 AND id <> ?2)",
            params![uid, self_id],
            |r| r.get(0),
        )?;
        if taken {
            return Err(AppError::Conflict("This user account is already linked to another employee".into()));
        }
    }

    let now = utc_now_iso();
    let (id, action, before) = match input.employee_id.as_deref().filter(|s| !s.is_empty()) {
        None => {
            let id = new_id();
            let code = next_document_no(&tx, &input.location_id, "EMP")?;
            tx.execute(
                "INSERT INTO employees (
                    id, employee_code, full_name, phone, cnic_last4, designation, location_id,
                    user_id, hire_date, base_salary_paisa, is_active, created_by, created_at, updated_at, version
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13, 1)",
                params![
                    id, code, full_name, phone, cnic_last4, designation, input.location_id,
                    user_id, hire_date, input.base_salary_paisa, input.is_active as i64, ctx.user_id, now
                ],
            )?;
            (id, "EMPLOYEE_CREATED", None)
        }
        Some(eid) => {
            let prev = fetch_employee(&tx, eid)?;
            tx.execute(
                "UPDATE employees
                 SET full_name = ?1, phone = ?2, cnic_last4 = ?3, designation = ?4, location_id = ?5,
                     user_id = ?6, hire_date = ?7, base_salary_paisa = ?8, is_active = ?9,
                     updated_at = ?10, version = version + 1
                 WHERE id = ?11",
                params![
                    full_name, phone, cnic_last4, designation, input.location_id,
                    user_id, hire_date, input.base_salary_paisa, input.is_active as i64, now, eid
                ],
            )?;
            (eid.to_string(), "EMPLOYEE_UPDATED", Some(to_json(&prev)?))
        }
    };

    let after = fetch_employee(&tx, &id)?;
    let after_json = to_json(&after)?;
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action,
            entity_type: "employee",
            entity_id: &id,
            before: before.as_ref(),
            after: Some(&after_json),
        },
    )?;
    tx.commit()?;
    Ok(after)
}
