//! Phase 4 integration test: employees, factory production intake, customer management,
//! sales returns & exchanges, expenses, bank/digital payment ledger, and cash reconciliation.

use rusqlite::params;

use crate::db;
use crate::error::AppError;
use crate::services::admin_service::{create_user, list_roles, CreateUserInput};
use crate::services::auth_service::{
    initialize_admin, login, verify_manager_approval, InitializeAdminInput, LoginInput,
    ManagerApprovalInput,
};
use crate::services::cash_service::{get_session_summary, open_session, OpenSessionInput};
use crate::services::catalog_service::{list_categories, save_product, SaveProductInput, VariantInput};
use crate::services::customer_service::{
    create_customer, get_customer_history, list_customers, update_customer, CreateCustomerInput,
    UpdateCustomerInput,
};
use crate::services::employee_service::{list_employees, save_employee, SaveEmployeeInput};
use crate::services::expense_service::{
    create_expense, list_bank_digital_accounts, list_digital_ledger, list_expense_categories,
    list_expenses, save_bank_digital_account, CreateExpenseInput, SaveBankDigitalAccountInput,
};
use crate::services::inventory_service::{
    create_adjustment, find_ledger_mismatches, AdjustmentItemInput, CreateAdjustmentInput,
};
use crate::services::production_service::{
    list_production_batches, record_production, ProductionItemInput, RecordProductionInput,
};
use crate::services::returns_service::{
    create_sales_return, get_returnable_sale, list_sales_returns, CreateSalesReturnInput,
    ExchangeItemInput, RefundPaymentInput, ReturnItemInput,
};
use crate::services::sales_service::{
    checkout, CheckoutInput, CheckoutLineInput, CheckoutPaymentInput,
};

#[test]
fn phase4_production_employees_customers_returns_expenses_and_digital() {
    let state = db::init_database(None).unwrap();
    let dev = state.device_id.clone();
    let mut conn = state.conn.lock().unwrap();

    let factory_id: String = conn
        .query_row("SELECT id FROM locations WHERE code = 'FAC-01'", [], |r| r.get(0))
        .unwrap();
    let outlet_id: String = conn
        .query_row("SELECT id FROM locations WHERE code = 'OUT-01'", [], |r| r.get(0))
        .unwrap();

    let admin_out = initialize_admin(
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
    let admin_fac = login(
        &mut conn,
        &dev,
        LoginInput {
            username: "admin".into(),
            password: "OwnerPassword!123".into(),
            location_id: factory_id.clone(),
        },
    )
    .unwrap();

    // 1. Employees
    let worker = save_employee(
        &mut conn,
        &dev,
        &admin_fac.session_token,
        SaveEmployeeInput {
            employee_id: None,
            full_name: "Ustad Rashid".into(),
            phone: "0301-9988776".into(),
            cnic_last4: Some("4521".into()),
            designation: "Master Jacket Maker".into(),
            location_id: factory_id.clone(),
            user_id: None,
            hire_date: "2024-01-15".into(),
            base_salary_paisa: 6_500_000,
            is_active: true,
        },
    )
    .unwrap();
    assert_eq!(worker.employee_code, "EMP-FAC1-000001");
    assert_eq!(
        list_employees(&conn, &admin_fac.session_token, Some(factory_id.clone()), None, false)
            .unwrap()
            .len(),
        1
    );

    // 2. Product + Factory Production Intake
    let cats = list_categories(&conn, &admin_fac.session_token, false).unwrap();
    let jkt = cats.iter().find(|c| c.code == "JKT").unwrap();
    let prod = save_product(
        &mut conn,
        &dev,
        &admin_fac.session_token,
        SaveProductInput {
            product_id: None,
            category_id: jkt.id.clone(),
            name: "Artisan Cowhide Jacket".into(),
            description: "".into(),
            material: "Cowhide".into(),
            is_active: true,
            variants: vec![
                VariantInput {
                    id: None,
                    sku: "JKT-ART-M".into(),
                    size: "M".into(),
                    colour: "Black".into(),
                    cost_price_paisa: Some(1_000_000),
                    retail_price_paisa: 2_000_000,
                    wholesale_price_paisa: 1_600_000,
                    reorder_level: 2,
                    opening_stock_qty: None,
                    is_active: true,
                },
                VariantInput {
                    id: None,
                    sku: "JKT-ART-L".into(),
                    size: "L".into(),
                    colour: "Brown".into(),
                    cost_price_paisa: Some(1_200_000),
                    retail_price_paisa: 2_500_000,
                    wholesale_price_paisa: 2_000_000,
                    reorder_level: 2,
                    opening_stock_qty: None,
                    is_active: true,
                },
            ],
        },
    )
    .unwrap();
    let var_m = prod.variants[0].id.clone();
    let var_l = prod.variants[1].id.clone();

    // Recording production while signed in at OUTLET is rejected
    let wrong_loc = record_production(
        &mut conn,
        &dev,
        &admin_out.session_token,
        RecordProductionInput {
            worker_employee_id: Some(worker.id.clone()),
            notes: "Should fail at outlet".into(),
            items: vec![ProductionItemInput {
                variant_id: var_m.clone(),
                qty: 5,
                unit_cost_paisa: None,
            }],
        },
    );
    assert!(matches!(wrong_loc, Err(AppError::Validation(_))));

    let batch = record_production(
        &mut conn,
        &dev,
        &admin_fac.session_token,
        RecordProductionInput {
            worker_employee_id: Some(worker.id),
            notes: "Morning stitching batch".into(),
            items: vec![
                ProductionItemInput {
                    variant_id: var_m.clone(),
                    qty: 8,
                    unit_cost_paisa: None,
                },
                ProductionItemInput {
                    variant_id: var_l.clone(),
                    qty: 4,
                    unit_cost_paisa: Some(1_150_000),
                },
            ],
        },
    )
    .unwrap();
    assert_eq!(batch.summary.batch_no, "PRD-FAC1-000001");
    assert_eq!(batch.summary.total_units, 12);
    assert_eq!(
        list_production_batches(&conn, &admin_fac.session_token, None, None)
            .unwrap()
            .total,
        1
    );
    assert!(conn.execute("DELETE FROM production_batches", []).is_err());

    // 3. Stock outlet, create customer, make a sale, then test Return & Exchange
    create_adjustment(
        &mut conn,
        &dev,
        &admin_out.session_token,
        CreateAdjustmentInput {
            reason_code: "OPENING_STOCK".into(),
            notes: "Outlet stock".into(),
            items: vec![
                AdjustmentItemInput { variant_id: var_m.clone(), qty_delta: 5 },
                AdjustmentItemInput { variant_id: var_l.clone(), qty_delta: 5 },
            ],
            manager_approval_id: None,
        },
    )
    .unwrap();

    let cust = create_customer(
        &mut conn,
        &dev,
        &admin_out.session_token,
        CreateCustomerInput {
            name: "Zainab Malik".into(),
            phone: "0321-5551234".into(),
            email: None,
            customer_type: "RETAIL".into(),
            address: Some("Gulberg".into()),
            city: Some("Lahore".into()),
        },
    )
    .unwrap();
    let updated_cust = update_customer(
        &mut conn,
        &dev,
        &admin_out.session_token,
        UpdateCustomerInput {
            customer_id: cust.id.clone(),
            name: "Zainab Malik".into(),
            phone: "03215551234".into(),
            email: Some("zainab@example.com".into()),
            customer_type: "RETAIL".into(),
            address: Some("Gulberg III".into()),
            city: Some("Lahore".into()),
            notes: Some("VIP".into()),
            is_active: true,
        },
    )
    .unwrap();
    assert_eq!(updated_cust.address, "Gulberg III");
    assert_eq!(
        list_customers(&conn, &admin_out.session_token, None, None, false, None, None)
            .unwrap()
            .total,
        1
    );

    let roles = list_roles(&conn, &admin_out.session_token).unwrap();
    let cashier_role = roles.iter().find(|r| r.name == "CASHIER").unwrap();
    create_user(
        &mut conn,
        &dev,
        &admin_out.session_token,
        CreateUserInput {
            username: "cashier1".into(),
            full_name: "Cashier".into(),
            password: "CashierPass!123".into(),
            pin: None,
            role_id: cashier_role.id.clone(),
            default_location_id: outlet_id.clone(),
            location_ids: vec![outlet_id.clone()],
        },
    )
    .unwrap();
    let cashier = login(
        &mut conn,
        &dev,
        LoginInput {
            username: "cashier1".into(),
            password: "CashierPass!123".into(),
            location_id: outlet_id.clone(),
        },
    )
    .unwrap();

    let shift = open_session(&mut conn, &dev, &cashier.session_token, OpenSessionInput { opening_float_paisa: 500_000 }).unwrap();
    let sale = checkout(
        &mut conn,
        &dev,
        &cashier.session_token,
        CheckoutInput {
            client_request_id: "sale-ret-test-01".into(),
            customer_id: Some(cust.id.clone()),
            price_tier: "RETAIL".into(),
            lines: vec![CheckoutLineInput {
                variant_id: var_m.clone(),
                qty: 2,
                line_discount_paisa: 0,
            }],
            invoice_discount_paisa: 0,
            payments: vec![
                CheckoutPaymentInput {
                    method: "CASH".into(),
                    amount_paisa: 2_500_000,
                    tendered_paisa: Some(2_500_000),
                    reference_no: None,
                },
                CheckoutPaymentInput {
                    method: "JAZZCASH".into(),
                    amount_paisa: 1_500_000,
                    tendered_paisa: None,
                    reference_no: Some("JC-9001".into()),
                },
            ],
            notes: None,
            manager_approval_id: None,
        },
    )
    .unwrap();
    assert_eq!(sale.total_paisa, 4_000_000);
    assert_eq!(get_customer_history(&conn, &admin_out.session_token, &cust.id).unwrap().visit_count, 1);

    // Return 1 unit of var_m (needs manager approval)
    let returnable = get_returnable_sale(&conn, &admin_out.session_token, &sale.invoice_no).unwrap();
    let orig_item_id = returnable.lines[0].sale_item_id.clone();

    let ret = create_sales_return(
        &mut conn,
        &dev,
        &admin_out.session_token,
        CreateSalesReturnInput {
            client_request_id: "ret-req-0001".into(),
            original_sale_id: sale.sale_id.clone(),
            return_type: "RETURN".into(),
            reason: "Size too tight".into(),
            items: vec![ReturnItemInput {
                original_sale_item_id: orig_item_id.clone(),
                qty: 1,
                restock_flag: true,
            }],
            refunds: vec![RefundPaymentInput {
                method: "CASH".into(),
                amount_paisa: 2_000_000,
                reference_no: None,
            }],
            exchange_items: vec![],
            exchange_payments: vec![],
            manager_approval_id: None,
        },
    )
    .unwrap();
    assert_eq!(ret.return_no, "RET-OUT1-000001");
    assert_eq!(ret.refund_total_paisa, 2_000_000);

    // Idempotent replay returns same return
    let replay = create_sales_return(
        &mut conn,
        &dev,
        &admin_out.session_token,
        CreateSalesReturnInput {
            client_request_id: "ret-req-0001".into(),
            original_sale_id: sale.sale_id.clone(),
            return_type: "RETURN".into(),
            reason: "Size too tight".into(),
            items: vec![ReturnItemInput {
                original_sale_item_id: orig_item_id.clone(),
                qty: 1,
                restock_flag: true,
            }],
            refunds: vec![RefundPaymentInput {
                method: "CASH".into(),
                amount_paisa: 2_000_000,
                reference_no: None,
            }],
            exchange_items: vec![],
            exchange_payments: vec![],
            manager_approval_id: None,
        },
    )
    .unwrap();
    assert_eq!(replay.id, ret.id);

    // Cannot return 2 more when only 1 remains
    let over_ret = create_sales_return(
        &mut conn,
        &dev,
        &admin_out.session_token,
        CreateSalesReturnInput {
            client_request_id: "ret-req-0002".into(),
            original_sale_id: sale.sale_id.clone(),
            return_type: "RETURN".into(),
            reason: "Over return".into(),
            items: vec![ReturnItemInput {
                original_sale_item_id: orig_item_id.clone(),
                qty: 2,
                restock_flag: true,
            }],
            refunds: vec![RefundPaymentInput {
                method: "CASH".into(),
                amount_paisa: 4_000_000,
                reference_no: None,
            }],
            exchange_items: vec![],
            exchange_payments: vec![],
            manager_approval_id: None,
        },
    );
    assert!(matches!(over_ret, Err(AppError::Validation(_))));

    // Exchange remaining 1 unit of var_m (2,000,000) for 1 unit of var_l (2,500,000) -> pay 500,000 diff via Card
    let ex_ret = create_sales_return(
        &mut conn,
        &dev,
        &admin_out.session_token,
        CreateSalesReturnInput {
            client_request_id: "ret-req-0003".into(),
            original_sale_id: sale.sale_id.clone(),
            return_type: "EXCHANGE".into(),
            reason: "Upgrade to size L".into(),
            items: vec![ReturnItemInput {
                original_sale_item_id: orig_item_id,
                qty: 1,
                restock_flag: true,
            }],
            refunds: vec![],
            exchange_items: vec![ExchangeItemInput {
                variant_id: var_l.clone(),
                qty: 1,
            }],
            exchange_payments: vec![RefundPaymentInput {
                method: "CARD".into(),
                amount_paisa: 500_000,
                reference_no: Some("POS-7788".into()),
            }],
            manager_approval_id: None,
        },
    )
    .unwrap();
    assert_eq!(ex_ret.return_type, "EXCHANGE");
    assert!(ex_ret.exchange_invoice_no.is_some());
    assert_eq!(list_sales_returns(&conn, &admin_out.session_token, None, None).unwrap().total, 2);

    // 4. Expenses & Bank/Digital Accounts + Ledger
    let exp_cats = list_expense_categories(&conn, &admin_out.session_token).unwrap();
    assert!(exp_cats.len() >= 8);
    let freight_cat = exp_cats.iter().find(|c| c.name.contains("Freight")).unwrap();

    create_expense(
        &mut conn,
        &dev,
        &admin_out.session_token,
        CreateExpenseInput {
            category_id: freight_cat.id.clone(),
            payment_method: "CASH".into(),
            amount_paisa: 100_000,
            paid_to: "TCS Courier".into(),
            reference_no: None,
            description: "Carton delivery".into(),
            expense_date: "2026-12-16".into(),
        },
    )
    .unwrap();
    create_expense(
        &mut conn,
        &dev,
        &admin_out.session_token,
        CreateExpenseInput {
            category_id: freight_cat.id.clone(),
            payment_method: "JAZZCASH".into(),
            amount_paisa: 250_000,
            paid_to: "Daewoo Cargo".into(),
            reference_no: Some("JC-EXP-01".into()),
            description: "Factory parcel".into(),
            expense_date: "2026-12-16".into(),
        },
    )
    .unwrap();
    assert_eq!(
        list_expenses(&conn, &admin_out.session_token, None, None, None, None)
            .unwrap()
            .total_amount_paisa,
        350_000
    );

    // Cash session expected cash = 500,000 float + 2,500,000 sale - 2,000,000 cash refund - 100,000 cash expense = 900,000
    let shift_sum = get_session_summary(&conn, &admin_out.session_token, &shift.id).unwrap();
    assert_eq!(shift_sum.cash_refunds_paisa, 2_000_000);
    assert_eq!(shift_sum.cash_expenses_paisa, 100_000);
    assert_eq!(shift_sum.expected_cash_paisa, 900_000);

    // Digital accounts & ledger
    save_bank_digital_account(
        &mut conn,
        &dev,
        &admin_out.session_token,
        SaveBankDigitalAccountInput {
            account_id: None,
            location_id: Some(outlet_id.clone()),
            account_type: "JAZZCASH".into(),
            account_name: "Outlet JazzCash Till".into(),
            account_number: "0300-0000111".into(),
            is_active: true,
        },
    )
    .unwrap();
    assert_eq!(list_bank_digital_accounts(&conn, &admin_out.session_token).unwrap().len(), 1);

    let ledger = list_digital_ledger(&conn, &admin_out.session_token, None).unwrap();
    let jc = ledger.summaries.iter().find(|s| s.method == "JAZZCASH").unwrap();
    assert_eq!(jc.inflows_paisa, 1_500_000);
    assert_eq!(jc.outflows_paisa, 250_000);
    assert_eq!(jc.net_paisa, 1_250_000);

    // Manager approval verification still required for cashier on pos.return
    let appr = verify_manager_approval(
        &mut conn,
        &dev,
        &cashier.session_token,
        ManagerApprovalInput {
            manager_username: "admin".into(),
            manager_secret: "1234".into(),
            action_type: "POS_RETURN".into(),
            target_entity: "sales_return".into(),
            target_id: "check".into(),
            reason: "Test".into(),
        },
    );
    assert!(appr.is_ok());

    // Ledger integrity across all Phase 2 + 3 + 4 movements
    assert!(find_ledger_mismatches(&conn).unwrap().is_empty());
    let _ = params![var_m];
}
