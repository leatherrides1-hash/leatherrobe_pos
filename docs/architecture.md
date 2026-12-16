# LeatherRobeInds POS & Retail Management — Technical Architecture

## 1. Platform Stack
- **Desktop Application**: Tauri v2 (Rust backend + React 19 / TypeScript / Vite / Tailwind CSS frontend).
- **Local Database**: SQLite (bundled `rusqlite` with `WAL`, `synchronous = FULL`, `foreign_keys = ON`, `STRICT` tables).
- **Central Server**: Node.js + TypeScript + Fastify + Zod (`apps/server`).
- **Central Database**: PostgreSQL (`apps/server/migrations/001_central_schema.sql`).

## 2. Core Engineering Rules
- **No Barcode / Scanner Features**: Products are identified by unique `sku` and found by keyboard search across product name, SKU, category, size, colour, and material.
- **PKR Whole Paisa**: All money values are stored as 64-bit integers (`i64` in Rust, `INTEGER` in SQLite, `BIGINT` in PostgreSQL), where `100 paisa = Rs. 1.00`. Floating-point arithmetic is never used for money.
- **Globally Unique IDs**: Every entity uses UUIDv7 (`uuid::Uuid::now_v7()`) generated locally so offline terminals never collide.
- **Atomic Transactions**: Sales, line items, split payments, `stock_movements`, `inventory_balances`, `audit_logs`, and `sync_outbox` entries commit inside a single SQLite `IMMEDIATE` transaction.
- **Immutable Ledger & Sales**: `audit_logs`, `stock_movements`, `stock_adjustments`, `production_batches`, `sales`, `sale_items`, `sale_payments`, `sales_returns`, `return_refunds`, `expenses`, and `cash_drawer_movements` are protected by SQLite `BEFORE UPDATE` and `BEFORE DELETE` triggers. Corrections are made only via returns/exchanges or offsetting adjustments.

## 3. Security & RBAC
- Passwords and 4–6 digit manager override PINs are hashed with **Argon2id**.
- Session tokens are 256-bit random values whose SHA-256 hash is stored in `sessions`.
- Every Tauri command enforces permissions in Rust (`require_permission`).
- Restricted actions (`STOCK_ADJUSTMENT`, `TRANSFER_SHORTAGE`, `POS_DISCOUNT`, `CASH_VARIANCE`, `POS_RETURN`, `BACKUP_RESTORE`) require `auth.manager_approve` or a single-use `manager_approvals` record consumed atomically.
- Local backups use **Argon2id** key derivation + **AES-256-GCM** authenticated encryption (`.lrbackup`).

## 4. Offline Synchronization
- SQLite `AFTER INSERT` triggers automatically enqueue transactional events into `sync_outbox` with deterministic `event_id`s (`<id>:INSERT`).
- The sync engine pushes batches to `POST /api/sync/push` and pulls updates from `GET /api/sync/pull?since=<seq>`.
- PostgreSQL deduplicates via `processed_sync_events(event_id)` (`ON CONFLICT DO NOTHING`), ensuring retries never create duplicate records.
- Failed syncs record exponential backoff (`next_retry_at`). Stale master updates are flagged in `sync_conflicts` for admin review.
