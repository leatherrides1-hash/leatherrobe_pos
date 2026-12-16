# LeatherRobeInds POS — Testing Report

## 1. Automated Test Summary

| Suite | Command | Result | Scope Covered |
|---|---|---|---|
| **Desktop Rust Core & Integration** | `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml` | **8 passed, 0 failed** | Whole-paisa PKR arithmetic, proportional discount allocation, Argon2id auth & RBAC, manager approval, immutable audit/sales/movement triggers, catalog & SKU search, locations, transfers & shortages, POS checkout & idempotent retry, cash sessions, factory production intake, employees, customers, returns & exchanges, expenses & digital ledger, dashboard & all 10+ reports, AES-256-GCM encrypted backup/restore, offline sync outbox + HTTP push/pull + conflict resolution. |
| **Desktop Frontend UI & Utils** | `npm.cmd --prefix apps/desktop run test` (`vitest run`) | **3 passed, 0 failed** | PKR paisa & basis-point formatting/parsing, Initial Setup Wizard rendering, Offline Login Screen rendering. |
| **Central Sync Server** | `npm.cmd --prefix apps/server run test` (`vitest run`) | **1 passed, 0 failed** | Device secret auth (`401`), idempotent `POST /api/sync/push` retry deduplication, version conflict detection (`sync_conflicts`), `GET /api/sync/pull` cursor pagination, consolidated summary. |
| **TypeScript & Vite Production Build** | `npm.cmd --prefix apps/desktop run build` & `npm.cmd --prefix apps/server run build` | **Passed** | Strict TypeScript typechecking (`tsc`) and Vite production bundling. |
| **Windows Installer Bundle** | `npx.cmd tauri build --bundles nsis` | **Passed** | Built `LeatherRobeInds POS_0.1.0_x64-setup.exe` (`6.52 MiB`) and release `leatherrobe-desktop.exe`. |

## 2. Manual Pre-Launch Checklist
- [ ] Run a test receipt print on the physical 80mm/58mm thermal printer at the outlet before go-live.
- [ ] Configure `apps/server/.env` and run `npm run migrate` against PostgreSQL on the dedicated factory server PC.
