-- Phase 5 Schema: Encrypted Backup Records

CREATE TABLE IF NOT EXISTS backup_records (
    id TEXT PRIMARY KEY,
    location_id TEXT NOT NULL REFERENCES locations(id),
    backup_type TEXT NOT NULL CHECK (backup_type IN ('LOCAL', 'CENTRAL')),
    file_path TEXT NOT NULL,
    size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
    checksum_sha256 TEXT NOT NULL,
    encrypted INTEGER NOT NULL DEFAULT 1 CHECK (encrypted IN (0, 1)),
    notes TEXT NOT NULL DEFAULT '',
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_backup_records_created ON backup_records(created_at DESC);
