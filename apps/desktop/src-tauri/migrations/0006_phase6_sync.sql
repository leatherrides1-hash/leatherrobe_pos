-- Phase 6 Schema: Local Sync Outbox, Sync State, Conflicts, and Automatic Outbox Triggers

CREATE TABLE IF NOT EXISTS sync_outbox (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    event_id TEXT NOT NULL UNIQUE,
    location_id TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    operation TEXT NOT NULL CHECK (operation IN ('INSERT', 'UPDATE')),
    payload_json TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'SYNCED', 'FAILED')),
    retry_count INTEGER NOT NULL DEFAULT 0,
    last_error TEXT NOT NULL DEFAULT '',
    next_retry_at TEXT,
    created_at TEXT NOT NULL,
    synced_at TEXT
) STRICT;

CREATE INDEX IF NOT EXISTS idx_sync_outbox_status ON sync_outbox(status, next_retry_at, seq);

CREATE TABLE IF NOT EXISTS sync_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS sync_conflicts (
    id TEXT PRIMARY KEY,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    local_payload_json TEXT NOT NULL,
    server_payload_json TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'RESOLVED_SERVER', 'RESOLVED_CLIENT')),
    resolved_by TEXT REFERENCES users(id),
    resolved_at TEXT,
    created_at TEXT NOT NULL
) STRICT;

-- Automatic atomic outbox triggers on immutable transactional tables:
CREATE TRIGGER IF NOT EXISTS trg_sync_sales_insert
AFTER INSERT ON sales
BEGIN
    INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
    VALUES (
        NEW.id || ':INSERT',
        NEW.location_id,
        'sale',
        NEW.id,
        'INSERT',
        json_object(
            'id', NEW.id,
            'invoiceNo', NEW.invoice_no,
            'locationId', NEW.location_id,
            'cashierUserId', NEW.cashier_user_id,
            'customerId', NEW.customer_id,
            'priceTier', NEW.price_tier,
            'grossPaisa', NEW.gross_paisa,
            'lineDiscountPaisa', NEW.line_discount_paisa,
            'invoiceDiscountPaisa', NEW.invoice_discount_paisa,
            'totalPaisa', NEW.total_paisa,
            'totalCostPaisa', NEW.total_cost_paisa,
            'changePaisa', NEW.change_paisa,
            'soldAt', NEW.sold_at
        ),
        NEW.sold_at
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_sync_returns_insert
AFTER INSERT ON sales_returns
BEGIN
    INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
    VALUES (
        NEW.id || ':INSERT',
        NEW.location_id,
        'sales_return',
        NEW.id,
        'INSERT',
        json_object(
            'id', NEW.id,
            'returnNo', NEW.return_no,
            'originalSaleId', NEW.original_sale_id,
            'locationId', NEW.location_id,
            'returnType', NEW.return_type,
            'reason', NEW.reason,
            'refundTotalPaisa', NEW.refund_total_paisa,
            'exchangeSaleId', NEW.exchange_sale_id,
            'returnedAt', NEW.returned_at
        ),
        NEW.returned_at
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_sync_movements_insert
AFTER INSERT ON stock_movements
BEGIN
    INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
    VALUES (
        NEW.id || ':INSERT',
        NEW.location_id,
        'stock_movement',
        NEW.id,
        'INSERT',
        json_object(
            'id', NEW.id,
            'locationId', NEW.location_id,
            'variantId', NEW.variant_id,
            'bucket', NEW.bucket,
            'movementType', NEW.movement_type,
            'qtyDelta', NEW.qty_delta,
            'unitCostPaisa', NEW.unit_cost_paisa,
            'referenceType', NEW.reference_type,
            'referenceId', NEW.reference_id,
            'referenceNo', NEW.reference_no,
            'createdAt', NEW.created_at
        ),
        NEW.created_at
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_sync_expenses_insert
AFTER INSERT ON expenses
BEGIN
    INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
    VALUES (
        NEW.id || ':INSERT',
        NEW.location_id,
        'expense',
        NEW.id,
        'INSERT',
        json_object(
            'id', NEW.id,
            'expenseNo', NEW.expense_no,
            'locationId', NEW.location_id,
            'categoryId', NEW.category_id,
            'paymentMethod', NEW.payment_method,
            'amountPaisa', NEW.amount_paisa,
            'paidTo', NEW.paid_to,
            'referenceNo', NEW.reference_no,
            'expenseDate', NEW.expense_date,
            'createdAt', NEW.created_at
        ),
        NEW.created_at
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_sync_audit_insert
AFTER INSERT ON audit_logs
BEGIN
    INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
    VALUES (
        NEW.id || ':INSERT',
        COALESCE(NEW.location_id, 'GLOBAL'),
        'audit_log',
        NEW.id,
        'INSERT',
        json_object(
            'id', NEW.id,
            'locationId', NEW.location_id,
            'deviceId', NEW.device_id,
            'actorUserId', NEW.actor_user_id,
            'action', NEW.action,
            'entityType', NEW.entity_type,
            'entityId', NEW.entity_id,
            'createdAt', NEW.created_at
        ),
        NEW.created_at
    );
END;
