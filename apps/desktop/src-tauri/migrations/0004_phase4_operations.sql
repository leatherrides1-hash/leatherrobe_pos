-- Phase 4 Schema: Employees, Factory Production Intake, Sales Returns & Exchanges,
-- Expense Categories, Expenses, and Bank/Digital Accounts.
-- All money columns are whole paisa INTEGERs. Ledger/transaction tables are append-only.

CREATE TABLE IF NOT EXISTS employees (
    id TEXT PRIMARY KEY,
    employee_code TEXT NOT NULL UNIQUE,
    full_name TEXT NOT NULL,
    phone TEXT NOT NULL DEFAULT '',
    cnic_last4 TEXT NOT NULL DEFAULT '',
    designation TEXT NOT NULL,
    location_id TEXT NOT NULL REFERENCES locations(id),
    user_id TEXT UNIQUE REFERENCES users(id),
    hire_date TEXT NOT NULL,
    base_salary_paisa INTEGER NOT NULL DEFAULT 0 CHECK (base_salary_paisa >= 0),
    is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE INDEX IF NOT EXISTS idx_employees_location ON employees(location_id);
CREATE INDEX IF NOT EXISTS idx_employees_name ON employees(full_name COLLATE NOCASE);

CREATE TABLE IF NOT EXISTS production_batches (
    id TEXT PRIMARY KEY,
    batch_no TEXT NOT NULL UNIQUE,
    location_id TEXT NOT NULL REFERENCES locations(id),
    worker_employee_id TEXT REFERENCES employees(id),
    notes TEXT NOT NULL DEFAULT '',
    produced_at TEXT NOT NULL,
    created_by TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL,
    created_at TEXT NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_production_batches_loc ON production_batches(location_id, produced_at DESC);

CREATE TABLE IF NOT EXISTS production_batch_items (
    id TEXT PRIMARY KEY,
    batch_id TEXT NOT NULL REFERENCES production_batches(id),
    variant_id TEXT NOT NULL REFERENCES product_variants(id),
    qty INTEGER NOT NULL CHECK (qty > 0),
    unit_cost_paisa INTEGER NOT NULL CHECK (unit_cost_paisa >= 0),
    UNIQUE (batch_id, variant_id)
) STRICT;

CREATE TRIGGER IF NOT EXISTS trg_production_batches_no_update
BEFORE UPDATE ON production_batches
BEGIN
    SELECT RAISE(ABORT, 'production_batches is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_production_batches_no_delete
BEFORE DELETE ON production_batches
BEGIN
    SELECT RAISE(ABORT, 'production_batches is append-only and cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_production_batch_items_no_update
BEFORE UPDATE ON production_batch_items
BEGIN
    SELECT RAISE(ABORT, 'production_batch_items is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_production_batch_items_no_delete
BEFORE DELETE ON production_batch_items
BEGIN
    SELECT RAISE(ABORT, 'production_batch_items is append-only and cannot be deleted');
END;

CREATE TABLE IF NOT EXISTS sales_returns (
    id TEXT PRIMARY KEY,
    return_no TEXT NOT NULL UNIQUE,
    client_request_id TEXT NOT NULL UNIQUE,
    original_sale_id TEXT NOT NULL REFERENCES sales(id),
    location_id TEXT NOT NULL REFERENCES locations(id),
    cash_session_id TEXT REFERENCES cash_sessions(id),
    cashier_user_id TEXT NOT NULL REFERENCES users(id),
    manager_approval_id TEXT REFERENCES manager_approvals(id),
    return_type TEXT NOT NULL CHECK (return_type IN ('RETURN', 'EXCHANGE')),
    reason TEXT NOT NULL,
    refund_total_paisa INTEGER NOT NULL CHECK (refund_total_paisa >= 0),
    exchange_sale_id TEXT REFERENCES sales(id),
    returned_at TEXT NOT NULL,
    device_id TEXT NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_sales_returns_sale ON sales_returns(original_sale_id);
CREATE INDEX IF NOT EXISTS idx_sales_returns_loc_time ON sales_returns(location_id, returned_at DESC);

CREATE TABLE IF NOT EXISTS sales_return_items (
    id TEXT PRIMARY KEY,
    sales_return_id TEXT NOT NULL REFERENCES sales_returns(id),
    original_sale_item_id TEXT NOT NULL REFERENCES sale_items(id),
    variant_id TEXT NOT NULL REFERENCES product_variants(id),
    qty INTEGER NOT NULL CHECK (qty > 0),
    unit_refund_paisa INTEGER NOT NULL CHECK (unit_refund_paisa >= 0),
    line_refund_paisa INTEGER NOT NULL CHECK (line_refund_paisa >= 0),
    restock_flag INTEGER NOT NULL DEFAULT 1 CHECK (restock_flag IN (0, 1)),
    UNIQUE (sales_return_id, original_sale_item_id)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_return_items_orig ON sales_return_items(original_sale_item_id);

CREATE TABLE IF NOT EXISTS return_refunds (
    id TEXT PRIMARY KEY,
    sales_return_id TEXT NOT NULL REFERENCES sales_returns(id),
    location_id TEXT NOT NULL REFERENCES locations(id),
    cash_session_id TEXT REFERENCES cash_sessions(id),
    method TEXT NOT NULL CHECK (method IN ('CASH', 'BANK_TRANSFER', 'CARD', 'JAZZCASH', 'EASYPAISA')),
    amount_paisa INTEGER NOT NULL CHECK (amount_paisa > 0),
    reference_no TEXT NOT NULL DEFAULT '',
    refunded_at TEXT NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_return_refunds_session ON return_refunds(cash_session_id, method);

CREATE TRIGGER IF NOT EXISTS trg_sales_returns_no_update
BEFORE UPDATE ON sales_returns
BEGIN
    SELECT RAISE(ABORT, 'sales_returns is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_sales_returns_no_delete
BEFORE DELETE ON sales_returns
BEGIN
    SELECT RAISE(ABORT, 'sales_returns is append-only and cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_sales_return_items_no_update
BEFORE UPDATE ON sales_return_items
BEGIN
    SELECT RAISE(ABORT, 'sales_return_items is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_sales_return_items_no_delete
BEFORE DELETE ON sales_return_items
BEGIN
    SELECT RAISE(ABORT, 'sales_return_items is append-only and cannot be deleted');
END;

CREATE TRIGGER IF NOT EXISTS trg_return_refunds_no_update
BEFORE UPDATE ON return_refunds
BEGIN
    SELECT RAISE(ABORT, 'return_refunds is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_return_refunds_no_delete
BEFORE DELETE ON return_refunds
BEGIN
    SELECT RAISE(ABORT, 'return_refunds is append-only and cannot be deleted');
END;

CREATE TABLE IF NOT EXISTS expense_categories (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS expenses (
    id TEXT PRIMARY KEY,
    expense_no TEXT NOT NULL UNIQUE,
    location_id TEXT NOT NULL REFERENCES locations(id),
    cash_session_id TEXT REFERENCES cash_sessions(id),
    category_id TEXT NOT NULL REFERENCES expense_categories(id),
    payment_method TEXT NOT NULL CHECK (payment_method IN ('CASH', 'BANK_TRANSFER', 'CARD', 'JAZZCASH', 'EASYPAISA')),
    amount_paisa INTEGER NOT NULL CHECK (amount_paisa > 0),
    paid_to TEXT NOT NULL DEFAULT '',
    reference_no TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL,
    expense_date TEXT NOT NULL,
    created_by TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL,
    created_at TEXT NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_expenses_loc_date ON expenses(location_id, expense_date DESC);
CREATE INDEX IF NOT EXISTS idx_expenses_session ON expenses(cash_session_id, payment_method);

CREATE TRIGGER IF NOT EXISTS trg_expenses_no_update
BEFORE UPDATE ON expenses
BEGIN
    SELECT RAISE(ABORT, 'expenses is append-only and cannot be updated');
END;

CREATE TRIGGER IF NOT EXISTS trg_expenses_no_delete
BEFORE DELETE ON expenses
BEGIN
    SELECT RAISE(ABORT, 'expenses is append-only and cannot be deleted');
END;

CREATE TABLE IF NOT EXISTS bank_digital_accounts (
    id TEXT PRIMARY KEY,
    location_id TEXT REFERENCES locations(id),
    account_type TEXT NOT NULL CHECK (account_type IN ('BANK', 'CARD_POS', 'JAZZCASH', 'EASYPAISA')),
    account_name TEXT NOT NULL,
    account_number TEXT NOT NULL DEFAULT '',
    is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;
