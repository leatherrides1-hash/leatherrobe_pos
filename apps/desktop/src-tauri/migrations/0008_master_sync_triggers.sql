-- Phase 8: Automatic outbox triggers for master entities (locations, categories, products, variants)
-- so the central PostgreSQL Hub always has live branch, product, and SKU metadata.

CREATE TRIGGER IF NOT EXISTS trg_sync_locations_insert
AFTER INSERT ON locations
BEGIN
    INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
    VALUES (
        NEW.id || ':v' || NEW.version || ':INSERT',
        NEW.id,
        'location',
        NEW.id,
        'INSERT',
        json_object(
            'id', NEW.id,
            'code', NEW.code,
            'name', NEW.name,
            'locationType', NEW.location_type,
            'invoicePrefix', NEW.invoice_prefix,
            'isActive', NEW.is_active = 1,
            'parentWarehouseId', NEW.parent_warehouse_id,
            'version', NEW.version,
            'updatedAt', NEW.updated_at
        ),
        NEW.updated_at
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_sync_locations_update
AFTER UPDATE ON locations
BEGIN
    INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
    VALUES (
        NEW.id || ':v' || NEW.version || ':' || NEW.updated_at || ':UPDATE',
        NEW.id,
        'location',
        NEW.id,
        'UPDATE',
        json_object(
            'id', NEW.id,
            'code', NEW.code,
            'name', NEW.name,
            'locationType', NEW.location_type,
            'invoicePrefix', NEW.invoice_prefix,
            'isActive', NEW.is_active = 1,
            'parentWarehouseId', NEW.parent_warehouse_id,
            'version', NEW.version,
            'updatedAt', NEW.updated_at
        ),
        NEW.updated_at
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_sync_categories_insert
AFTER INSERT ON categories
BEGIN
    INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
    VALUES (
        NEW.id || ':v' || NEW.version || ':INSERT',
        'GLOBAL',
        'category',
        NEW.id,
        'INSERT',
        json_object(
            'id', NEW.id,
            'code', NEW.code,
            'name', NEW.name,
            'sortOrder', NEW.sort_order,
            'isActive', NEW.is_active = 1,
            'version', NEW.version,
            'updatedAt', NEW.updated_at
        ),
        NEW.updated_at
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_sync_categories_update
AFTER UPDATE ON categories
BEGIN
    INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
    VALUES (
        NEW.id || ':v' || NEW.version || ':' || NEW.updated_at || ':UPDATE',
        'GLOBAL',
        'category',
        NEW.id,
        'UPDATE',
        json_object(
            'id', NEW.id,
            'code', NEW.code,
            'name', NEW.name,
            'sortOrder', NEW.sort_order,
            'isActive', NEW.is_active = 1,
            'version', NEW.version,
            'updatedAt', NEW.updated_at
        ),
        NEW.updated_at
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_sync_products_insert
AFTER INSERT ON products
BEGIN
    INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
    VALUES (
        NEW.id || ':v' || NEW.version || ':INSERT',
        COALESCE(NEW.origin_location_id, 'GLOBAL'),
        'product',
        NEW.id,
        'INSERT',
        json_object(
            'id', NEW.id,
            'categoryId', NEW.category_id,
            'name', NEW.name,
            'material', NEW.material,
            'isActive', NEW.is_active = 1,
            'originLocationId', NEW.origin_location_id,
            'version', NEW.version,
            'updatedAt', NEW.updated_at
        ),
        NEW.updated_at
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_sync_products_update
AFTER UPDATE ON products
BEGIN
    INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
    VALUES (
        NEW.id || ':v' || NEW.version || ':' || NEW.updated_at || ':UPDATE',
        COALESCE(NEW.origin_location_id, 'GLOBAL'),
        'product',
        NEW.id,
        'UPDATE',
        json_object(
            'id', NEW.id,
            'categoryId', NEW.category_id,
            'name', NEW.name,
            'material', NEW.material,
            'isActive', NEW.is_active = 1,
            'originLocationId', NEW.origin_location_id,
            'version', NEW.version,
            'updatedAt', NEW.updated_at
        ),
        NEW.updated_at
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_sync_variants_insert
AFTER INSERT ON product_variants
BEGIN
    INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
    VALUES (
        NEW.id || ':v' || NEW.version || ':INSERT',
        'GLOBAL',
        'product_variant',
        NEW.id,
        'INSERT',
        json_object(
            'id', NEW.id,
            'productId', NEW.product_id,
            'sku', NEW.sku,
            'size', NEW.size,
            'colour', NEW.colour,
            'retailPricePaisa', NEW.retail_price_paisa,
            'wholesalePricePaisa', NEW.wholesale_price_paisa,
            'reorderLevel', NEW.reorder_level,
            'isActive', NEW.is_active = 1,
            'version', NEW.version,
            'updatedAt', NEW.updated_at
        ),
        NEW.updated_at
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_sync_variants_update
AFTER UPDATE ON product_variants
BEGIN
    INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
    VALUES (
        NEW.id || ':v' || NEW.version || ':' || NEW.updated_at || ':UPDATE',
        'GLOBAL',
        'product_variant',
        NEW.id,
        'UPDATE',
        json_object(
            'id', NEW.id,
            'productId', NEW.product_id,
            'sku', NEW.sku,
            'size', NEW.size,
            'colour', NEW.colour,
            'retailPricePaisa', NEW.retail_price_paisa,
            'wholesalePricePaisa', NEW.wholesale_price_paisa,
            'reorderLevel', NEW.reorder_level,
            'isActive', NEW.is_active = 1,
            'version', NEW.version,
            'updatedAt', NEW.updated_at
        ),
        NEW.updated_at
    );
END;

-- Backfill existing master records so existing installations push their catalog & branches on next sync.
INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
SELECT
    id || ':v' || version || ':INSERT',
    id,
    'location',
    id,
    'INSERT',
    json_object(
        'id', id,
        'code', code,
        'name', name,
        'locationType', location_type,
        'invoicePrefix', invoice_prefix,
        'isActive', is_active = 1,
        'parentWarehouseId', parent_warehouse_id,
        'version', version,
        'updatedAt', updated_at
    ),
    updated_at
FROM locations;

INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
SELECT
    id || ':v' || version || ':INSERT',
    'GLOBAL',
    'category',
    id,
    'INSERT',
    json_object(
        'id', id,
        'code', code,
        'name', name,
        'sortOrder', sort_order,
        'isActive', is_active = 1,
        'version', version,
        'updatedAt', updated_at
    ),
    updated_at
FROM categories;

INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
SELECT
    id || ':v' || version || ':INSERT',
    COALESCE(origin_location_id, 'GLOBAL'),
    'product',
    id,
    'INSERT',
    json_object(
        'id', id,
        'categoryId', category_id,
        'name', name,
        'material', material,
        'isActive', is_active = 1,
        'originLocationId', origin_location_id,
        'version', version,
        'updatedAt', updated_at
    ),
    updated_at
FROM products;

INSERT OR IGNORE INTO sync_outbox (event_id, location_id, entity_type, entity_id, operation, payload_json, created_at)
SELECT
    id || ':v' || version || ':INSERT',
    'GLOBAL',
    'product_variant',
    id,
    'INSERT',
    json_object(
        'id', id,
        'productId', product_id,
        'sku', sku,
        'size', size,
        'colour', colour,
        'retailPricePaisa', retail_price_paisa,
        'wholesalePricePaisa', wholesale_price_paisa,
        'reorderLevel', reorder_level,
        'isActive', is_active = 1,
        'version', version,
        'updatedAt', updated_at
    ),
    updated_at
FROM product_variants;
