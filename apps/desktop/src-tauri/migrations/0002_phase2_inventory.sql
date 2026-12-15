-- Phase 2 Schema: Categories, Products, SKU Variants, Inventory Ledger, Adjustments, Transfers
-- All new tables are STRICT so money and quantities can only ever be stored as INTEGER
-- (whole paisa / whole units), never as floating-point values.

CREATE TABLE IF NOT EXISTS categories (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE COLLATE NOCASE,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    sort_order INTEGER NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE TABLE IF NOT EXISTS products (
    id TEXT PRIMARY KEY,
    category_id TEXT NOT NULL REFERENCES categories(id),
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    material TEXT NOT NULL DEFAULT '',
    is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE INDEX IF NOT EXISTS idx_products_category ON products(category_id);
CREATE INDEX IF NOT EXISTS idx_products_name ON products(name COLLATE NOCASE);

-- One row per sellable SKU. Products are identified by SKU and search only (no barcodes).
CREATE TABLE IF NOT EXISTS product_variants (
    id TEXT PRIMARY KEY,
    product_id TEXT NOT NULL REFERENCES products(id),
    sku TEXT NOT NULL UNIQUE COLLATE NOCASE,
    size TEXT NOT NULL DEFAULT '' COLLATE NOCASE,
    colour TEXT NOT NULL DEFAULT '' COLLATE NOCASE,
    cost_price_paisa INTEGER NOT NULL CHECK (cost_price_paisa >= 0),
    retail_price_paisa INTEGER NOT NULL CHECK (retail_price_paisa >= 0),
    wholesale_price_paisa INTEGER NOT NULL CHECK (wholesale_price_paisa >= 0),
    reorder_level INTEGER NOT NULL DEFAULT 0 CHECK (reorder_level >= 0),
    is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    UNIQUE (product_id, size, colour)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_variants_product ON product_variants(product_id);

-- Cached per-location balances. The immutable stock_movements ledger is the source of truth;
-- balances are updated in the same transaction as every movement and can be verified against it.
CREATE TABLE IF NOT EXISTS inventory_balances (
    location_id TEXT NOT NULL REFERENCES locations(id),
    variant_id TEXT NOT NULL REFERENCES product_variants(id),
    on_hand_qty INTEGER NOT NULL DEFAULT 0,
    in_transit_qty INTEGER NOT NULL DEFAULT 0 CHECK (in_transit_qty >= 0),
    updated_at TEXT NOT NULL,
    PRIMARY KEY (location_id, variant_id)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_inventory_balances_variant ON inventory_balances(variant_id);

-- movement_type is validated in application code (not a CHECK list) so future modules such as
-- factory production can add new movement types without rebuilding this table.
CREATE TABLE IF NOT EXISTS stock_movements (
    id TEXT PRIMARY KEY,
    location_id TEXT NOT NULL REFERENCES locations(id),
    variant_id TEXT NOT NULL REFERENCES product_variants(id),
    bucket TEXT NOT NULL CHECK (bucket IN ('ON_HAND', 'IN_TRANSIT')),
    movement_type TEXT NOT NULL,
    qty_delta INTEGER NOT NULL CHECK (qty_delta <> 0),
    unit_cost_paisa INTEGER NOT NULL CHECK (unit_cost_paisa >= 0),
    reference_type TEXT NOT NULL,
    reference_id TEXT NOT NULL,
    reference_no TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_by TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL,
    created_at TEXT NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_movements_loc_variant ON stock_movements(location_id, variant_id, created_at);
CREATE INDEX IF NOT EXISTS idx_movements_variant ON stock_movements(variant_id);
CREATE INDEX IF NOT EXISTS idx_movements_reference ON stock_movements(reference_type, reference_id);
CREATE INDEX IF NOT EXISTS idx_movements_created ON stock_movements(created_at DESC);

CREATE TRIGGER IF NOT EXISTS trg_stock_movements_no_update
BEFORE UPDATE ON stock_movements
BEGIN
    SELECT RAISE(ABORT, 'stock_movements is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_stock_movements_no_delete
BEFORE DELETE ON stock_movements
BEGIN
    SELECT RAISE(ABORT, 'stock_movements is append-only and cannot be deleted');
END;

-- Per-location document numbering (ADJ-OUT1-000001, TRF-FAC1-000001, ...)
CREATE TABLE IF NOT EXISTS document_sequences (
    location_id TEXT NOT NULL REFERENCES locations(id),
    doc_type TEXT NOT NULL,
    last_seq INTEGER NOT NULL DEFAULT 0 CHECK (last_seq >= 0),
    PRIMARY KEY (location_id, doc_type)
) STRICT;

-- A manager approval can authorise exactly one restricted action.
CREATE TABLE IF NOT EXISTS manager_approval_consumptions (
    approval_id TEXT PRIMARY KEY REFERENCES manager_approvals(id),
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    consumed_at TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS stock_adjustments (
    id TEXT PRIMARY KEY,
    adjustment_no TEXT NOT NULL UNIQUE,
    location_id TEXT NOT NULL REFERENCES locations(id),
    reason_code TEXT NOT NULL CHECK (reason_code IN ('OPENING_STOCK', 'COUNT_VARIANCE', 'DAMAGE', 'SHRINKAGE', 'SAMPLE', 'FOUND', 'OTHER')),
    notes TEXT NOT NULL,
    manager_approval_id TEXT REFERENCES manager_approvals(id),
    created_by TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL,
    created_at TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS stock_adjustment_items (
    id TEXT PRIMARY KEY,
    adjustment_id TEXT NOT NULL REFERENCES stock_adjustments(id),
    variant_id TEXT NOT NULL REFERENCES product_variants(id),
    qty_delta INTEGER NOT NULL CHECK (qty_delta <> 0),
    unit_cost_paisa INTEGER NOT NULL CHECK (unit_cost_paisa >= 0),
    UNIQUE (adjustment_id, variant_id)
) STRICT;

CREATE TRIGGER IF NOT EXISTS trg_stock_adjustments_no_update
BEFORE UPDATE ON stock_adjustments
BEGIN
    SELECT RAISE(ABORT, 'stock_adjustments is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_stock_adjustments_no_delete
BEFORE DELETE ON stock_adjustments
BEGIN
    SELECT RAISE(ABORT, 'stock_adjustments is append-only and cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_stock_adjustment_items_no_update
BEFORE UPDATE ON stock_adjustment_items
BEGIN
    SELECT RAISE(ABORT, 'stock_adjustment_items is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_stock_adjustment_items_no_delete
BEFORE DELETE ON stock_adjustment_items
BEGIN
    SELECT RAISE(ABORT, 'stock_adjustment_items is append-only and cannot be deleted');
END;

CREATE TABLE IF NOT EXISTS stock_transfers (
    id TEXT PRIMARY KEY,
    transfer_no TEXT NOT NULL UNIQUE,
    from_location_id TEXT NOT NULL REFERENCES locations(id),
    to_location_id TEXT NOT NULL REFERENCES locations(id),
    status TEXT NOT NULL CHECK (status IN ('DRAFT', 'APPROVED', 'DISPATCHED', 'RECEIVED', 'CANCELLED')),
    notes TEXT NOT NULL DEFAULT '',
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    approved_by TEXT REFERENCES users(id),
    approved_at TEXT,
    dispatched_by TEXT REFERENCES users(id),
    dispatched_at TEXT,
    received_by TEXT REFERENCES users(id),
    received_at TEXT,
    receive_approval_id TEXT REFERENCES manager_approvals(id),
    cancelled_by TEXT REFERENCES users(id),
    cancelled_at TEXT,
    cancel_reason TEXT,
    updated_at TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    CHECK (from_location_id <> to_location_id)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_transfers_status ON stock_transfers(status);
CREATE INDEX IF NOT EXISTS idx_transfers_from ON stock_transfers(from_location_id);
CREATE INDEX IF NOT EXISTS idx_transfers_to ON stock_transfers(to_location_id);
CREATE INDEX IF NOT EXISTS idx_transfers_created ON stock_transfers(created_at DESC);

CREATE TABLE IF NOT EXISTS stock_transfer_items (
    id TEXT PRIMARY KEY,
    transfer_id TEXT NOT NULL REFERENCES stock_transfers(id),
    variant_id TEXT NOT NULL REFERENCES product_variants(id),
    requested_qty INTEGER NOT NULL CHECK (requested_qty > 0),
    dispatched_qty INTEGER NOT NULL DEFAULT 0 CHECK (dispatched_qty >= 0 AND dispatched_qty <= requested_qty),
    received_qty INTEGER NOT NULL DEFAULT 0 CHECK (received_qty >= 0 AND received_qty <= dispatched_qty),
    unit_cost_paisa INTEGER NOT NULL DEFAULT 0 CHECK (unit_cost_paisa >= 0),
    discrepancy_note TEXT NOT NULL DEFAULT '',
    UNIQUE (transfer_id, variant_id)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_transfer_items_transfer ON stock_transfer_items(transfer_id);

-- Append-only lifecycle history for every transfer.
CREATE TABLE IF NOT EXISTS stock_transfer_events (
    id TEXT PRIMARY KEY,
    transfer_id TEXT NOT NULL REFERENCES stock_transfers(id),
    event_type TEXT NOT NULL,
    actor_user_id TEXT NOT NULL REFERENCES users(id),
    location_id TEXT NOT NULL REFERENCES locations(id),
    device_id TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_transfer_events_transfer ON stock_transfer_events(transfer_id, created_at);

CREATE TRIGGER IF NOT EXISTS trg_transfer_events_no_update
BEFORE UPDATE ON stock_transfer_events
BEGIN
    SELECT RAISE(ABORT, 'stock_transfer_events is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_transfer_events_no_delete
BEFORE DELETE ON stock_transfer_events
BEGIN
    SELECT RAISE(ABORT, 'stock_transfer_events is append-only and cannot be deleted');
END;
