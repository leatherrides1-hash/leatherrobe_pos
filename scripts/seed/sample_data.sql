-- Removable Sample Data for LeatherRobeInds POS (Testing / Demo Only)
-- Requires at least one user in `users` and the 7 seeded categories in `categories`.

INSERT OR IGNORE INTO products (id, category_id, name, description, material, is_active, created_by, created_at, updated_at, version)
SELECT
    'sample-prod-jkt-01',
    c.id,
    'Sample Heritage Biker Jacket',
    'Removable sample product for training and testing',
    'Full-Grain Lambskin',
    1,
    (SELECT id FROM users LIMIT 1),
    datetime('now'),
    datetime('now'),
    1
FROM categories c WHERE c.code = 'JKT' AND EXISTS (SELECT 1 FROM users);

INSERT OR IGNORE INTO product_variants (id, product_id, sku, size, colour, cost_price_paisa, retail_price_paisa, wholesale_price_paisa, reorder_level, is_active, created_at, updated_at, version)
SELECT 'sample-var-jkt-m', 'sample-prod-jkt-01', 'SMP-JKT-M-BLK', 'M', 'Black', 1200000, 2200000, 1750000, 3, 1, datetime('now'), datetime('now'), 1
WHERE EXISTS (SELECT 1 FROM products WHERE id = 'sample-prod-jkt-01');

INSERT OR IGNORE INTO product_variants (id, product_id, sku, size, colour, cost_price_paisa, retail_price_paisa, wholesale_price_paisa, reorder_level, is_active, created_at, updated_at, version)
SELECT 'sample-var-jkt-l', 'sample-prod-jkt-01', 'SMP-JKT-L-BRN', 'L', 'Brown', 1250000, 2250000, 1800000, 3, 1, datetime('now'), datetime('now'), 1
WHERE EXISTS (SELECT 1 FROM products WHERE id = 'sample-prod-jkt-01');
