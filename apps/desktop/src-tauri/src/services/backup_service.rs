//! Encrypted local SQLite backup and restore using Argon2id key derivation + AES-256-GCM.
//! File format: 5-byte magic "LRBK1" | 16-byte salt | 12-byte nonce | AES-256-GCM ciphertext.

use std::path::{Path, PathBuf};

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use argon2::Argon2;
use rand::RngCore;
use rusqlite::{params, Connection, TransactionBehavior};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::audit::{record_audit, AuditEntry};
use crate::auth::require_permission;
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::services::common::{authorize_restricted_action, require_text};

const MAGIC: &[u8; 5] = b"LRBK1";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRecordDto {
    pub id: String,
    pub location_code: String,
    pub backup_type: String,
    pub file_path: String,
    pub size_bytes: i64,
    pub checksum_sha256: String,
    pub encrypted: bool,
    pub notes: String,
    pub created_by_name: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResultDto {
    pub verified: bool,
    pub restored_to_live_db: bool,
    pub message: String,
}

fn derive_key(passphrase: &str, salt: &[u8; 16]) -> AppResult<[u8; 32]> {
    let mut key = [0u8; 32];
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|e| AppError::Internal(format!("Key derivation failed: {e}")))?;
    Ok(key)
}

fn encrypt_bytes(plaintext: &[u8], passphrase: &str) -> AppResult<Vec<u8>> {
    let mut salt = [0u8; 16];
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut salt);
    rand::thread_rng().fill_bytes(&mut nonce_bytes);

    let key = derive_key(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| AppError::Internal(format!("Cipher init failed: {e}")))?;
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), plaintext)
        .map_err(|e| AppError::Internal(format!("Encryption failed: {e}")))?;

    let mut out = Vec::with_capacity(MAGIC.len() + 16 + 12 + ciphertext.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

fn decrypt_bytes(blob: &[u8], passphrase: &str) -> AppResult<Vec<u8>> {
    if blob.len() < MAGIC.len() + 16 + 12 + 16 || &blob[..5] != MAGIC {
        return Err(AppError::Validation(
            "Invalid backup file format (expected .lrbackup)".into(),
        ));
    }
    let mut salt = [0u8; 16];
    salt.copy_from_slice(&blob[5..21]);
    let mut nonce_bytes = [0u8; 12];
    nonce_bytes.copy_from_slice(&blob[21..33]);
    let ciphertext = &blob[33..];

    let key = derive_key(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| AppError::Internal(format!("Cipher init failed: {e}")))?;
    cipher
        .decrypt(Nonce::from_slice(&nonce_bytes), ciphertext)
        .map_err(|_| {
            AppError::Validation("Decryption failed: wrong passphrase or corrupted backup file".into())
        })
}

pub fn list_backups(conn: &Connection, session_token: &str) -> AppResult<Vec<BackupRecordDto>> {
    require_permission(conn, session_token, "backup.manage")?;
    let mut stmt = conn.prepare(
        "SELECT b.id, l.code, b.backup_type, b.file_path, b.size_bytes, b.checksum_sha256,
                b.encrypted, b.notes, u.full_name, b.created_at
         FROM backup_records b
         JOIN locations l ON l.id = b.location_id
         JOIN users u ON u.id = b.created_by
         ORDER BY b.created_at DESC
         LIMIT 100",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(BackupRecordDto {
            id: r.get(0)?,
            location_code: r.get(1)?,
            backup_type: r.get(2)?,
            file_path: r.get(3)?,
            size_bytes: r.get(4)?,
            checksum_sha256: r.get(5)?,
            encrypted: r.get::<_, i64>(6)? == 1,
            notes: r.get(7)?,
            created_by_name: r.get(8)?,
            created_at: r.get(9)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn create_encrypted_backup(
    conn: &mut Connection,
    db_path: &str,
    device_id: &str,
    session_token: &str,
    output_dir: Option<String>,
    passphrase: String,
    notes: String,
) -> AppResult<BackupRecordDto> {
    let ctx = require_permission(conn, session_token, "backup.manage")?;
    if passphrase.len() < 8 {
        return Err(AppError::Validation(
            "Backup passphrase must be at least 8 characters".into(),
        ));
    }
    let clean_notes = require_text("Notes", &notes, 0, 200)?;

    let target_dir = match output_dir.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => {
            if db_path == ":memory:" {
                std::env::temp_dir().join("leatherrobe_backups")
            } else {
                Path::new(db_path)
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .join("backups")
            }
        }
    };
    std::fs::create_dir_all(&target_dir)
        .map_err(|e| AppError::Internal(format!("Cannot create backup folder: {e}")))?;

    let stamp = chrono::Utc::now().format("%Y%m%d_%H%M%S").to_string();
    let temp_plain = target_dir.join(format!("tmp_{}.sqlite", new_id()));
    let final_enc = target_dir.join(format!("leatherrobe_{}_{}.lrbackup", ctx.location_code, stamp));

    let escaped_plain = temp_plain.to_string_lossy().replace('\'', "''");
    conn.execute_batch(&format!("VACUUM INTO '{escaped_plain}';"))?;

    let plain_bytes = std::fs::read(&temp_plain)
        .map_err(|e| AppError::Internal(format!("Failed reading snapshot: {e}")))?;
    let _ = std::fs::remove_file(&temp_plain);

    let enc_bytes = encrypt_bytes(&plain_bytes, &passphrase)?;
    let mut hasher = Sha256::new();
    hasher.update(&enc_bytes);
    let checksum = hex::encode(hasher.finalize());
    let size_bytes = enc_bytes.len() as i64;

    std::fs::write(&final_enc, &enc_bytes)
        .map_err(|e| AppError::Internal(format!("Failed writing encrypted backup: {e}")))?;

    let id = new_id();
    let now = utc_now_iso();
    let file_path_str = final_enc.to_string_lossy().to_string();
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute(
        "INSERT INTO backup_records (id, location_id, backup_type, file_path, size_bytes, checksum_sha256, encrypted, notes, created_by, created_at)
         VALUES (?1, ?2, 'LOCAL', ?3, ?4, ?5, 1, ?6, ?7, ?8)",
        params![id, ctx.location_id, file_path_str, size_bytes, checksum, clean_notes, ctx.user_id, now],
    )?;
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "BACKUP_CREATED",
            entity_type: "backup_record",
            entity_id: &id,
            before: None,
            after: Some(&json!({ "filePath": file_path_str, "sizeBytes": size_bytes, "checksum": checksum })),
        },
    )?;
    tx.commit()?;

    Ok(BackupRecordDto {
        id,
        location_code: ctx.location_code,
        backup_type: "LOCAL".into(),
        file_path: file_path_str,
        size_bytes,
        checksum_sha256: checksum,
        encrypted: true,
        notes: clean_notes,
        created_by_name: ctx.full_name,
        created_at: now,
    })
}

pub fn restore_encrypted_backup(
    conn: &mut Connection,
    db_path: &str,
    device_id: &str,
    session_token: &str,
    backup_file_path: String,
    passphrase: String,
    manager_approval_id: Option<String>,
) -> AppResult<RestoreResultDto> {
    let ctx = require_permission(conn, session_token, "backup.manage")?;
    let approval_id = authorize_restricted_action(
        conn,
        &ctx,
        manager_approval_id.as_deref(),
        "BACKUP_RESTORE",
        "backup_record",
        &backup_file_path,
    )?;

    let enc_bytes = std::fs::read(&backup_file_path)
        .map_err(|e| AppError::Validation(format!("Cannot read backup file: {e}")))?;
    let plain_bytes = decrypt_bytes(&enc_bytes, &passphrase)?;

    let temp_verify = std::env::temp_dir().join(format!("lr_restore_{}.sqlite", new_id()));
    std::fs::write(&temp_verify, &plain_bytes)
        .map_err(|e| AppError::Internal(format!("Failed writing temp restore file: {e}")))?;

    let integrity: String = {
        let check_conn = Connection::open(&temp_verify)?;
        check_conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?
    };
    if integrity.to_lowercase() != "ok" {
        let _ = std::fs::remove_file(&temp_verify);
        return Err(AppError::Validation(format!(
            "Backup SQLite integrity check failed: {integrity}"
        )));
    }

    if db_path == ":memory:" {
        let _ = std::fs::remove_file(&temp_verify);
        return Ok(RestoreResultDto {
            verified: true,
            restored_to_live_db: false,
            message: "Encrypted backup decrypted and passed SQLite integrity_check.".into(),
        });
    }

    // Use SQLite online backup API to restore cleanly into the live connection
    {
        let src_conn = Connection::open(&temp_verify)?;
        let backup = rusqlite::backup::Backup::new(&src_conn, conn)?;
        backup.run_to_completion(100, std::time::Duration::from_millis(5), None)?;
    }
    let _ = std::fs::remove_file(&temp_verify);

    record_audit(
        conn,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: approval_id.as_deref(),
            action: "BACKUP_RESTORED",
            entity_type: "backup_record",
            entity_id: &backup_file_path,
            before: None,
            after: Some(&json!({ "filePath": backup_file_path })),
        },
    )?;

    Ok(RestoreResultDto {
        verified: true,
        restored_to_live_db: true,
        message: "Encrypted backup restored successfully. Please sign in again.".into(),
    })
}
