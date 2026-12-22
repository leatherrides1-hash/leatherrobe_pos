use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

use crate::error::AppResult;
use crate::ids::{new_id, utc_now_iso};

/// Thread-safe handle to the local SQLite database connection and device identity.
pub struct DbState {
    pub conn: Mutex<Connection>,
    pub device_id: String,
    pub db_path: String,
}

const MIGRATIONS: &[(&str, &str)] = &[
    ("0001_phase1_core", include_str!("../../migrations/0001_phase1_core.sql")),
    ("0002_phase2_inventory", include_str!("../../migrations/0002_phase2_inventory.sql")),
    ("0003_phase3_pos", include_str!("../../migrations/0003_phase3_pos.sql")),
    ("0004_phase4_operations", include_str!("../../migrations/0004_phase4_operations.sql")),
    ("0005_phase5_backups", include_str!("../../migrations/0005_phase5_backups.sql")),
    ("0006_phase6_sync", include_str!("../../migrations/0006_phase6_sync.sql")),
    ("0007_branch_catalog_and_delivery", include_str!("../../migrations/0007_branch_catalog_and_delivery.sql")),
    ("0008_master_sync_triggers", include_str!("../../migrations/0008_master_sync_triggers.sql")),
];

struct PermissionSeed {
    code: &'static str,
    module: &'static str,
    description: &'static str,
}

const PERMISSIONS: &[PermissionSeed] = &[
    PermissionSeed { code: "auth.manager_approve", module: "Security", description: "Approve restricted POS and inventory actions" },
    PermissionSeed { code: "users.view", module: "Security", description: "View user accounts and branch assignments" },
    PermissionSeed { code: "users.manage", module: "Security", description: "Create, edit, and deactivate user accounts" },
    PermissionSeed { code: "roles.view", module: "Security", description: "View roles and permission matrices" },
    PermissionSeed { code: "roles.manage", module: "Security", description: "Modify role permissions and discount limits" },
    PermissionSeed { code: "locations.view", module: "Locations", description: "View factory, warehouse, and outlet locations" },
    PermissionSeed { code: "locations.manage", module: "Locations", description: "Create or update factory, warehouse, and outlet locations" },
    PermissionSeed { code: "audit.view", module: "Security", description: "Inspect immutable audit logs" },
    PermissionSeed { code: "catalog.view", module: "Catalog", description: "View products, categories, and SKU variants" },
    PermissionSeed { code: "catalog.manage", module: "Catalog", description: "Create or update products, categories, and SKU variants" },
    PermissionSeed { code: "catalog.view_cost", module: "Catalog", description: "See and edit product cost prices and stock valuation" },
    PermissionSeed { code: "inventory.view", module: "Inventory", description: "View branch stock balances and movements" },
    PermissionSeed { code: "inventory.adjust", module: "Inventory", description: "Create stock adjustments" },
    PermissionSeed { code: "transfers.view", module: "Transfers", description: "View stock transfers" },
    PermissionSeed { code: "transfers.create", module: "Transfers", description: "Draft stock transfer requests" },
    PermissionSeed { code: "transfers.approve", module: "Transfers", description: "Approve or cancel stock transfers" },
    PermissionSeed { code: "transfers.dispatch", module: "Transfers", description: "Dispatch stock transfers" },
    PermissionSeed { code: "transfers.receive", module: "Transfers", description: "Confirm stock transfer receipt" },
    PermissionSeed { code: "pos.checkout", module: "POS", description: "Process POS sales and print receipts" },
    PermissionSeed { code: "pos.return", module: "POS", description: "Process sales returns and exchanges" },
    PermissionSeed { code: "pos.wholesale", module: "POS", description: "Sell at wholesale prices" },
    PermissionSeed { code: "sales.view", module: "POS", description: "View every sale at the signed-in location and reprint receipts" },
    PermissionSeed { code: "cash.manage", module: "Cash", description: "Open/close cashier sessions and record drawer movements" },
    PermissionSeed { code: "purchases.manage", module: "Purchases", description: "Manage suppliers and purchase receiving" },
    PermissionSeed { code: "production.manage", module: "Factory", description: "Record in-house factory production intake into stock" },
    PermissionSeed { code: "customers.manage", module: "Customers", description: "Manage retail and wholesale customers" },
    PermissionSeed { code: "expenses.manage", module: "Expenses", description: "Record and manage branch expenses" },
    PermissionSeed { code: "employees.manage", module: "Employees", description: "Manage employee records" },
    PermissionSeed { code: "reports.view", module: "Reports", description: "View sales and inventory reports" },
    PermissionSeed { code: "reports.profit", module: "Reports", description: "View cost and gross profit reports" },
    PermissionSeed { code: "settings.manage", module: "System", description: "Manage system and printer settings" },
    PermissionSeed { code: "backup.manage", module: "System", description: "Create and restore encrypted backups" },
    PermissionSeed { code: "sync.manage", module: "Sync", description: "Trigger synchronization and resolve conflicts" },
];

struct RoleSeed {
    name: &'static str,
    description: &'static str,
    max_discount_bps: i64,
    permissions: &'static [&'static str],
}

const ROLES: &[RoleSeed] = &[
    RoleSeed {
        name: "ADMIN",
        description: "Full system administrator across all locations and settings",
        max_discount_bps: 10_000,
        permissions: &[], // Admin receives every permission in PERMISSIONS
    },
    RoleSeed {
        name: "MANAGER",
        description: "Branch/operations manager with override and approval authority",
        max_discount_bps: 2_500,
        permissions: &[
            "auth.manager_approve",
            "users.view",
            "roles.view",
            "locations.view",
            "audit.view",
            "catalog.view",
            "catalog.manage",
            "catalog.view_cost",
            "inventory.view",
            "inventory.adjust",
            "transfers.view",
            "transfers.create",
            "transfers.approve",
            "transfers.dispatch",
            "transfers.receive",
            "pos.checkout",
            "pos.return",
            "pos.wholesale",
            "sales.view",
            "cash.manage",
            "production.manage",
            "customers.manage",
            "expenses.manage",
            "employees.manage",
            "reports.view",
            "reports.profit",
            "sync.manage",
        ],
    },
    RoleSeed {
        name: "CASHIER",
        description: "Outlet cashier for POS billing, returns (with approval), and cash sessions",
        max_discount_bps: 500,
        permissions: &[
            "locations.view",
            "catalog.view",
            "inventory.view",
            "transfers.view",
            "pos.checkout",
            "cash.manage",
            "customers.manage",
        ],
    },
    RoleSeed {
        name: "INVENTORY_MANAGER",
        description: "Factory/warehouse stock controller for catalog, purchases, and transfers",
        max_discount_bps: 0,
        permissions: &[
            "locations.view",
            "catalog.view",
            "catalog.manage",
            "catalog.view_cost",
            "inventory.view",
            "inventory.adjust",
            "transfers.view",
            "transfers.create",
            "transfers.dispatch",
            "transfers.receive",
            "production.manage",
            "reports.view",
        ],
    },
    RoleSeed {
        name: "ACCOUNTANT",
        description: "Finance and audit reviewer for expenses, reconciliation, and profit reports",
        max_discount_bps: 0,
        permissions: &[
            "locations.view",
            "audit.view",
            "catalog.view",
            "catalog.view_cost",
            "inventory.view",
            "transfers.view",
            "sales.view",
            "expenses.manage",
            "reports.view",
            "reports.profit",
        ],
    },
];

/// The seven product categories required by the business. These are structural reference data
/// (not sample data); administrators can rename, re-order, or deactivate them, and add more.
const CATEGORIES: &[(&str, &str, i64)] = &[
    ("JKT", "Leather Jackets", 10),
    ("BAG", "Leather Bags", 20),
    ("WAL", "Leather Wallets", 30),
    ("BLT", "Leather Belts", 40),
    ("SHO", "Leather Shoes", 50),
    ("ACC", "Leather Accessories", 60),
    ("OTH", "Other Products", 70),
];

const EXPENSE_CATEGORIES: &[&str] = &[
    "Raw Leather & Materials",
    "Worker Wages",
    "Rent",
    "Utilities",
    "Freight & Courier",
    "Maintenance",
    "Packaging",
    "Other",
];

/// Opens the SQLite database at `path` (or `:memory:` in tests), applies durability PRAGMAs,
/// runs pending migrations, and seeds structural roles/permissions/categories/initial locations.
pub fn init_database(path: Option<&Path>) -> AppResult<DbState> {
    let (mut conn, db_path_str) = match path {
        Some(p) => {
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    crate::error::AppError::Internal(format!("Failed to create DB directory: {e}"))
                })?;
            }
            (Connection::open(p)?, p.to_string_lossy().to_string())
        }
        None => (Connection::open_in_memory()?, ":memory:".to_string()),
    };

    configure_pragmas(&conn)?;
    run_migrations(&mut conn)?;
    seed_structural_data(&mut conn)?;
    let device_id = ensure_device_id(&mut conn)?;

    Ok(DbState {
        conn: Mutex::new(conn),
        device_id,
        db_path: db_path_str,
    })
}

fn configure_pragmas(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = FULL;
        PRAGMA foreign_keys = ON;
        PRAGMA busy_timeout = 5000;
        ",
    )?;
    Ok(())
}

fn run_migrations(conn: &mut Connection) -> AppResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version TEXT PRIMARY KEY, applied_at TEXT NOT NULL);",
    )?;

    for (version, sql) in MIGRATIONS {
        let already_applied: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
            params![version],
            |row| row.get(0),
        )?;

        if !already_applied {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute_batch(sql)?;
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                params![version, utc_now_iso()],
            )?;
            tx.commit()?;
        }
    }
    Ok(())
}

fn seed_structural_data(conn: &mut Connection) -> AppResult<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let now = utc_now_iso();

    // 1. Permissions: insert new ones, refresh descriptions of existing ones.
    let mut newly_added_permissions: HashSet<&str> = HashSet::new();
    for perm in PERMISSIONS {
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM permissions WHERE code = ?1)",
            params![perm.code],
            |r| r.get(0),
        )?;
        if exists {
            tx.execute(
                "UPDATE permissions SET module = ?2, description = ?3 WHERE code = ?1",
                params![perm.code, perm.module, perm.description],
            )?;
        } else {
            tx.execute(
                "INSERT INTO permissions (id, code, module, description) VALUES (?1, ?2, ?3, ?4)",
                params![new_id(), perm.code, perm.module, perm.description],
            )?;
            newly_added_permissions.insert(perm.code);
        }
    }

    // 2. Roles: create missing system roles. Default grants are applied only to newly created
    //    roles or for newly introduced permissions, so an administrator's customisations
    //    (e.g. removing a permission from CASHIER) are never silently reverted on upgrade.
    for role in ROLES {
        let existing_role_id: Option<String> = tx
            .query_row("SELECT id FROM roles WHERE name = ?1", params![role.name], |r| r.get(0))
            .optional()?;

        let (role_id, is_new_role) = match existing_role_id {
            Some(id) => (id, false),
            None => {
                let id = new_id();
                tx.execute(
                    "INSERT INTO roles (id, name, description, max_discount_bps, is_system, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, 1, ?5, ?5)",
                    params![id, role.name, role.description, role.max_discount_bps, now],
                )?;
                (id, true)
            }
        };

        if role.name == "ADMIN" {
            tx.execute(
                "INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
                 SELECT ?1, id FROM permissions",
                params![role_id],
            )?;
            continue;
        }

        for code in role.permissions {
            if is_new_role || newly_added_permissions.contains(code) {
                tx.execute(
                    "INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
                     SELECT ?1, id FROM permissions WHERE code = ?2",
                    params![role_id, code],
                )?;
            }
        }
    }

    // 3. Required product categories (inserted once by code; admin edits are preserved).
    for (code, name, sort_order) in CATEGORIES {
        tx.execute(
            "INSERT OR IGNORE INTO categories (id, code, name, sort_order, is_active, created_at, updated_at, version)
             VALUES (?1, ?2, ?3, ?4, 1, ?5, ?5, 1)",
            params![new_id(), code, name, sort_order, now],
        )?;
    }

    // 3b. Default expense categories (inserted once by name).
    for name in EXPENSE_CATEGORIES {
        tx.execute(
            "INSERT OR IGNORE INTO expense_categories (id, name, is_active, created_at)
             VALUES (?1, ?2, 1, ?3)",
            params![new_id(), name, now],
        )?;
    }

    // 4. Initial 2 locations (1 Factory, 1 Outlet) only if no locations exist yet.
    let loc_count: i64 = tx.query_row("SELECT COUNT(*) FROM locations", [], |r| r.get(0))?;
    if loc_count == 0 {
        tx.execute(
            "INSERT INTO locations (id, code, name, location_type, invoice_prefix, address, phone, is_active, created_at, updated_at, version)
             VALUES (?1, 'FAC-01', 'LeatherRobeInds Factory', 'FACTORY', 'FAC1', '', '', 1, ?2, ?2, 1)",
            params![new_id(), now],
        )?;
        tx.execute(
            "INSERT INTO locations (id, code, name, location_type, invoice_prefix, address, phone, is_active, created_at, updated_at, version)
             VALUES (?1, 'OUT-01', 'LeatherRobeInds Flagship Outlet', 'OUTLET', 'OUT1', '', '', 1, ?2, ?2, 1)",
            params![new_id(), now],
        )?;
    }

    tx.commit()?;
    Ok(())
}

fn ensure_device_id(conn: &mut Connection) -> AppResult<String> {
    let existing: Option<String> = conn
        .query_row(
            "SELECT value_json FROM system_settings WHERE location_id IS NULL AND key = 'device_id'",
            [],
            |r| r.get(0),
        )
        .optional()?;

    if let Some(raw) = existing {
        if let Ok(parsed) = serde_json::from_str::<String>(&raw) {
            return Ok(parsed);
        }
    }

    let device_id = new_id();
    let json_val = serde_json::to_string(&device_id)
        .map_err(|e| crate::error::AppError::Internal(e.to_string()))?;
    conn.execute(
        "INSERT INTO system_settings (id, location_id, key, value_json, updated_at)
         VALUES (?1, NULL, 'device_id', ?2, ?3)",
        params![new_id(), json_val, utc_now_iso()],
    )?;
    Ok(device_id)
}
