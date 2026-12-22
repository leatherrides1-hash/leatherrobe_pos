//! Phase 5 integration test: Admin dashboard KPIs, all 10 reports, RBAC on profit reports,
//! system settings, and AES-256-GCM encrypted backup & restore verification.

use crate::db;
use crate::error::AppError;
use crate::services::admin_service::{create_user, list_roles, CreateUserInput};
use crate::services::auth_service::{initialize_admin, login, InitializeAdminInput, LoginInput};
use crate::services::backup_service::{
    create_encrypted_backup, list_backups, restore_encrypted_backup,
};
use crate::services::cash_service::{open_session, OpenSessionInput};
use crate::services::catalog_service::{list_categories, save_product, SaveProductInput, VariantInput};
use crate::services::expense_service::{
    create_expense, list_expense_categories, CreateExpenseInput,
};
use crate::services::inventory_service::{
    create_adjustment, AdjustmentItemInput, CreateAdjustmentInput,
};
use crate::services::report_service::{
    get_admin_dashboard, report_branch_sales, report_cashier_sales, report_expenses,
    report_gross_profit, report_payment_reconciliation, report_period_sales, report_product_sales,
    report_returns_refunds, report_stock_movements, report_stock_valuation, report_transfer_history,
    ReportFilter,
};
use crate::services::returns_service::{
    create_sales_return, get_returnable_sale, CreateSalesReturnInput, RefundPaymentInput,
    ReturnItemInput,
};
use crate::services::sales_service::{
    checkout, CheckoutInput, CheckoutLineInput, CheckoutPaymentInput,
};
use crate::services::settings_service::{get_system_settings, save_system_settings};

#[test]
fn phase5_dashboard_reports_settings_and_encrypted_backup() {
    let state = db::init_database(None).unwrap();
    let dev = state.device_id.clone();
    let mut conn = state.conn.lock().unwrap();

    let outlet_id: String = conn
        .query_row("SELECT id FROM locations WHERE code = 'OUT-01'", [], |r| r.get(0))
        .unwrap();
    let admin = initialize_admin(
        &mut conn,
        &dev,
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

    // Setup product & opening stock
    let cats = list_categories(&conn, &admin.session_token, false).unwrap();
    let bags = cats.iter().find(|c| c.code == "BAG").unwrap();
    let prod = save_product(
        &mut conn,
        &dev,
        &admin.session_token,
        SaveProductInput {
            product_id: None,
            category_id: bags.id.clone(),
            name: "Executive Leather Briefcase".into(),
            description: "".into(),
            material: "Cowhide".into(),
            is_active: true,
            variants: vec![VariantInput {
                id: None,
                sku: "BAG-EXE-BRN".into(),
                size: "Standard".into(),
                colour: "Brown".into(),
                cost_price_paisa: Some(500_000),
                retail_price_paisa: 1_000_000,
                wholesale_price_paisa: 800_000,
                reorder_level: 2,
                opening_stock_qty: None,
                is_active: true,
            }],
        },
    )
    .unwrap();
    let var_id = prod.variants[0].id.clone();

    create_adjustment(
        &mut conn,
        &dev,
        &admin.session_token,
        CreateAdjustmentInput {
            reason_code: "OPENING_STOCK".into(),
            notes: "Initial stock".into(),
            items: vec![AdjustmentItemInput {
                variant_id: var_id.clone(),
                qty_delta: 10,
            }],
            manager_approval_id: None,
        },
    )
    .unwrap();

    open_session(
        &mut conn,
        &dev,
        &admin.session_token,
        OpenSessionInput {
            opening_float_paisa: 200_000,
        },
    )
    .unwrap();

    // Sell 3 units at 1,000,000 each = 3,000,000 (cost 1,500,000)
    let sale = checkout(
        &mut conn,
        &dev,
        &admin.session_token,
        CheckoutInput {
            client_request_id: "p5-sale-001".into(),
            customer_id: None,
            price_tier: "RETAIL".into(),
            lines: vec![CheckoutLineInput {
                variant_id: var_id.clone(),
                qty: 3,
                line_discount_paisa: 0,
            }],
            invoice_discount_paisa: 0,
            payments: vec![
                CheckoutPaymentInput {
                    method: "CASH".into(),
                    amount_paisa: 2_000_000,
                    tendered_paisa: Some(2_000_000),
                    reference_no: None,
                },
                CheckoutPaymentInput {
                    method: "EASYPAISA".into(),
                    amount_paisa: 1_000_000,
                    tendered_paisa: None,
                    reference_no: Some("EP-5511".into()),
                },
            ],
            notes: None,
            manager_approval_id: None,
        },
    )
    .unwrap();

    // Return 1 unit (1,000,000 refund via CASH, restocked -> net revenue 2,000,000, net COGS 1,000,000)
    let ret_sale = get_returnable_sale(&conn, &admin.session_token, &sale.invoice_no).unwrap();
    create_sales_return(
        &mut conn,
        &dev,
        &admin.session_token,
        CreateSalesReturnInput {
            client_request_id: "p5-ret-001".into(),
            original_sale_id: sale.sale_id,
            return_type: "RETURN".into(),
            reason: "Customer changed mind".into(),
            items: vec![ReturnItemInput {
                original_sale_item_id: ret_sale.lines[0].sale_item_id.clone(),
                qty: 1,
                restock_flag: true,
            }],
            refunds: vec![RefundPaymentInput {
                method: "CASH".into(),
                amount_paisa: 1_000_000,
                reference_no: None,
            }],
            exchange_items: vec![],
            exchange_payments: vec![],
            manager_approval_id: None,
        },
    )
    .unwrap();

    // Expense 250,000 via CASH on today's PKT date
    let today_pkt: String = conn
        .query_row("SELECT date('now', '+5 hours')", [], |r| r.get(0))
        .unwrap();
    let exp_cats = list_expense_categories(&conn, &admin.session_token).unwrap();
    create_expense(
        &mut conn,
        &dev,
        &admin.session_token,
        CreateExpenseInput {
            category_id: exp_cats[0].id.clone(),
            payment_method: "CASH".into(),
            amount_paisa: 250_000,
            paid_to: "Supplier".into(),
            reference_no: None,
            description: "Packaging".into(),
            expense_date: today_pkt.clone(),
        },
    )
    .unwrap();

    let filter = ReportFilter {
        from_date: "2020-01-01".into(),
        to_date: "2035-12-31".into(),
        location_id: None,
    };

    // Dashboard
    let dash = get_admin_dashboard(&conn, &admin.session_token, None).unwrap();
    assert_eq!(dash.today_sales_paisa, 3_000_000);
    assert_eq!(dash.month_returns_paisa, 1_000_000);
    assert_eq!(dash.month_expenses_paisa, 250_000);

    // Reports
    let daily = report_period_sales(&conn, &admin.session_token, &filter, false).unwrap();
    assert_eq!(daily.len(), 1);
    assert_eq!(daily[0].net_after_returns_paisa, 2_000_000);

    let monthly = report_period_sales(&conn, &admin.session_token, &filter, true).unwrap();
    assert_eq!(monthly.len(), 1);

    let branches = report_branch_sales(&conn, &admin.session_token, &filter).unwrap();
    let out_branch = branches.iter().find(|b| b.location_code == "OUT-01").unwrap();
    assert_eq!(out_branch.net_sales_paisa, 3_000_000);
    assert_eq!(out_branch.returns_paisa, 1_000_000);

    let products = report_product_sales(&conn, &admin.session_token, &filter).unwrap();
    assert_eq!(products[0].units_sold, 3);

    let cashiers = report_cashier_sales(&conn, &admin.session_token, &filter).unwrap();
    assert_eq!(cashiers[0].net_sales_paisa, 3_000_000);

    let gp = report_gross_profit(&conn, &admin.session_token, &filter).unwrap();
    assert_eq!(gp.net_revenue_paisa, 2_000_000);
    assert_eq!(gp.net_cogs_paisa, 1_000_000);
    assert_eq!(gp.gross_profit_paisa, 1_000_000);
    assert_eq!(gp.expenses_paisa, 250_000);
    assert_eq!(gp.net_operating_profit_paisa, 750_000);

    let exp_rep = report_expenses(&conn, &admin.session_token, &filter).unwrap();
    assert_eq!(exp_rep[0].total_paisa, 250_000);

    let recon = report_payment_reconciliation(&conn, &admin.session_token, &filter).unwrap();
    let cash_row = recon.iter().find(|r| r.method == "CASH").unwrap();
    assert_eq!(cash_row.sales_inflow_paisa, 2_000_000);
    assert_eq!(cash_row.return_outflow_paisa, 1_000_000);
    assert_eq!(cash_row.expense_outflow_paisa, 250_000);
    assert_eq!(cash_row.net_paisa, 750_000);

    let val = report_stock_valuation(&conn, &admin.session_token, Some(outlet_id.clone())).unwrap();
    assert_eq!(val[0].on_hand_qty, 8);
    assert_eq!(val[0].total_cost_paisa, 4_000_000);

    assert_eq!(report_returns_refunds(&conn, &admin.session_token, &filter).unwrap().len(), 1);
    assert!(report_transfer_history(&conn, &admin.session_token, &filter).unwrap().is_empty());
    assert!(!report_stock_movements(&conn, &admin.session_token, &filter).unwrap().is_empty());

    // Inventory manager (lacks reports.profit) cannot access gross profit report
    let roles = list_roles(&conn, &admin.session_token).unwrap();
    let inv_role = roles.iter().find(|r| r.name == "INVENTORY_MANAGER").unwrap();
    create_user(
        &mut conn,
        &dev,
        &admin.session_token,
        CreateUserInput {
            username: "inv1".into(),
            full_name: "Inv".into(),
            password: "InvPassword!123".into(),
            pin: None,
            role_id: inv_role.id.clone(),
            default_location_id: outlet_id.clone(),
            location_ids: vec![outlet_id],
        },
    )
    .unwrap();
    let inv_sess = login(
        &mut conn,
        &dev,
        LoginInput {
            username: "inv1".into(),
            password: "InvPassword!123".into(),
            location_id: admin.location_id.clone(),
        },
    )
    .unwrap();
    assert!(matches!(
        report_gross_profit(&conn, &inv_sess.session_token, &filter),
        Err(AppError::Forbidden(_))
    ));

    // System settings
    let mut sys = get_system_settings(&conn, &admin.session_token).unwrap();
    sys.business_name = "LeatherRobeInds Pvt Ltd".into();
    sys.sync_interval_seconds = 30;
    let saved_sys = save_system_settings(&mut conn, &dev, &admin.session_token, sys).unwrap();
    assert_eq!(saved_sys.business_name, "LeatherRobeInds Pvt Ltd");

    // Encrypted local backup & restore verification
    let backup_dir = std::env::temp_dir().join(format!("lr_p5_bkp_{}", uuid::Uuid::now_v7()));
    let bkp = create_encrypted_backup(
        &mut conn,
        ":memory:",
        &dev,
        &admin.session_token,
        Some(backup_dir.to_string_lossy().to_string()),
        "BackupPass!999".into(),
        "End of day backup".into(),
    )
    .unwrap();
    assert!(bkp.encrypted);
    assert!(bkp.size_bytes > 0);
    assert_eq!(list_backups(&conn, &admin.session_token).unwrap().len(), 1);

    // Wrong passphrase fails
    let wrong_pass = restore_encrypted_backup(
        &mut conn,
        ":memory:",
        &dev,
        &admin.session_token,
        bkp.file_path.clone(),
        "WrongPassphrase!".into(),
        None,
    );
    assert!(matches!(wrong_pass, Err(AppError::Validation(_))));

    // Correct passphrase decrypts and passes SQLite integrity_check
    let ok_restore = restore_encrypted_backup(
        &mut conn,
        ":memory:",
        &dev,
        &admin.session_token,
        bkp.file_path.clone(),
        "BackupPass!999".into(),
        None,
    )
    .unwrap();
    assert!(ok_restore.verified);

    let _ = std::fs::remove_dir_all(&backup_dir);
}
