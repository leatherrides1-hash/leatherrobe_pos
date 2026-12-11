use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::audit::{query_audit_logs, record_audit, AuditEntry, AuditLogFilter, AuditLogPage};
use crate::auth::{hash_secret, require_permission};
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::services::auth_service::{validate_password, validate_pin, LocationDto};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionDto {
    pub id: String,
    pub code: String,
    pub module: String,
    pub description: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub max_discount_bps: i64,
    pub is_system: bool,
    pub permission_codes: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRolePermissionsInput {
    pub role_id: String,
    pub max_discount_bps: i64,
    pub permission_codes: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserDto {
    pub id: String,
    pub username: String,
    pub full_name: String,
    pub role_id: String,
    pub role_name: String,
    pub default_location_id: String,
    pub default_location_name: String,
    pub location_ids: Vec<String>,
    pub has_pin: bool,
    pub is_active: bool,
    pub last_login_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserInput {
    pub username: String,
    pub full_name: String,
    pub password: String,
    pub pin: Option<String>,
    pub role_id: String,
    pub default_location_id: String,
    pub location_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUserInput {
    pub user_id: String,
    pub full_name: String,
    pub role_id: String,
    pub default_location_id: String,
    pub location_ids: Vec<String>,
    pub is_active: bool,
    pub reset_password: Option<String>,
    pub reset_pin: Option<String>,
}

pub fn list_locations(conn: &Connection, session_token: &str) -> AppResult<Vec<LocationDto>> {
    let _ = require_permission(conn, session_token, "locations.view")?;
    let mut stmt = conn.prepare(
        "SELECT id, code, name, location_type, invoice_prefix, address, phone, is_active
         FROM locations
         ORDER BY CASE location_type WHEN 'FACTORY' THEN 1 WHEN 'WAREHOUSE' THEN 2 ELSE 3 END, code",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(LocationDto {
            id: r.get(0)?,
            code: r.get(1)?,
            name: r.get(2)?,
            location_type: r.get(3)?,
            invoice_prefix: r.get(4)?,
            address: r.get(5)?,
            phone: r.get(6)?,
            is_active: r.get::<_, i64>(7)? == 1,
        })
    })?;
    let mut out = Vec::new();
    for loc in rows {
        out.push(loc?);
    }
    Ok(out)
}

pub fn list_permissions(conn: &Connection, session_token: &str) -> AppResult<Vec<PermissionDto>> {
    let _ = require_permission(conn, session_token, "roles.view")?;
    let mut stmt = conn.prepare(
        "SELECT id, code, module, description FROM permissions ORDER BY module, code",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(PermissionDto {
            id: r.get(0)?,
            code: r.get(1)?,
            module: r.get(2)?,
            description: r.get(3)?,
        })
    })?;
    let mut out = Vec::new();
    for p in rows {
        out.push(p?);
    }
    Ok(out)
}

pub fn list_roles(conn: &Connection, session_token: &str) -> AppResult<Vec<RoleDto>> {
    let _ = require_permission(conn, session_token, "roles.view")?;
    let mut stmt = conn.prepare(
        "SELECT id, name, description, max_discount_bps, is_system FROM roles ORDER BY name",
    )?;
    let role_rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, i64>(4)? == 1,
        ))
    })?;

    let mut roles = Vec::new();
    for row in role_rows {
        let (id, name, description, max_discount_bps, is_system) = row?;
        let mut p_stmt = conn.prepare(
            "SELECT p.code
             FROM role_permissions rp
             JOIN permissions p ON p.id = rp.permission_id
             WHERE rp.role_id = ?1
             ORDER BY p.code",
        )?;
        let perms = p_stmt
            .query_map(params![id], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        roles.push(RoleDto {
            id,
            name,
            description,
            max_discount_bps,
            is_system,
            permission_codes: perms,
        });
    }
    Ok(roles)
}

pub fn update_role_permissions(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: UpdateRolePermissionsInput,
) -> AppResult<RoleDto> {
    let ctx = require_permission(conn, session_token, "roles.manage")?;
    if !(0..=10_000).contains(&input.max_discount_bps) {
        return Err(AppError::Validation(
            "Max discount basis points must be between 0 and 10000".into(),
        ));
    }

    let role_row = conn.query_row(
        "SELECT name, description, max_discount_bps, is_system FROM roles WHERE id = ?1",
        params![input.role_id],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)? == 1,
            ))
        },
    );
    let (role_name, description, prev_bps, is_system) = match role_row {
        Ok(v) => v,
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Err(AppError::NotFound("Role not found".into()))
        }
        Err(e) => return Err(AppError::Database(e)),
    };

    if role_name == "ADMIN" {
        for required in ["roles.manage", "users.manage", "audit.view"] {
            if !input.permission_codes.iter().any(|c| c == required) {
                return Err(AppError::Validation(format!(
                    "ADMIN role must retain '{required}' permission"
                )));
            }
        }
    }

    let prev_codes: Vec<String> = {
        let mut s = conn.prepare(
            "SELECT p.code FROM role_permissions rp JOIN permissions p ON p.id = rp.permission_id WHERE rp.role_id = ?1 ORDER BY p.code",
        )?;
        let rows = s.query_map(params![input.role_id], |r| r.get::<_, String>(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let now = utc_now_iso();
    tx.execute(
        "UPDATE roles SET max_discount_bps = ?1, updated_at = ?2 WHERE id = ?3",
        params![input.max_discount_bps, now, input.role_id],
    )?;
    tx.execute(
        "DELETE FROM role_permissions WHERE role_id = ?1",
        params![input.role_id],
    )?;

    for code in &input.permission_codes {
        let perm_id: Option<String> = tx
            .query_row(
                "SELECT id FROM permissions WHERE code = ?1",
                params![code],
                |r| r.get(0),
            )
            .ok();
        let Some(pid) = perm_id else {
            return Err(AppError::Validation(format!("Unknown permission '{code}'")));
        };
        tx.execute(
            "INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (?1, ?2)",
            params![input.role_id, pid],
        )?;
    }

    let before = serde_json::json!({
        "roleName": role_name,
        "maxDiscountBps": prev_bps,
        "permissionCodes": prev_codes,
    });
    let after = serde_json::json!({
        "roleName": role_name,
        "maxDiscountBps": input.max_discount_bps,
        "permissionCodes": input.permission_codes,
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "ROLE_UPDATED",
            entity_type: "role",
            entity_id: &input.role_id,
            before: Some(&before),
            after: Some(&after),
        },
    )?;

    tx.commit()?;

    let updated_codes: Vec<String> = {
        let mut s = conn.prepare(
            "SELECT p.code FROM role_permissions rp JOIN permissions p ON p.id = rp.permission_id WHERE rp.role_id = ?1 ORDER BY p.code",
        )?;
        let rows = s.query_map(params![input.role_id], |r| r.get::<_, String>(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };

    Ok(RoleDto {
        id: input.role_id,
        name: role_name,
        description,
        max_discount_bps: input.max_discount_bps,
        is_system,
        permission_codes: updated_codes,
    })
}

pub fn list_users(conn: &Connection, session_token: &str) -> AppResult<Vec<UserDto>> {
    let _ = require_permission(conn, session_token, "users.view")?;
    let mut stmt = conn.prepare(
        "SELECT
            u.id, u.username, u.full_name, u.role_id, r.name,
            u.default_location_id, l.name, u.pin_hash IS NOT NULL,
            u.is_active, u.last_login_at, u.created_at
         FROM users u
         JOIN roles r ON r.id = u.role_id
         JOIN locations l ON l.id = u.default_location_id
         ORDER BY u.username",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
            r.get::<_, bool>(7)?,
            r.get::<_, i64>(8)? == 1,
            r.get::<_, Option<String>>(9)?,
            r.get::<_, String>(10)?,
        ))
    })?;

    let mut users = Vec::new();
    for row in rows {
        let (
            id,
            username,
            full_name,
            role_id,
            role_name,
            default_location_id,
            default_location_name,
            has_pin,
            is_active,
            last_login_at,
            created_at,
        ) = row?;

        let mut loc_stmt =
            conn.prepare("SELECT location_id FROM user_locations WHERE user_id = ?1 ORDER BY location_id")?;
        let location_ids = loc_stmt
            .query_map(params![id], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;

        users.push(UserDto {
            id,
            username,
            full_name,
            role_id,
            role_name,
            default_location_id,
            default_location_name,
            location_ids,
            has_pin,
            is_active,
            last_login_at,
            created_at,
        });
    }
    Ok(users)
}

pub fn create_user(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: CreateUserInput,
) -> AppResult<UserDto> {
    let ctx = require_permission(conn, session_token, "users.manage")?;
    let username = input.username.trim().to_lowercase();
    let full_name = input.full_name.trim().to_string();

    if username.len() < 3 || !username.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') {
        return Err(AppError::Validation(
            "Username must be at least 3 characters (letters, digits, '.', '_')".into(),
        ));
    }
    if full_name.len() < 2 {
        return Err(AppError::Validation("Full name is required".into()));
    }
    validate_password(&input.password)?;

    let pin_hash = match input.pin.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(pin) => {
            validate_pin(pin)?;
            Some(hash_secret(pin)?)
        }
        None => None,
    };

    let mut assigned_locations = input.location_ids;
    if !assigned_locations.iter().any(|id| id == &input.default_location_id) {
        assigned_locations.push(input.default_location_id.clone());
    }

    let password_hash = hash_secret(&input.password)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM users WHERE LOWER(username) = ?1)",
        params![username],
        |r| r.get(0),
    )?;
    if exists {
        return Err(AppError::Conflict(format!("Username '{username}' already exists")));
    }

    let role_exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM roles WHERE id = ?1)",
        params![input.role_id],
        |r| r.get(0),
    )?;
    if !role_exists {
        return Err(AppError::Validation("Selected role does not exist".into()));
    }

    for loc_id in &assigned_locations {
        let loc_ok: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM locations WHERE id = ?1 AND is_active = 1)",
            params![loc_id],
            |r| r.get(0),
        )?;
        if !loc_ok {
            return Err(AppError::Validation(format!(
                "Location '{loc_id}' is missing or inactive"
            )));
        }
    }

    let user_id = new_id();
    let now = utc_now_iso();
    tx.execute(
        "INSERT INTO users (
            id, username, full_name, password_hash, pin_hash, role_id,
            default_location_id, is_active, created_at, updated_at, version
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?8, 1)",
        params![
            user_id,
            username,
            full_name,
            password_hash,
            pin_hash,
            input.role_id,
            input.default_location_id,
            now
        ],
    )?;

    for loc_id in &assigned_locations {
        tx.execute(
            "INSERT OR IGNORE INTO user_locations (user_id, location_id) VALUES (?1, ?2)",
            params![user_id, loc_id],
        )?;
    }

    let after = serde_json::json!({
        "username": username,
        "fullName": full_name,
        "roleId": input.role_id,
        "defaultLocationId": input.default_location_id,
        "locationIds": assigned_locations,
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "USER_CREATED",
            entity_type: "user",
            entity_id: &user_id,
            before: None,
            after: Some(&after),
        },
    )?;

    tx.commit()?;
    fetch_user_by_id(conn, &user_id)
}

pub fn update_user(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: UpdateUserInput,
) -> AppResult<UserDto> {
    let ctx = require_permission(conn, session_token, "users.manage")?;
    let full_name = input.full_name.trim().to_string();
    if full_name.len() < 2 {
        return Err(AppError::Validation("Full name is required".into()));
    }

    if !input.is_active && input.user_id == ctx.user_id {
        return Err(AppError::Validation(
            "You cannot deactivate your own logged-in account".into(),
        ));
    }

    let mut assigned_locations = input.location_ids;
    if !assigned_locations.iter().any(|id| id == &input.default_location_id) {
        assigned_locations.push(input.default_location_id.clone());
    }

    let reset_pwd_hash = match input.reset_password.as_deref().filter(|s| !s.is_empty()) {
        Some(pwd) => {
            validate_password(pwd)?;
            Some(hash_secret(pwd)?)
        }
        None => None,
    };

    let reset_pin_hash = match input.reset_pin.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(pin) => {
            validate_pin(pin)?;
            Some(hash_secret(pin)?)
        }
        None => None,
    };

    let prev = fetch_user_by_id(conn, &input.user_id)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if prev.role_name == "ADMIN" && (!input.is_active || input.role_id != prev.role_id) {
        let active_admins: i64 = tx.query_row(
            "SELECT COUNT(*) FROM users u JOIN roles r ON r.id = u.role_id WHERE r.name = 'ADMIN' AND u.is_active = 1",
            [],
            |r| r.get(0),
        )?;
        if active_admins <= 1 {
            return Err(AppError::Validation(
                "At least one active ADMIN account must remain in the system".into(),
            ));
        }
    }

    let now = utc_now_iso();
    tx.execute(
        "UPDATE users
         SET full_name = ?1,
             role_id = ?2,
             default_location_id = ?3,
             is_active = ?4,
             password_hash = COALESCE(?5, password_hash),
             pin_hash = COALESCE(?6, pin_hash),
             updated_at = ?7,
             version = version + 1
         WHERE id = ?8",
        params![
            full_name,
            input.role_id,
            input.default_location_id,
            if input.is_active { 1 } else { 0 },
            reset_pwd_hash,
            reset_pin_hash,
            now,
            input.user_id
        ],
    )?;

    tx.execute(
        "DELETE FROM user_locations WHERE user_id = ?1",
        params![input.user_id],
    )?;
    for loc_id in &assigned_locations {
        tx.execute(
            "INSERT OR IGNORE INTO user_locations (user_id, location_id) VALUES (?1, ?2)",
            params![input.user_id, loc_id],
        )?;
    }

    if !input.is_active {
        tx.execute(
            "UPDATE sessions SET revoked_at = ?1 WHERE user_id = ?2 AND revoked_at IS NULL",
            params![now, input.user_id],
        )?;
    }

    let before = serde_json::json!({
        "fullName": prev.full_name,
        "roleId": prev.role_id,
        "defaultLocationId": prev.default_location_id,
        "locationIds": prev.location_ids,
        "isActive": prev.is_active,
    });
    let after = serde_json::json!({
        "fullName": full_name,
        "roleId": input.role_id,
        "defaultLocationId": input.default_location_id,
        "locationIds": assigned_locations,
        "isActive": input.is_active,
        "passwordReset": reset_pwd_hash.is_some(),
        "pinReset": reset_pin_hash.is_some(),
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "USER_UPDATED",
            entity_type: "user",
            entity_id: &input.user_id,
            before: Some(&before),
            after: Some(&after),
        },
    )?;

    tx.commit()?;
    fetch_user_by_id(conn, &input.user_id)
}

pub fn list_audit_logs(
    conn: &Connection,
    session_token: &str,
    filter: AuditLogFilter,
) -> AppResult<AuditLogPage> {
    let _ = require_permission(conn, session_token, "audit.view")?;
    query_audit_logs(conn, &filter)
}

fn fetch_user_by_id(conn: &Connection, user_id: &str) -> AppResult<UserDto> {
    let row = conn.query_row(
        "SELECT
            u.id, u.username, u.full_name, u.role_id, r.name,
            u.default_location_id, l.name, u.pin_hash IS NOT NULL,
            u.is_active, u.last_login_at, u.created_at
         FROM users u
         JOIN roles r ON r.id = u.role_id
         JOIN locations l ON l.id = u.default_location_id
         WHERE u.id = ?1",
        params![user_id],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, bool>(7)?,
                r.get::<_, i64>(8)? == 1,
                r.get::<_, Option<String>>(9)?,
                r.get::<_, String>(10)?,
            ))
        },
    );
    let (
        id,
        username,
        full_name,
        role_id,
        role_name,
        default_location_id,
        default_location_name,
        has_pin,
        is_active,
        last_login_at,
        created_at,
    ) = match row {
        Ok(v) => v,
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Err(AppError::NotFound("User not found".into()))
        }
        Err(e) => return Err(AppError::Database(e)),
    };

    let mut loc_stmt =
        conn.prepare("SELECT location_id FROM user_locations WHERE user_id = ?1 ORDER BY location_id")?;
    let location_ids = loc_stmt
        .query_map(params![id], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(UserDto {
        id,
        username,
        full_name,
        role_id,
        role_name,
        default_location_id,
        default_location_name,
        location_ids,
        has_pin,
        is_active,
        last_login_at,
        created_at,
    })
}
