-- Phase 3 Schema: customers (minimal, extended in Phase 4), cash sessions, drawer movements,
-- sales, sale lines, split payments and receipt print log.
-- All money columns are whole paisa INTEGERs. Completed sales are immutable at the engine level.

CREATE TABLE IF NOT EXISTS customers (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    phone TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    customer_type TEXT NOT NULL DEFAULT 'RETAIL' CHECK (customer_type IN ('RETAIL', 'WHOLESALE')),
    address TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE UNIQUE INDEX IF NOT EXISTS idx_customers_phone ON customers(phone) WHERE phone <> '';
CREATE INDEX IF NOT EXISTS idx_customers_name ON customers(name COLLATE NOCASE);

-- One cashier shift. At most one OPEN shift per location (one POS PC per outlet).
CREATE TABLE IF NOT EXISTS cash_sessions (
    id TEXT PRIMARY KEY,
    session_no TEXT NOT NULL UNIQUE,
    location_id TEXT NOT NULL REFERENCES locations(id),
    device_id TEXT NOT NULL,
    cashier_user_id TEXT NOT NULL REFERENCES users(id),
    status TEXT NOT NULL CHECK (status IN ('OPEN', 'CLOSED')),
    opened_at TEXT NOT NULL,
    opening_float_paisa INTEGER NOT NULL CHECK (opening_float_paisa >= 0),
    closed_at TEXT,
    closed_by TEXT REFERENCES users(id),
    expected_cash_paisa INTEGER,
    counted_cash_paisa INTEGER CHECK (counted_cash_paisa IS NULL OR counted_cash_paisa >= 0),
    variance_paisa INTEGER,
    close_note TEXT NOT NULL DEFAULT '',
    close_approval_id TEXT REFERENCES manager_approvals(id),
    CHECK (
        (status = 'OPEN' AND closed_at IS NULL)
        OR (status = 'CLOSED' AND closed_at IS NOT NULL AND closed_by IS NOT NULL
            AND expected_cash_paisa IS NOT NULL AND counted_cash_paisa IS NOT NULL AND variance_paisa IS NOT NULL)
    )
) STRICT;

CREATE UNIQUE INDEX IF NOT EXISTS idx_cash_sessions_one_open ON cash_sessions(location_id) WHERE status = 'OPEN';
CREATE INDEX IF NOT EXISTS idx_cash_sessions_location ON cash_sessions(location_id, opened_at DESC);

CREATE TRIGGER IF NOT EXISTS trg_cash_sessions_closed_immutable
BEFORE UPDATE ON cash_sessions
WHEN OLD.status = 'CLOSED'
BEGIN
    SELECT RAISE(ABORT, 'closed cash_sessions are immutable');
END;

CREATE TRIGGER IF NOT EXISTS trg_cash_sessions_no_delete
BEFORE DELETE ON cash_sessions
BEGIN
    SELECT RAISE(ABORT, 'cash_sessions cannot be deleted');
END;

CREATE TABLE IF NOT EXISTS cash_drawer_movements (
    id TEXT PRIMARY KEY,
    cash_session_id TEXT NOT NULL REFERENCES cash_sessions(id),
    location_id TEXT NOT NULL REFERENCES locations(id),
    movement_type TEXT NOT NULL CHECK (movement_type IN ('PAID_IN', 'PAID_OUT', 'SAFE_DROP')),
    amount_paisa INTEGER NOT NULL CHECK (amount_paisa > 0),
    reason TEXT NOT NULL,
    created_by TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL,
    created_at TEXT NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_drawer_movements_session ON cash_drawer_movements(cash_session_id);

CREATE TRIGGER IF NOT EXISTS trg_drawer_movements_no_update
BEFORE UPDATE ON cash_drawer_movements
BEGIN
    SELECT RAISE(ABORT, 'cash_drawer_movements is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_drawer_movements_no_delete
BEFORE DELETE ON cash_drawer_movements
BEGIN
    SELECT RAISE(ABORT, 'cash_drawer_movements is append-only and cannot be deleted');
END;

-- A completed sale. client_request_id makes a retried checkout return the original invoice
-- instead of creating a second one.
CREATE TABLE IF NOT EXISTS sales (
    id TEXT PRIMARY KEY,
    invoice_no TEXT NOT NULL UNIQUE,
    client_request_id TEXT NOT NULL UNIQUE,
    location_id TEXT NOT NULL REFERENCES locations(id),
    device_id TEXT NOT NULL,
    cash_session_id TEXT NOT NULL REFERENCES cash_sessions(id),
    cashier_user_id TEXT NOT NULL REFERENCES users(id),
    customer_id TEXT REFERENCES customers(id),
    price_tier TEXT NOT NULL CHECK (price_tier IN ('RETAIL', 'WHOLESALE')),
    gross_paisa INTEGER NOT NULL CHECK (gross_paisa >= 0),
    line_discount_paisa INTEGER NOT NULL CHECK (line_discount_paisa >= 0),
    invoice_discount_paisa INTEGER NOT NULL CHECK (invoice_discount_paisa >= 0),
    total_paisa INTEGER NOT NULL CHECK (total_paisa > 0),
    total_cost_paisa INTEGER NOT NULL CHECK (total_cost_paisa >= 0),
    change_paisa INTEGER NOT NULL CHECK (change_paisa >= 0),
    discount_approval_id TEXT REFERENCES manager_approvals(id),
    notes TEXT NOT NULL DEFAULT '',
    sold_at TEXT NOT NULL,
    CHECK (total_paisa = gross_paisa - line_discount_paisa - invoice_discount_paisa)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_sales_location_time ON sales(location_id, sold_at DESC);
CREATE INDEX IF NOT EXISTS idx_sales_session ON sales(cash_session_id);
CREATE INDEX IF NOT EXISTS idx_sales_cashier ON sales(cashier_user_id, sold_at DESC);
CREATE INDEX IF NOT EXISTS idx_sales_customer ON sales(customer_id);

CREATE TABLE IF NOT EXISTS sale_items (
    id TEXT PRIMARY KEY,
    sale_id TEXT NOT NULL REFERENCES sales(id),
    line_no INTEGER NOT NULL CHECK (line_no > 0),
    variant_id TEXT NOT NULL REFERENCES product_variants(id),
    sku TEXT NOT NULL,
    product_name TEXT NOT NULL,
    size TEXT NOT NULL DEFAULT '',
    colour TEXT NOT NULL DEFAULT '',
    qty INTEGER NOT NULL CHECK (qty > 0),
    unit_price_paisa INTEGER NOT NULL CHECK (unit_price_paisa > 0),
    unit_cost_paisa INTEGER NOT NULL CHECK (unit_cost_paisa >= 0),
    line_discount_paisa INTEGER NOT NULL CHECK (line_discount_paisa >= 0),
    invoice_discount_alloc_paisa INTEGER NOT NULL CHECK (invoice_discount_alloc_paisa >= 0),
    -- What the customer actually paid for this line; the basis for refunds and profit.
    line_net_paisa INTEGER NOT NULL CHECK (line_net_paisa >= 0),
    UNIQUE (sale_id, line_no),
    UNIQUE (sale_id, variant_id),
    CHECK (line_net_paisa = qty * unit_price_paisa - line_discount_paisa - invoice_discount_alloc_paisa)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_sale_items_sale ON sale_items(sale_id);
CREATE INDEX IF NOT EXISTS idx_sale_items_variant ON sale_items(variant_id);

-- amount_paisa is what was applied to the invoice; tendered_paisa is what the customer handed
-- over (greater than amount only for cash, the difference being returned as change).
CREATE TABLE IF NOT EXISTS sale_payments (
    id TEXT PRIMARY KEY,
    sale_id TEXT NOT NULL REFERENCES sales(id),
    location_id TEXT NOT NULL REFERENCES locations(id),
    cash_session_id TEXT NOT NULL REFERENCES cash_sessions(id),
    method TEXT NOT NULL CHECK (method IN ('CASH', 'BANK_TRANSFER', 'CARD', 'JAZZCASH', 'EASYPAISA')),
    amount_paisa INTEGER NOT NULL CHECK (amount_paisa > 0),
    tendered_paisa INTEGER NOT NULL CHECK (tendered_paisa >= amount_paisa),
    reference_no TEXT NOT NULL DEFAULT '',
    paid_at TEXT NOT NULL,
    CHECK (method = 'CASH' OR tendered_paisa = amount_paisa)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_sale_payments_sale ON sale_payments(sale_id);
CREATE INDEX IF NOT EXISTS idx_sale_payments_session ON sale_payments(cash_session_id, method);

CREATE TABLE IF NOT EXISTS sale_receipt_prints (
    id TEXT PRIMARY KEY,
    sale_id TEXT NOT NULL REFERENCES sales(id),
    printed_by TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL,
    is_reprint INTEGER NOT NULL CHECK (is_reprint IN (0, 1)),
    printed_at TEXT NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_receipt_prints_sale ON sale_receipt_prints(sale_id);

-- Completed sales are never edited or deleted. Corrections are made only through return and
-- reversal records (Phase 4).
CREATE TRIGGER IF NOT EXISTS trg_sales_no_update
BEFORE UPDATE ON sales
BEGIN
    SELECT RAISE(ABORT, 'sales is append-only: completed sales cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_sales_no_delete
BEFORE DELETE ON sales
BEGIN
    SELECT RAISE(ABORT, 'sales is append-only: completed sales cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_sale_items_no_update
BEFORE UPDATE ON sale_items
BEGIN
    SELECT RAISE(ABORT, 'sale_items is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_sale_items_no_delete
BEFORE DELETE ON sale_items
BEGIN
    SELECT RAISE(ABORT, 'sale_items is append-only and cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_sale_payments_no_update
BEFORE UPDATE ON sale_payments
BEGIN
    SELECT RAISE(ABORT, 'sale_payments is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_sale_payments_no_delete
BEFORE DELETE ON sale_payments
BEGIN
    SELECT RAISE(ABORT, 'sale_payments is append-only and cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_receipt_prints_no_update
BEFORE UPDATE ON sale_receipt_prints
BEGIN
    SELECT RAISE(ABORT, 'sale_receipt_prints is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_receipt_prints_no_delete
BEFORE DELETE ON sale_receipt_prints
BEGIN
    SELECT RAISE(ABORT, 'sale_receipt_prints is append-only and cannot be deleted');
END;
