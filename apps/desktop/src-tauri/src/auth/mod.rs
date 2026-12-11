use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::{Duration, Utc};
use rand::RngCore;
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};

use crate::audit::{record_audit, AuditEntry};
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};

/// Validated session context resolved strictly in the Rust backend.
#[derive(Debug, Clone)]
pub struct AuthContext {
    pub session_id: String,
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

/// Hashes a password or PIN with Argon2id using a fresh random salt.
pub fn hash_secret(secret: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(secret.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("Password hashing failed: {e}")))
}

/// Verifies a plaintext secret against a stored Argon2id PHC hash.
pub fn verify_secret(secret: &str, stored_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(stored_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(secret.as_bytes(), &parsed)
        .is_ok()
}

/// Generates a 256-bit random session token and returns `(raw_token, sha256_hex)`.
pub fn generate_session_token() -> (String, String) {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    let raw = hex::encode(bytes);
    let hash = hash_token(&raw);
    (raw, hash)
}

/// Computes SHA-256 hex digest for a session token so raw tokens are never stored in SQLite.
pub fn hash_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    hex::encode(hasher.finalize())
}

/// Computes session expiration timestamp (16 hours from now).
pub fn session_expiry_iso() -> String {
    (Utc::now() + Duration::hours(16)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// Authenticates a session token against SQLite and loads the user's active role and permissions.
pub fn authenticate_session(conn: &Connection, raw_token: &str) -> AppResult<AuthContext> {
    let trimmed = raw_token.trim();
    if trimmed.is_empty() {
        return Err(AppError::Unauthenticated);
    }
    let token_hash = hash_token(trimmed);
    let now = utc_now_iso();

    let row = conn.query_row(
        "SELECT
            s.id, s.user_id, u.username, u.full_name, u.is_active,
            r.id, r.name, r.max_discount_bps,
            l.id, l.code, l.name, l.location_type, l.is_active
         FROM sessions s
         JOIN users u ON u.id = s.user_id
         JOIN roles r ON r.id = u.role_id
         JOIN locations l ON l.id = s.location_id
         WHERE s.token_hash = ?1
           AND s.revoked_at IS NULL
           AND s.expires_at > ?2",
        params![token_hash, now],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
                r.get::<_, String>(10)?,
                r.get::<_, String>(11)?,
                r.get::<_, i64>(12)?,
            ))
        },
    );

    let (
        session_id,
        user_id,
        username,
        full_name,
        user_active,
        role_id,
        role_name,
        max_discount_bps,
        location_id,
        location_code,
        location_name,
        location_type,
        loc_active,
    ) = match row {
        Ok(v) => v,
        Err(rusqlite::Error::QueryReturnedNoRows) => return Err(AppError::Unauthenticated),
        Err(e) => return Err(AppError::Database(e)),
    };

    if user_active != 1 || loc_active != 1 {
        return Err(AppError::Unauthenticated);
    }

    let mut stmt = conn.prepare(
        "SELECT p.code
         FROM role_permissions rp
         JOIN permissions p ON p.id = rp.permission_id
         WHERE rp.role_id = ?1
         ORDER BY p.code",
    )?;
    let perm_rows = stmt.query_map(params![role_id], |r| r.get::<_, String>(0))?;
    let mut permissions = Vec::new();
    for p in perm_rows {
        permissions.push(p?);
    }

    Ok(AuthContext {
        session_id,
        user_id,
        username,
        full_name,
        role_id,
        role_name,
        max_discount_bps,
        location_id,
        location_code,
        location_name,
        location_type,
        permissions,
    })
}

/// Validates session AND verifies that the user holds `permission_code`.
pub fn require_permission(
    conn: &Connection,
    raw_token: &str,
    permission_code: &str,
) -> AppResult<AuthContext> {
    let ctx = authenticate_session(conn, raw_token)?;
    if !ctx.permissions.iter().any(|p| p == permission_code) {
        return Err(AppError::Forbidden(permission_code.to_string()));
    }
    Ok(ctx)
}

/// Verifies manager credentials (password OR 4-6 digit PIN) for a restricted action,
/// records a `manager_approvals` row and an `audit_logs` entry, and returns `approval_id`.
pub fn record_manager_approval(
    conn: &Connection,
    device_id: &str,
    requester: &AuthContext,
    manager_username: &str,
    manager_secret: &str,
    action_type: &str,
    target_entity: &str,
    target_id: &str,
    reason: &str,
) -> AppResult<String> {
    let uname = manager_username.trim().to_lowercase();
    let clean_reason = reason.trim();
    if uname.is_empty() || manager_secret.is_empty() {
        return Err(AppError::ManagerApprovalFailed(
            "Manager username and password/PIN are required".into(),
        ));
    }
    if clean_reason.len() < 3 {
        return Err(AppError::ManagerApprovalFailed(
            "Approval reason must be at least 3 characters".into(),
        ));
    }

    let row = conn.query_row(
        "SELECT u.id, u.password_hash, u.pin_hash, u.is_active, u.role_id
         FROM users u
         WHERE LOWER(u.username) = ?1",
        params![uname],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
            ))
        },
    );

    let (mgr_id, pwd_hash, pin_hash, is_active, role_id) = match row {
        Ok(v) => v,
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Err(AppError::ManagerApprovalFailed("Manager user not found".into()))
        }
        Err(e) => return Err(AppError::Database(e)),
    };

    if is_active != 1 {
        return Err(AppError::ManagerApprovalFailed("Manager account is inactive".into()));
    }

    let has_approval_perm: bool = conn.query_row(
        "SELECT EXISTS(
            SELECT 1
            FROM role_permissions rp
            JOIN permissions p ON p.id = rp.permission_id
            WHERE rp.role_id = ?1 AND p.code = 'auth.manager_approve'
        )",
        params![role_id],
        |r| r.get(0),
    )?;
    if !has_approval_perm {
        return Err(AppError::ManagerApprovalFailed(
            "Selected user does not have manager approval permission".into(),
        ));
    }

    let allowed_at_location: bool = conn.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM user_locations WHERE user_id = ?1 AND location_id = ?2
        )",
        params![mgr_id, requester.location_id],
        |r| r.get(0),
    )?;
    if !allowed_at_location {
        return Err(AppError::ManagerApprovalFailed(
            "Manager is not assigned to this location".into(),
        ));
    }

    let password_ok = verify_secret(manager_secret, &pwd_hash);
    let pin_ok = pin_hash
        .as_deref()
        .map(|ph| verify_secret(manager_secret, ph))
        .unwrap_or(false);

    if !password_ok && !pin_ok {
        return Err(AppError::ManagerApprovalFailed(
            "Invalid manager password or PIN".into(),
        ));
    }

    let approval_id = new_id();
    let now = utc_now_iso();
    conn.execute(
        "INSERT INTO manager_approvals (
            id, location_id, action_type, target_entity, target_id,
            requested_by_user_id, approved_by_user_id, reason, approved_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            approval_id,
            requester.location_id,
            action_type,
            target_entity,
            target_id,
            requester.user_id,
            mgr_id,
            clean_reason,
            now
        ],
    )?;

    let after = serde_json::json!({
        "actionType": action_type,
        "targetEntity": target_entity,
        "targetId": target_id,
        "requestedByUserId": requester.user_id,
        "approvedByUserId": mgr_id,
        "reason": clean_reason,
    });

    record_audit(
        conn,
        AuditEntry {
            location_id: Some(&requester.location_id),
            device_id,
            actor_user_id: Some(&requester.user_id),
            manager_approval_id: Some(&approval_id),
            action: "MANAGER_APPROVAL_GRANTED",
            entity_type: target_entity,
            entity_id: target_id,
            before: None,
            after: Some(&after),
        },
    )?;

    Ok(approval_id)
}
