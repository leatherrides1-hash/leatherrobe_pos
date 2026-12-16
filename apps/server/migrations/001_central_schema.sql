-- LeatherRobeInds Central PostgreSQL Schema
-- All PKR money values are stored as BIGINT whole paisa.

CREATE TABLE IF NOT EXISTS schema_migrations (
    version TEXT PRIMARY KEY,
    applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS locations (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    location_type TEXT NOT NULL CHECK (location_type IN ('FACTORY', 'WAREHOUSE', 'OUTLET')),
    invoice_prefix TEXT NOT NULL UNIQUE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Deduplication ledger: guarantees retrying a sync batch never creates a second copy.
CREATE TABLE IF NOT EXISTS processed_sync_events (
    event_id TEXT PRIMARY KEY,
    server_seq BIGSERIAL UNIQUE NOT NULL,
    device_id TEXT NOT NULL,
    location_id TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    operation TEXT NOT NULL,
    payload_json JSONB NOT NULL,
    received_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_processed_sync_seq ON processed_sync_events(server_seq);
CREATE INDEX IF NOT EXISTS idx_processed_sync_entity ON processed_sync_events(entity_type, entity_id);

CREATE TABLE IF NOT EXISTS sync_conflicts (
    id TEXT PRIMARY KEY,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    device_id TEXT NOT NULL,
    local_payload_json JSONB NOT NULL,
    server_payload_json JSONB NOT NULL,
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'RESOLVED_SERVER', 'RESOLVED_CLIENT')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    resolved_at TIMESTAMPTZ
);

-- Consolidated multi-branch operational tables (populated idempotently by sync events)
CREATE TABLE IF NOT EXISTS central_sales (
    id TEXT PRIMARY KEY,
    invoice_no TEXT NOT NULL,
    location_id TEXT NOT NULL,
    cashier_user_id TEXT NOT NULL,
    total_paisa BIGINT NOT NULL,
    total_cost_paisa BIGINT NOT NULL,
    sold_at TIMESTAMPTZ NOT NULL,
    payload_json JSONB NOT NULL,
    synced_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS central_sales_returns (
    id TEXT PRIMARY KEY,
    return_no TEXT NOT NULL,
    original_sale_id TEXT NOT NULL,
    location_id TEXT NOT NULL,
    refund_total_paisa BIGINT NOT NULL,
    returned_at TIMESTAMPTZ NOT NULL,
    payload_json JSONB NOT NULL,
    synced_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS central_stock_movements (
    id TEXT PRIMARY KEY,
    location_id TEXT NOT NULL,
    variant_id TEXT NOT NULL,
    movement_type TEXT NOT NULL,
    qty_delta BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    payload_json JSONB NOT NULL
);

CREATE TABLE IF NOT EXISTS central_expenses (
    id TEXT PRIMARY KEY,
    expense_no TEXT NOT NULL,
    location_id TEXT NOT NULL,
    payment_method TEXT NOT NULL,
    amount_paisa BIGINT NOT NULL,
    expense_date TEXT NOT NULL,
    payload_json JSONB NOT NULL,
    synced_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS central_master_entities (
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    version BIGINT NOT NULL DEFAULT 1,
    payload_json JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (entity_type, entity_id)
);

CREATE TABLE IF NOT EXISTS central_audit_logs (
    id TEXT PRIMARY KEY,
    location_id TEXT,
    device_id TEXT NOT NULL,
    action TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    payload_json JSONB NOT NULL
);
