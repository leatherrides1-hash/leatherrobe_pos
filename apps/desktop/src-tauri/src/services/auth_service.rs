use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::audit::{record_audit, AuditEntry};
use crate::auth::{
    authenticate_session, generate_session_token, hash_secret, record_manager_approval,
    session_expiry_iso, verify_secret, AuthContext,
};
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub location_type: String,
    pub invoice_prefix: String,
    pub address: String,
    pub phone: String,
    pub is_active: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapStatusDto {
    pub needs_initial_setup: bool,
    pub app_version: String,
    pub device_id: String,
    pub locations: Vec<LocationDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitializeAdminInput {
    pub username: String,
    pub full_name: String,
    pub password: String,
    pub pin: Option<String>,
    pub factory_name: Option<String>,
    pub outlet_name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginInput {
    pub username: String,
    pub password: String,
    pub location_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDto {
    pub session_token: String,
    pub user_id: String,
    pub username: String,
    pub full_name: String,
    pub role_id: String,
    pub role_name: String,
    pub max_discount_bps: i64,
    pub location_id: String,
    pub location_code: String,
    pub location_name: String,
    pub location_type: String,
    pub permissions: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangePasswordInput {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagerApprovalInput {
    pub manager_username: String,
    pub manager_secret: String,
    pub action_type: String,
    pub target_entity: String,
    pub target_id: String,
    pub reason: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagerApprovalDto {
    pub approval_id: String,
    pub approved_at: String,
}

pub fn validate_password(password: &str) -> AppResult<()> {
    if password.len() < 8 {
        return Err(AppError::Validation(
            "Password must be at least 8 characters long".into(),
        ));
    }
    Ok(())
}

pub fn validate_pin(pin: &str) -> AppResult<()> {
    let trimmed = pin.trim();
    if !(4..=6).contains(&trimmed.len()) || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::Validation(
            "Manager PIN must be 4 to 6 numeric digits".into(),
        ));
    }
    Ok(())
}

pub fn query_active_locations(conn: &Connection) -> AppResult<Vec<LocationDto>> {
    let mut stmt = conn.prepare(
        "SELECT id, code, name, location_type, invoice_prefix, address, phone, is_active
         FROM locations
         WHERE is_active = 1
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
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn get_bootstrap_status(conn: &Connection, device_id: &str) -> AppResult<BootstrapStatusDto> {
    let user_count: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
    let locations = query_active_locations(conn)?;
    Ok(BootstrapStatusDto {
        needs_initial_setup: user_count == 0,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        device_id: device_id.to_string(),
        locations,
    })
}

/// First-run setup: creates the initial Admin account without storing any default passwords in code.
pub fn initialize_admin(
    conn: &mut Connection,
    device_id: &str,
    input: InitializeAdminInput,
) -> AppResult<SessionDto> {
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
    let password_hash = hash_secret(&input.password)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let user_count: i64 = tx.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
    if user_count > 0 {
        return Err(AppError::Conflict(
            "Initial setup has already been completed".into(),
        ));
    }

    let now = utc_now_iso();
    if let Some(factory_name) = input.factory_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        tx.execute(
            "UPDATE locations SET name = ?1, updated_at = ?2 WHERE code = 'FAC-01'",
            params![factory_name, now],
        )?;
    }
    if let Some(outlet_name) = input.outlet_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        tx.execute(
            "UPDATE locations SET name = ?1, updated_at = ?2 WHERE code = 'OUT-01'",
            params![outlet_name, now],
        )?;
    }

    let admin_role_id: String = tx.query_row(
        "SELECT id FROM roles WHERE name = 'ADMIN'",
        [],
        |r| r.get(0),
    )?;
    let default_loc_id: String = tx.query_row(
        "SELECT id FROM locations WHERE code = 'OUT-01' LIMIT 1",
        [],
        |r| r.get(0),
    )?;

    let user_id = new_id();
    tx.execute(
        "INSERT INTO users (
            id, username, full_name, password_hash, pin_hash, role_id,
            default_location_id, is_active, last_login_at, created_at, updated_at, version
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?8, ?8, 1)",
        params![
            user_id,
            username,
            full_name,
            password_hash,
            pin_hash,
            admin_role_id,
            default_loc_id,
            now
        ],
    )?;

    // Assign initial admin to all existing locations
    tx.execute(
        "INSERT INTO user_locations (user_id, location_id) SELECT ?1, id FROM locations",
        params![user_id],
    )?;

    let (raw_token, token_hash) = generate_session_token();
    let session_id = new_id();
    let expires_at = session_expiry_iso();
    tx.execute(
        "INSERT INTO sessions (id, user_id, location_id, token_hash, expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![session_id, user_id, default_loc_id, token_hash, expires_at, now],
    )?;

    let after = serde_json::json!({
        "username": username,
        "fullName": full_name,
        "role": "ADMIN",
        "defaultLocationId": default_loc_id
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&default_loc_id),
            device_id,
            actor_user_id: Some(&user_id),
            manager_approval_id: None,
            action: "SYSTEM_INIT",
            entity_type: "user",
            entity_id: &user_id,
            before: None,
            after: Some(&after),
        },
    )?;

    tx.commit()?;

    let ctx = authenticate_session(conn, &raw_token)?;
    Ok(session_dto_from_ctx(raw_token, ctx))
}

pub fn login(conn: &mut Connection, device_id: &str, input: LoginInput) -> AppResult<SessionDto> {
    let username = input.username.trim().to_lowercase();
    if username.is_empty() || input.password.is_empty() {
        return Err(AppError::InvalidCredentials);
    }

    let user_row = conn.query_row(
        "SELECT id, password_hash, is_active FROM users WHERE LOWER(username) = ?1",
        params![username],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)),
    );

    let (user_id, password_hash, is_active) = match user_row {
        Ok(v) => v,
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Err(AppError::InvalidCredentials);
        }
        Err(e) => return Err(AppError::Database(e)),
    };

    if is_active != 1 || !verify_secret(&input.password, &password_hash) {
        return Err(AppError::InvalidCredentials);
    }

    let loc_active: bool = conn
        .query_row(
            "SELECT is_active = 1 FROM locations WHERE id = ?1",
            params![input.location_id],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if !loc_active {
        return Err(AppError::Validation("Selected location is not active".into()));
    }

    let has_loc_access: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM user_locations WHERE user_id = ?1 AND location_id = ?2)",
        params![user_id, input.location_id],
        |r| r.get(0),
    )?;
    if !has_loc_access {
        return Err(AppError::Forbidden("location.access".into()));
    }

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let now = utc_now_iso();
    let (raw_token, token_hash) = generate_session_token();
    let session_id = new_id();
    let expires_at = session_expiry_iso();

    tx.execute(
        "INSERT INTO sessions (id, user_id, location_id, token_hash, expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![session_id, user_id, input.location_id, token_hash, expires_at, now],
    )?;
    tx.execute(
        "UPDATE users SET last_login_at = ?1 WHERE id = ?2",
        params![now, user_id],
    )?;

    let after = serde_json::json!({
        "username": username,
        "locationId": input.location_id,
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&input.location_id),
            device_id,
            actor_user_id: Some(&user_id),
            manager_approval_id: None,
            action: "AUTH_LOGIN",
            entity_type: "session",
            entity_id: &session_id,
            before: None,
            after: Some(&after),
        },
    )?;

    tx.commit()?;

    let ctx = authenticate_session(conn, &raw_token)?;
    Ok(session_dto_from_ctx(raw_token, ctx))
}

pub fn logout(conn: &mut Connection, device_id: &str, session_token: &str) -> AppResult<()> {
    let ctx = authenticate_session(conn, session_token)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let now = utc_now_iso();
    tx.execute(
        "UPDATE sessions SET revoked_at = ?1 WHERE id = ?2",
        params![now, ctx.session_id],
    )?;
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "AUTH_LOGOUT",
            entity_type: "session",
            entity_id: &ctx.session_id,
            before: None,
            after: None,
        },
    )?;
    tx.commit()?;
    Ok(())
}

pub fn get_current_session(conn: &Connection, session_token: &str) -> AppResult<SessionDto> {
    let ctx = authenticate_session(conn, session_token)?;
    Ok(session_dto_from_ctx(session_token.to_string(), ctx))
}

pub fn change_own_password(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: ChangePasswordInput,
) -> AppResult<()> {
    let ctx = authenticate_session(conn, session_token)?;
    validate_password(&input.new_password)?;

    let current_hash: String = conn.query_row(
        "SELECT password_hash FROM users WHERE id = ?1",
        params![ctx.user_id],
        |r| r.get(0),
    )?;
    if !verify_secret(&input.current_password, &current_hash) {
        return Err(AppError::InvalidCredentials);
    }

    let new_hash = hash_secret(&input.new_password)?;
    let now = utc_now_iso();
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute(
        "UPDATE users SET password_hash = ?1, updated_at = ?2, version = version + 1 WHERE id = ?3",
        params![new_hash, now, ctx.user_id],
    )?;
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "USER_PASSWORD_CHANGE",
            entity_type: "user",
            entity_id: &ctx.user_id,
            before: None,
            after: None,
        },
    )?;
    tx.commit()?;
    Ok(())
}

pub fn verify_manager_approval(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: ManagerApprovalInput,
) -> AppResult<ManagerApprovalDto> {
    let ctx = authenticate_session(conn, session_token)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let approval_id = record_manager_approval(
        &tx,
        device_id,
        &ctx,
        &input.manager_username,
        &input.manager_secret,
        &input.action_type,
        &input.target_entity,
        &input.target_id,
        &input.reason,
    )?;
    let approved_at: String = tx.query_row(
        "SELECT approved_at FROM manager_approvals WHERE id = ?1",
        params![approval_id],
        |r| r.get(0),
    )?;
    tx.commit()?;
    Ok(ManagerApprovalDto {
        approval_id,
        approved_at,
    })
}

fn session_dto_from_ctx(session_token: String, ctx: AuthContext) -> SessionDto {
    SessionDto {
        session_token,
        user_id: ctx.user_id,
        username: ctx.username,
        full_name: ctx.full_name,
        role_id: ctx.role_id,
        role_name: ctx.role_name,
        max_discount_bps: ctx.max_discount_bps,
        location_id: ctx.location_id,
        location_code: ctx.location_code,
        location_name: ctx.location_name,
        location_type: ctx.location_type,
        permissions: ctx.permissions,
    }
}
