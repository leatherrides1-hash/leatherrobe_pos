pub mod audit;
pub mod auth;
pub mod commands;
pub mod db;
pub mod error;
pub mod ids;
pub mod money;
pub mod services;

#[cfg(test)]
mod tests_phase3;
#[cfg(test)]
mod tests_phase4;
#[cfg(test)]
mod tests_phase5;
#[cfg(test)]
mod tests_phase6;
#[cfg(test)]
mod tests_phase7;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve Tauri app data directory");
            let db_path = data_dir.join("leatherrobe_pos.db");
            let db_state = db::init_database(Some(&db_path))
                .expect("Failed to initialize local SQLite database");
            app.manage(db_state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap_status,
            commands::initialize_admin,
            commands::login,
            commands::logout,
            commands::get_current_session,
            commands::change_own_password,
            commands::verify_manager_approval,
            commands::list_locations,
            commands::list_permissions,
            commands::list_roles,
            commands::update_role_permissions,
            commands::list_users,
            commands::create_user,
            commands::update_user,
            commands::list_audit_logs,
            commands::save_location,
            commands::list_categories,
            commands::save_category,
            commands::list_products,
            commands::get_product,
            commands::suggest_product_code,
            commands::search_variants,
            commands::save_product,
            commands::verify_product_for_location,
            commands::delete_product,
            commands::list_stock_levels,
            commands::count_low_stock,
            commands::list_movements,
            commands::create_adjustment,
            commands::verify_inventory_ledger,
            commands::get_cross_branch_availability,
            commands::list_transfers,
            commands::get_transfer,
            commands::create_transfer,
            commands::update_transfer_draft,
            commands::approve_transfer,
            commands::dispatch_transfer,
            commands::receive_transfer,
            commands::cancel_transfer,
            commands::search_customers,
            commands::create_customer,
            commands::get_active_cash_session,
            commands::open_cash_session,
            commands::get_cash_session_summary,
            commands::add_drawer_movement,
            commands::close_cash_session,
            commands::list_cash_sessions,
            commands::checkout,
            commands::get_receipt,
            commands::list_sales,
            commands::record_receipt_print,
            commands::get_receipt_settings,
            commands::save_receipt_settings,
            commands::list_customers,
            commands::update_customer,
            commands::get_customer_history,
            commands::list_employees,
            commands::save_employee,
            commands::list_production_batches,
            commands::get_production_batch,
            commands::record_production,
            commands::get_returnable_sale,
            commands::list_sales_returns,
            commands::create_sales_return,
            commands::list_expense_categories,
            commands::create_expense_category,
            commands::list_expenses,
            commands::create_expense,
            commands::list_bank_digital_accounts,
            commands::save_bank_digital_account,
            commands::list_digital_ledger,
            commands::get_system_settings,
            commands::save_system_settings,
            commands::get_admin_dashboard,
            commands::report_period_sales,
            commands::report_branch_sales,
            commands::report_product_sales,
            commands::report_cashier_sales,
            commands::report_gross_profit,
            commands::report_expenses,
            commands::report_payment_reconciliation,
            commands::report_stock_valuation,
            commands::report_returns_refunds,
            commands::report_transfer_history,
            commands::report_stock_movements,
            commands::list_backups,
            commands::create_encrypted_backup,
            commands::restore_encrypted_backup,
            commands::get_sync_status,
            commands::list_sync_outbox,
            commands::list_sync_conflicts,
            commands::resolve_sync_conflict,
            commands::run_sync_now,
            commands::get_hub_stock_availability,
        ])
        .run(tauri::generate_context!())
        .expect("error while running LeatherRobeInds POS");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::AuditLogFilter;
    use crate::error::AppError;
    use crate::services::admin_service::{
        create_user, list_audit_logs, list_roles, list_users, update_role_permissions, update_user,
        CreateUserInput, UpdateRolePermissionsInput, UpdateUserInput,
    };
    use crate::services::auth_service::{
        get_bootstrap_status, initialize_admin, login, logout, verify_manager_approval,
        InitializeAdminInput, LoginInput, ManagerApprovalInput,
    };

    fn setup_test_db() -> db::DbState {
        db::init_database(None).expect("in-memory DB init should succeed")
    }

    #[test]
    fn phase1_auth_rbac_manager_approval_and_immutable_audit() {
        let state = setup_test_db();
        let mut conn = state.conn.lock().unwrap();

        // 1. Bootstrap reports initial setup needed + 2 locations (Factory + Outlet)
        let status = get_bootstrap_status(&conn, &state.device_id).unwrap();
        assert!(status.needs_initial_setup);
        assert_eq!(status.locations.len(), 2);
        let outlet_id = status
            .locations
            .iter()
            .find(|l| l.location_type == "OUTLET")
            .unwrap()
            .id
            .clone();

        // 2. Initialize admin without hardcoded repo passwords
        let admin_session = initialize_admin(
            &mut conn,
            &state.device_id,
            InitializeAdminInput {
                username: "owner".into(),
                full_name: "Muhammad Ali".into(),
                password: "StrongPassword!123".into(),
                pin: Some("4829".into()),
                factory_name: None,
                outlet_name: None,
            },
        )
        .unwrap();
        assert_eq!(admin_session.role_name, "ADMIN");

        // Second init attempt must fail
        let second_init = initialize_admin(
            &mut conn,
            &state.device_id,
            InitializeAdminInput {
                username: "other".into(),
                full_name: "Other".into(),
                password: "StrongPassword!123".into(),
                pin: None,
                factory_name: None,
                outlet_name: None,
            },
        );
        assert!(matches!(second_init, Err(AppError::Conflict(_))));

        // 3. Create a CASHIER user assigned only to outlet
        let roles = list_roles(&conn, &admin_session.session_token).unwrap();
        let cashier_role = roles.iter().find(|r| r.name == "CASHIER").unwrap();
        let cashier = create_user(
            &mut conn,
            &state.device_id,
            &admin_session.session_token,
            CreateUserInput {
                username: "cashier1".into(),
                full_name: "Ayesha Khan".into(),
                password: "CashierPass!123".into(),
                pin: None,
                role_id: cashier_role.id.clone(),
                default_location_id: outlet_id.clone(),
                location_ids: vec![outlet_id.clone()],
            },
        )
        .unwrap();
        assert_eq!(cashier.role_name, "CASHIER");

        // 4. Cashier login works at outlet, but fails at factory (unassigned location)
        let factory_id = status
            .locations
            .iter()
            .find(|l| l.location_type == "FACTORY")
            .unwrap()
            .id
            .clone();
        let denied_loc = login(
            &mut conn,
            &state.device_id,
            LoginInput {
                username: "cashier1".into(),
                password: "CashierPass!123".into(),
                location_id: factory_id,
            },
        );
        assert!(matches!(denied_loc, Err(AppError::Forbidden(_))));

        let cashier_session = login(
            &mut conn,
            &state.device_id,
            LoginInput {
                username: "cashier1".into(),
                password: "CashierPass!123".into(),
                location_id: outlet_id.clone(),
            },
        )
        .unwrap();

        // 5. Backend RBAC blocks cashier from viewing users, roles, or audit logs
        assert!(matches!(
            list_users(&conn, &cashier_session.session_token),
            Err(AppError::Forbidden(_))
        ));
        assert!(matches!(
            list_audit_logs(
                &conn,
                &cashier_session.session_token,
                AuditLogFilter {
                    location_id: None,
                    action: None,
                    entity_type: None,
                    search: None,
                    limit: None,
                    offset: None,
                }
            ),
            Err(AppError::Forbidden(_))
        ));

        // 6. Manager approval succeeds with admin PIN and fails with wrong secret or cashier credentials
        let bad_mgr = verify_manager_approval(
            &mut conn,
            &state.device_id,
            &cashier_session.session_token,
            ManagerApprovalInput {
                manager_username: "cashier1".into(),
                manager_secret: "CashierPass!123".into(),
                action_type: "DISCOUNT_OVERRIDE".into(),
                target_entity: "sale".into(),
                target_id: "test-1".into(),
                reason: "VIP customer".into(),
            },
        );
        assert!(matches!(bad_mgr, Err(AppError::ManagerApprovalFailed(_))));

        let approval = verify_manager_approval(
            &mut conn,
            &state.device_id,
            &cashier_session.session_token,
            ManagerApprovalInput {
                manager_username: "owner".into(),
                manager_secret: "4829".into(),
                action_type: "DISCOUNT_OVERRIDE".into(),
                target_entity: "sale".into(),
                target_id: "test-1".into(),
                reason: "VIP leather jacket discount".into(),
            },
        )
        .unwrap();
        assert!(!approval.approval_id.is_empty());

        // 7. Admin updates cashier role permissions & deactivates cashier (revokes session)
        update_role_permissions(
            &mut conn,
            &state.device_id,
            &admin_session.session_token,
            UpdateRolePermissionsInput {
                role_id: cashier_role.id.clone(),
                max_discount_bps: 750,
                permission_codes: vec!["pos.checkout".into(), "locations.view".into()],
            },
        )
        .unwrap();

        update_user(
            &mut conn,
            &state.device_id,
            &admin_session.session_token,
            UpdateUserInput {
                user_id: cashier.id.clone(),
                full_name: "Ayesha Khan".into(),
                role_id: cashier_role.id.clone(),
                default_location_id: outlet_id,
                location_ids: vec![],
                is_active: false,
                reset_password: None,
                reset_pin: None,
            },
        )
        .unwrap();

        // Deactivated cashier's session is immediately invalid
        assert!(matches!(
            logout(&mut conn, &state.device_id, &cashier_session.session_token),
            Err(AppError::Unauthenticated)
        ));

        // 8. Audit logs record everything and SQLite triggers block UPDATE and DELETE
        let logs = list_audit_logs(
            &conn,
            &admin_session.session_token,
            AuditLogFilter {
                location_id: None,
                action: None,
                entity_type: None,
                search: None,
                limit: Some(50),
                offset: Some(0),
            },
        )
        .unwrap();
        assert!(logs.total >= 6);

        let update_res = conn.execute("UPDATE audit_logs SET action = 'TAMPERED'", []);
        assert!(update_res.is_err());
        let delete_res = conn.execute("DELETE FROM audit_logs", []);
        assert!(delete_res.is_err());
    }

    #[test]
    fn phase2_catalog_inventory_and_transfers() {
        use crate::services::catalog_service::{
            list_categories, list_products, save_product, search_variants, suggest_product_code,
            ProductListFilter, SaveProductInput, VariantInput, VariantSearchInput,
        };
        use crate::services::inventory_service::{
            count_low_stock, create_adjustment, find_ledger_mismatches, list_stock_levels,
            verify_inventory_ledger, AdjustmentItemInput, CreateAdjustmentInput, StockLevelFilter,
        };
        use crate::services::location_service::save_location;
        use crate::services::transfer_service::{
            approve_transfer, cancel_transfer, create_transfer, dispatch_transfer, get_transfer,
            receive_transfer, CancelTransferInput, CreateTransferInput, DispatchItemInput,
            DispatchTransferInput, ReceiveItemInput, ReceiveTransferInput, TransferItemInput,
            TransferNoteInput,
        };

        let state = setup_test_db();
        let mut conn = state.conn.lock().unwrap();
        let boot = get_bootstrap_status(&conn, &state.device_id).unwrap();
        let factory_id = boot.locations.iter().find(|l| l.location_type == "FACTORY").unwrap().id.clone();
        let outlet_id = boot.locations.iter().find(|l| l.location_type == "OUTLET").unwrap().id.clone();

        let admin_out = initialize_admin(
            &mut conn,
            &state.device_id,
            InitializeAdminInput {
                username: "admin".into(),
                full_name: "Owner".into(),
                password: "OwnerPassword!123".into(),
                pin: Some("1234".into()),
                factory_name: None,
                outlet_name: None,
            },
        )
        .unwrap();

        let admin_fac = login(
            &mut conn,
            &state.device_id,
            LoginInput {
                username: "admin".into(),
                password: "OwnerPassword!123".into(),
                location_id: factory_id.clone(),
            },
        )
        .unwrap();

        // 1. 7 structural leather categories exist
        let cats = list_categories(&conn, &admin_out.session_token, false).unwrap();
        assert_eq!(cats.len(), 7);
        let jackets_cat = cats.iter().find(|c| c.code == "JKT").unwrap();

        // 2. Add a new Warehouse location without schema changes
        let wh = save_location(
            &mut conn,
            &state.device_id,
            &admin_out.session_token,
            crate::services::location_service::SaveLocationInput {
                location_id: None,
                code: Some("WH-01".into()),
                name: "Lahore Central Warehouse".into(),
                location_type: Some("WAREHOUSE".into()),
                invoice_prefix: Some("WH1".into()),
                address: "Industrial Estate".into(),
                phone: "042-111-000".into(),
                is_active: true,
            },
        )
        .unwrap();
        assert_eq!(wh.location_type, "WAREHOUSE");

        // 3. Create product with 2 SKU variants
        let suggested = suggest_product_code(&conn, &admin_out.session_token, &jackets_cat.id).unwrap();
        assert_eq!(suggested, "JKT-0001");

        let product = save_product(
            &mut conn,
            &state.device_id,
            &admin_out.session_token,
            SaveProductInput {
                product_id: None,
                category_id: jackets_cat.id.clone(),
                name: "Biker Lambskin Jacket".into(),
                description: "Full grain lambskin".into(),
                material: "Lambskin".into(),
                is_active: true,
                variants: vec![
                    VariantInput {
                        id: None,
                        sku: "JKT-0001-M-BLK".into(),
                        size: "M".into(),
                        colour: "Black".into(),
                        cost_price_paisa: Some(1_500_000),
                        retail_price_paisa: 2_500_000,
                        wholesale_price_paisa: 2_000_000,
                        reorder_level: 3,
                        opening_stock_qty: None,
                        is_active: true,
                    },
                    VariantInput {
                        id: None,
                        sku: "JKT-0001-L-BRN".into(),
                        size: "L".into(),
                        colour: "Brown".into(),
                        cost_price_paisa: Some(1_550_000),
                        retail_price_paisa: 2_550_000,
                        wholesale_price_paisa: 2_050_000,
                        reorder_level: 2,
                        opening_stock_qty: None,
                        is_active: true,
                    },
                ],
            },
        )
        .unwrap();
        assert_eq!(product.variants.len(), 2);
        let var_m = product.variants[0].id.clone();
        let var_l = product.variants[1].id.clone();

        // Duplicate SKU rejected
        let dup_sku = save_product(
            &mut conn,
            &state.device_id,
            &admin_out.session_token,
            SaveProductInput {
                product_id: None,
                category_id: jackets_cat.id.clone(),
                name: "Other Jacket".into(),
                description: "".into(),
                material: "".into(),
                is_active: true,
                variants: vec![VariantInput {
                    id: None,
                    sku: "jkt-0001-m-blk".into(),
                    size: "S".into(),
                    colour: "Red".into(),
                    cost_price_paisa: Some(100_000),
                    retail_price_paisa: 200_000,
                    wholesale_price_paisa: 150_000,
                    reorder_level: 0,
                    opening_stock_qty: None,
                    is_active: true,
                }],
            },
        );
        assert!(matches!(dup_sku, Err(AppError::Conflict(_))));

        // 4. Cashier cannot see cost price; search matches SKU, size, colour, category, name
        let roles = list_roles(&conn, &admin_out.session_token).unwrap();
        let cashier_role = roles.iter().find(|r| r.name == "CASHIER").unwrap();
        let inv_role = roles.iter().find(|r| r.name == "INVENTORY_MANAGER").unwrap();

        create_user(
            &mut conn,
            &state.device_id,
            &admin_out.session_token,
            CreateUserInput {
                username: "cashier1".into(),
                full_name: "Cashier One".into(),
                password: "CashierPass!123".into(),
                pin: None,
                role_id: cashier_role.id.clone(),
                default_location_id: outlet_id.clone(),
                location_ids: vec![outlet_id.clone()],
            },
        )
        .unwrap();
        let cashier_sess = login(
            &mut conn,
            &state.device_id,
            LoginInput {
                username: "cashier1".into(),
                password: "CashierPass!123".into(),
                location_id: outlet_id.clone(),
            },
        )
        .unwrap();

        let hits = search_variants(
            &conn,
            &cashier_sess.session_token,
            VariantSearchInput {
                query: "lambskin brown".into(),
                location_id: None,
                include_inactive: None,
                limit: None,
            },
        )
        .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].sku, "JKT-0001-L-BRN");
        assert!(hits[0].cost_price_paisa.is_none());

        let prod_list = list_products(&conn, &admin_out.session_token, ProductListFilter::default()).unwrap();
        assert_eq!(prod_list.total, 1);

        // 5. Opening stock at Factory; non-manager Inventory Manager must supply single-use approval
        create_user(
            &mut conn,
            &state.device_id,
            &admin_out.session_token,
            CreateUserInput {
                username: "inv1".into(),
                full_name: "Factory Keeper".into(),
                password: "KeeperPass!123".into(),
                pin: None,
                role_id: inv_role.id.clone(),
                default_location_id: factory_id.clone(),
                location_ids: vec![factory_id.clone(), outlet_id.clone()],
            },
        )
        .unwrap();
        let inv_fac = login(
            &mut conn,
            &state.device_id,
            LoginInput {
                username: "inv1".into(),
                password: "KeeperPass!123".into(),
                location_id: factory_id.clone(),
            },
        )
        .unwrap();

        let no_appr = create_adjustment(
            &mut conn,
            &state.device_id,
            &inv_fac.session_token,
            CreateAdjustmentInput {
                reason_code: "OPENING_STOCK".into(),
                notes: "Initial factory batch".into(),
                items: vec![AdjustmentItemInput { variant_id: var_m.clone(), qty_delta: 10 }],
                manager_approval_id: None,
            },
        );
        assert!(matches!(no_appr, Err(AppError::ManagerApprovalFailed(_))));

        let mgr_appr = verify_manager_approval(
            &mut conn,
            &state.device_id,
            &inv_fac.session_token,
            ManagerApprovalInput {
                manager_username: "admin".into(),
                manager_secret: "1234".into(),
                action_type: "STOCK_ADJUSTMENT".into(),
                target_entity: "stock_adjustment".into(),
                target_id: "batch-1".into(),
                reason: "Initial stock count".into(),
            },
        )
        .unwrap();

        create_adjustment(
            &mut conn,
            &state.device_id,
            &inv_fac.session_token,
            CreateAdjustmentInput {
                reason_code: "OPENING_STOCK".into(),
                notes: "Initial factory batch".into(),
                items: vec![
                    AdjustmentItemInput { variant_id: var_m.clone(), qty_delta: 10 },
                    AdjustmentItemInput { variant_id: var_l.clone(), qty_delta: 5 },
                ],
                manager_approval_id: Some(mgr_appr.approval_id.clone()),
            },
        )
        .unwrap();

        // Reusing the same approval fails
        let reuse_appr = create_adjustment(
            &mut conn,
            &state.device_id,
            &inv_fac.session_token,
            CreateAdjustmentInput {
                reason_code: "FOUND".into(),
                notes: "Reuse attempt".into(),
                items: vec![AdjustmentItemInput { variant_id: var_m.clone(), qty_delta: 1 }],
                manager_approval_id: Some(mgr_appr.approval_id),
            },
        );
        assert!(matches!(reuse_appr, Err(AppError::ManagerApprovalFailed(_))));

        // Negative stock prevented
        let neg_adj = create_adjustment(
            &mut conn,
            &state.device_id,
            &admin_fac.session_token,
            CreateAdjustmentInput {
                reason_code: "DAMAGE".into(),
                notes: "Too many damaged".into(),
                items: vec![AdjustmentItemInput { variant_id: var_l.clone(), qty_delta: -99 }],
                manager_approval_id: None,
            },
        );
        assert!(matches!(neg_adj, Err(AppError::Validation(_))));

        // 6. Transfer Factory -> Outlet: DRAFT -> APPROVED -> DISPATCHED -> RECEIVED with shortage
        let trf = create_transfer(
            &mut conn,
            &state.device_id,
            &inv_fac.session_token,
            CreateTransferInput {
                from_location_id: factory_id.clone(),
                to_location_id: outlet_id.clone(),
                notes: "Weekly outlet replenishment".into(),
                items: vec![
                    TransferItemInput { variant_id: var_m.clone(), qty: 6 },
                    TransferItemInput { variant_id: var_l.clone(), qty: 4 },
                ],
            },
        )
        .unwrap();
        assert_eq!(trf.summary.status, "DRAFT");

        let trf = approve_transfer(
            &mut conn,
            &state.device_id,
            &admin_fac.session_token,
            TransferNoteInput {
                transfer_id: trf.summary.id.clone(),
                notes: "Approved".into(),
            },
        )
        .unwrap();
        assert_eq!(trf.summary.status, "APPROVED");

        // Dispatching from outlet session fails (wrong location)
        let wrong_loc_dispatch = dispatch_transfer(
            &mut conn,
            &state.device_id,
            &admin_out.session_token,
            DispatchTransferInput {
                transfer_id: trf.summary.id.clone(),
                notes: "".into(),
                items: trf
                    .items
                    .iter()
                    .map(|i| DispatchItemInput {
                        item_id: i.id.clone(),
                        dispatched_qty: i.requested_qty,
                    })
                    .collect(),
            },
        );
        assert!(matches!(wrong_loc_dispatch, Err(AppError::Validation(_))));

        let item_m_id = trf.items.iter().find(|i| i.variant_id == var_m).unwrap().id.clone();
        let item_l_id = trf.items.iter().find(|i| i.variant_id == var_l).unwrap().id.clone();

        let trf = dispatch_transfer(
            &mut conn,
            &state.device_id,
            &inv_fac.session_token,
            DispatchTransferInput {
                transfer_id: trf.summary.id.clone(),
                notes: "Sent via courier".into(),
                items: vec![
                    DispatchItemInput { item_id: item_m_id.clone(), dispatched_qty: 6 },
                    DispatchItemInput { item_id: item_l_id.clone(), dispatched_qty: 3 },
                ],
            },
        )
        .unwrap();
        assert_eq!(trf.summary.status, "DISPATCHED");

        // Outlet now has 9 in-transit, 0 on-hand
        let out_stock = list_stock_levels(
            &conn,
            &admin_out.session_token,
            StockLevelFilter {
                location_id: Some(outlet_id.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(out_stock.total_in_transit, 9);
        assert_eq!(out_stock.total_on_hand, 0);

        // Receive at outlet with 1 missing on var_m (6 dispatched, 5 received)
        let trf = receive_transfer(
            &mut conn,
            &state.device_id,
            &admin_out.session_token,
            ReceiveTransferInput {
                transfer_id: trf.summary.id.clone(),
                notes: "Counted at outlet".into(),
                delivery_comment: None,
                items: vec![
                    ReceiveItemInput {
                        item_id: item_m_id,
                        received_qty: 5,
                        discrepancy_note: "1 jacket missing from carton".into(),
                    },
                    ReceiveItemInput {
                        item_id: item_l_id,
                        received_qty: 3,
                        discrepancy_note: "".into(),
                    },
                ],
                manager_approval_id: None,
            },
        )
        .unwrap();
        assert_eq!(trf.summary.status, "RECEIVED");

        // Outlet has 8 on-hand (5 + 3), 0 in-transit; Factory has 6 on-hand (10-6 + 5-3 = 4 + 2)
        let out_stock = list_stock_levels(
            &conn,
            &admin_out.session_token,
            StockLevelFilter {
                location_id: Some(outlet_id.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(out_stock.total_in_transit, 0);
        assert_eq!(out_stock.total_on_hand, 8);

        let fac_stock = list_stock_levels(
            &conn,
            &admin_fac.session_token,
            StockLevelFilter {
                location_id: Some(factory_id.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(fac_stock.total_on_hand, 6);

        // Low stock alert at outlet: var_m has 5 (reorder 3 -> ok), var_l has 3 (reorder 2 -> ok);
        // at warehouse both are 0 <= reorder (2 and 3) -> 2 low stock items
        assert_eq!(count_low_stock(&conn, &admin_out.session_token, Some(wh.id)).unwrap(), 2);

        // Cancel draft transfer works
        let draft2 = create_transfer(
            &mut conn,
            &state.device_id,
            &inv_fac.session_token,
            CreateTransferInput {
                from_location_id: factory_id,
                to_location_id: outlet_id,
                notes: "Mistake".into(),
                items: vec![TransferItemInput { variant_id: var_m, qty: 1 }],
            },
        )
        .unwrap();
        let cancelled = cancel_transfer(
            &mut conn,
            &state.device_id,
            &inv_fac.session_token,
            CancelTransferInput {
                transfer_id: draft2.summary.id,
                reason: "Created in error".into(),
            },
        )
        .unwrap();
        assert_eq!(cancelled.summary.status, "CANCELLED");

        // Immutable ledger triggers & balance == ledger sum
        assert!(conn.execute("DELETE FROM stock_movements", []).is_err());
        assert!(conn.execute("UPDATE stock_movements SET qty_delta = 999", []).is_err());
        assert!(find_ledger_mismatches(&conn).unwrap().is_empty());
        assert!(verify_inventory_ledger(&conn, &admin_out.session_token)
            .unwrap()
            .mismatches
            .is_empty());
        let _ = get_transfer(&conn, &admin_out.session_token, &cancelled.summary.id).unwrap();
    }
}
