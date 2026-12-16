-- Phase 7 Extension: Outlet-owned products, Industry product verification by outlets,
-- parent warehouse link, and delivery verification comments.

ALTER TABLE locations ADD COLUMN parent_warehouse_id TEXT REFERENCES locations(id);

-- Link existing outlets to the main industry/factory location by default.
UPDATE locations
SET parent_warehouse_id = (SELECT id FROM locations WHERE location_type = 'FACTORY' ORDER BY created_at LIMIT 1)
WHERE location_type = 'OUTLET' AND parent_warehouse_id IS NULL;

ALTER TABLE products ADD COLUMN origin_location_id TEXT REFERENCES locations(id);

UPDATE products
SET origin_location_id = (SELECT id FROM locations WHERE location_type = 'FACTORY' ORDER BY created_at LIMIT 1)
WHERE origin_location_id IS NULL;

CREATE TABLE IF NOT EXISTS product_verifications (
    product_id TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    location_id TEXT NOT NULL REFERENCES locations(id) ON DELETE CASCADE,
    status TEXT NOT NULL CHECK (status IN ('PENDING', 'VERIFIED', 'REJECTED')),
    verified_by TEXT REFERENCES users(id),
    comment TEXT NOT NULL DEFAULT '',
    verified_at TEXT,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (product_id, location_id)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_product_verifications_loc ON product_verifications(location_id, status);

ALTER TABLE stock_transfers ADD COLUMN delivery_comment TEXT NOT NULL DEFAULT '';
