//! Phase 3 integration test: shifts, checkout, split payments, discounts, idempotency,
//! atomic rollback, immutability, receipts and shift closing — all against a real SQLite DB.

use rusqlite::{params, Connection};

use crate::db;
use crate::error::AppError;
use crate::services::admin_service::{create_user, list_roles, CreateUserInput};
use crate::services::auth_service::{
    initialize_admin, login, verify_manager_approval, InitializeAdminInput, LoginInput,
    ManagerApprovalInput, SessionDto,
};
use crate::services::cash_service::{
    add_drawer_movement, close_session, get_active_session, get_session_summary, list_sessions,
    open_session, AddMovementInput, CloseSessionInput, OpenSessionInput, SessionListFilter,
};
use crate::services::catalog_service::{list_categories, save_product, SaveProductInput, VariantInput};
use crate::services::customer_service::{create_customer, search_customers, CreateCustomerInput};
use crate::services::inventory_service::{
    create_adjustment, find_ledger_mismatches, AdjustmentItemInput, CreateAdjustmentInput,
};
use crate::services::sales_service::{
    checkout, get_receipt, list_sales, record_receipt_print, CheckoutInput, CheckoutLineInput,
    CheckoutPaymentInput, SaleListFilter,
};
use crate::services::settings_service::{
    get_receipt_settings, save_receipt_settings, ReceiptSettingsDto,
};

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn on_hand(conn: &Connection, location_id: &str, variant_id: &str) -> i64 {
    conn.query_row(
        "SELECT COALESCE(SUM(on_hand_qty), 0) FROM inventory_balances WHERE location_id = ?1 AND variant_id = ?2",
        params![location_id, variant_id],
        |r| r.get(0),
    )
    .unwrap()
}

fn line(variant_id: &str, qty: i64, discount: i64) -> CheckoutLineInput {
    CheckoutLineInput {
        variant_id: variant_id.to_string(),
        qty,
        line_discount_paisa: discount,
    }
}

fn cash(amount: i64, tendered: i64) -> CheckoutPaymentInput {
    CheckoutPaymentInput {
        method: "CASH".into(),
        amount_paisa: amount,
        tendered_paisa: Some(tendered),
        reference_no: None,
    }
}

fn digital(method: &str, amount: i64, reference: &str) -> CheckoutPaymentInput {
    CheckoutPaymentInput {
        method: method.into(),
        amount_paisa: amount,
        tendered_paisa: None,
        reference_no: Some(reference.into()),
    }
}

fn sale(
    request_id: &str,
    lines: Vec<CheckoutLineInput>,
    invoice_discount: i64,
    payments: Vec<CheckoutPaymentInput>,
) -> CheckoutInput {
    CheckoutInput {
        client_request_id: request_id.into(),
        customer_id: None,
        price_tier: "RETAIL".into(),
        lines,
        invoice_discount_paisa: invoice_discount,
        payments,
        notes: None,
        manager_approval_id: None,
    }
}

fn approval(
    conn: &mut Connection,
    device: &str,
    token: &str,
    action: &str,
    entity: &str,
) -> String {
    verify_manager_approval(
        conn,
        device,
        token,
        ManagerApprovalInput {
            manager_username: "admin".into(),
            manager_secret: "1234".into(),
            action_type: action.into(),
            target_entity: entity.into(),
            target_id: "pending".into(),
            reason: "Approved in test".into(),
        },
    )
    .unwrap()
    .approval_id
}

fn make_user(
    conn: &mut Connection,
    device: &str,
    admin: &SessionDto,
    username: &str,
    role_name: &str,
    location_id: &str,
) -> SessionDto {
    let roles = list_roles(conn, &admin.session_token).unwrap();
    let role = roles.iter().find(|r| r.name == role_name).unwrap();
    create_user(
        conn,
        device,
        &admin.session_token,
        CreateUserInput {
            username: username.into(),
            full_name: format!("{username} user"),
            password: "UserPassword!123".into(),
            pin: None,
            role_id: role.id.clone(),
            default_location_id: location_id.into(),
            location_ids: vec![location_id.into()],
        },
    )
    .unwrap();
    login(
        conn,
        device,
        LoginInput {
            username: username.into(),
            password: "UserPassword!123".into(),
            location_id: location_id.into(),
        },
    )
    .unwrap()
}

#[test]
fn phase3_pos_checkout_payments_receipts_and_cash_sessions() {
    let state = db::init_database(None).unwrap();
    let dev = state.device_id.clone();
    let mut conn = state.conn.lock().unwrap();

    // ---- Setup: admin, outlet, catalog, opening stock, two cashiers ----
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
    assert_eq!(admin.location_id, outlet_id);

    let cats = list_categories(&conn, &admin.session_token, false).unwrap();
    let jackets = cats.iter().find(|c| c.code == "JKT").unwrap();
    let product = save_product(
        &mut conn,
        &dev,
        &admin.session_token,
        SaveProductInput {
            product_id: None,
            category_id: jackets.id.clone(),
            name: "Classic Jacket".into(),
            description: "".into(),
            material: "Cowhide".into(),
            is_active: true,
            variants: vec![
                VariantInput {
                    id: None,
                    sku: "JKT-0001-M".into(),
                    size: "M".into(),
                    colour: "Black".into(),
                    cost_price_paisa: Some(150_000),
                    retail_price_paisa: 250_000,
                    wholesale_price_paisa: 200_000,
                    reorder_level: 2,
                    opening_stock_qty: None,
                    is_active: true,
                },
                VariantInput {
                    id: None,
                    sku: "JKT-0001-L".into(),
                    size: "L".into(),
                    colour: "Brown".into(),
                    cost_price_paisa: Some(50_000),
                    retail_price_paisa: 100_000,
                    wholesale_price_paisa: 80_000,
                    reorder_level: 1,
                    opening_stock_qty: None,
                    is_active: true,
                },
            ],
        },
    )
    .unwrap();
    let var_a = product.variants[0].id.clone();
    let var_b = product.variants[1].id.clone();

    create_adjustment(
        &mut conn,
        &dev,
        &admin.session_token,
        CreateAdjustmentInput {
            reason_code: "OPENING_STOCK".into(),
            notes: "Outlet opening stock".into(),
            items: vec![
                AdjustmentItemInput { variant_id: var_a.clone(), qty_delta: 10 },
                AdjustmentItemInput { variant_id: var_b.clone(), qty_delta: 5 },
            ],
            manager_approval_id: None,
        },
    )
    .unwrap();

    let cashier = make_user(&mut conn, &dev, &admin, "cash1", "CASHIER", &outlet_id);
    let cashier2 = make_user(&mut conn, &dev, &admin, "cash2", "CASHIER", &outlet_id);
    let ct = cashier.session_token.clone();
    let c2t = cashier2.session_token.clone();

    // ---- No shift yet: selling is refused ----
    let no_shift = checkout(
        &mut conn,
        &dev,
        &ct,
        sale("req-no-shift-01", vec![line(&var_a, 1, 0)], 0, vec![cash(250_000, 250_000)]),
    );
    assert!(matches!(no_shift, Err(AppError::Validation(m)) if m.contains("cash shift")));
    assert!(get_active_session(&conn, &ct).unwrap().is_none());

    // ---- Open shift (only one per location) ----
    let shift = open_session(&mut conn, &dev, &ct, OpenSessionInput { opening_float_paisa: 500_000 }).unwrap();
    assert_eq!(shift.status, "OPEN");
    assert_eq!(shift.session_no, "CSH-OUT1-000001");
    assert!(matches!(
        open_session(&mut conn, &dev, &c2t, OpenSessionInput { opening_float_paisa: 0 }),
        Err(AppError::Validation(_))
    ));
    assert_eq!(get_active_session(&conn, &ct).unwrap().unwrap().id, shift.id);

    // Another cashier cannot sell on someone else's shift.
    let wrong_cashier = checkout(
        &mut conn,
        &dev,
        &c2t,
        sale("req-wrong-cashier", vec![line(&var_a, 1, 0)], 0, vec![cash(250_000, 250_000)]),
    );
    assert!(matches!(wrong_cashier, Err(AppError::Validation(m)) if m.contains("belongs to")));

    // Wholesale tier needs permission.
    let mut wholesale = sale("req-wholesale-01", vec![line(&var_a, 1, 0)], 0, vec![cash(200_000, 200_000)]);
    wholesale.price_tier = "WHOLESALE".into();
    assert!(matches!(
        checkout(&mut conn, &dev, &ct, wholesale),
        Err(AppError::Forbidden(_))
    ));

    // ---- Sale 1: split payment (cash with change + JazzCash) ----
    let s1 = checkout(
        &mut conn,
        &dev,
        &ct,
        sale(
            "req-sale-0001",
            vec![line(&var_a, 2, 0), line(&var_b, 1, 0)],
            0,
            vec![cash(400_000, 500_000), digital("JAZZCASH", 200_000, "JC123456")],
        ),
    )
    .unwrap();
    assert_eq!(s1.invoice_no, "INV-OUT1-000001");
    assert_eq!(s1.total_paisa, 600_000);
    assert_eq!(s1.change_paisa, 100_000);
    assert_eq!(s1.payments.len(), 2);
    assert_eq!(s1.lines.len(), 2);
    assert_eq!(s1.cashier_name, "cash1 user");
    assert_eq!(on_hand(&conn, &outlet_id, &var_a), 8);
    assert_eq!(on_hand(&conn, &outlet_id, &var_b), 4);

    // Retrying the same request returns the same invoice and changes nothing.
    let replay = checkout(
        &mut conn,
        &dev,
        &ct,
        sale(
            "req-sale-0001",
            vec![line(&var_a, 2, 0), line(&var_b, 1, 0)],
            0,
            vec![cash(400_000, 500_000), digital("JAZZCASH", 200_000, "JC123456")],
        ),
    )
    .unwrap();
    assert_eq!(replay.sale_id, s1.sale_id);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM sales"), 1);
    assert_eq!(on_hand(&conn, &outlet_id, &var_a), 8);
    // ...but another user cannot hijack that request id.
    assert!(matches!(
        checkout(
            &mut conn,
            &dev,
            &c2t,
            sale("req-sale-0001", vec![line(&var_a, 1, 0)], 0, vec![cash(250_000, 250_000)]),
        ),
        Err(AppError::Conflict(_) | AppError::Validation(_))
    ));

    // ---- Validation failures leave no trace ----
    let movements_before = count(&conn, "SELECT COUNT(*) FROM stock_movements");
    let mismatch = checkout(
        &mut conn,
        &dev,
        &ct,
        sale("req-mismatch-01", vec![line(&var_a, 1, 0)], 0, vec![cash(100_000, 100_000)]),
    );
    assert!(matches!(mismatch, Err(AppError::Validation(m)) if m.contains("does not") || m.contains("Payments total")));
    let no_ref = checkout(
        &mut conn,
        &dev,
        &ct,
        sale(
            "req-no-ref-0001",
            vec![line(&var_a, 1, 0)],
            0,
            vec![CheckoutPaymentInput {
                method: "EASYPAISA".into(),
                amount_paisa: 250_000,
                tendered_paisa: None,
                reference_no: None,
            }],
        ),
    );
    assert!(matches!(no_ref, Err(AppError::Validation(m)) if m.contains("reference")));
    let overpay_card = checkout(
        &mut conn,
        &dev,
        &ct,
        sale(
            "req-overpay-001",
            vec![line(&var_a, 1, 0)],
            0,
            vec![CheckoutPaymentInput {
                method: "CARD".into(),
                amount_paisa: 250_000,
                tendered_paisa: Some(300_000),
                reference_no: Some("AUTH-1234".into()),
            }],
        ),
    );
    assert!(matches!(overpay_card, Err(AppError::Validation(_))));

    // Insufficient stock on the SECOND line rolls back the whole sale, including the first
    // line's stock movement and the invoice number.
    let oversell = checkout(
        &mut conn,
        &dev,
        &ct,
        sale(
            "req-oversell-01",
            vec![line(&var_a, 1, 0), line(&var_b, 99, 0)],
            0,
            vec![cash(9_999_999, 9_999_999)],
        ),
    );
    assert!(matches!(oversell, Err(AppError::Validation(_))));
    let oversell_stock = checkout(
        &mut conn,
        &dev,
        &ct,
        sale(
            "req-oversell-02",
            vec![line(&var_a, 1, 0), line(&var_b, 99, 0)],
            0,
            vec![cash(250_000 + 99 * 100_000, 250_000 + 99 * 100_000)],
        ),
    );
    assert!(matches!(oversell_stock, Err(AppError::Validation(m)) if m.contains("Insufficient")));
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM sales"), 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM stock_movements"), movements_before);
    assert_eq!(on_hand(&conn, &outlet_id, &var_a), 8);
    assert_eq!(on_hand(&conn, &outlet_id, &var_b), 4);

    // ---- Discount authority (cashier cap is 5%) ----
    let over_cap = || {
        sale(
            "req-discount-01",
            vec![line(&var_a, 1, 25_000)],
            0,
            vec![cash(225_000, 225_000)],
        )
    };
    assert!(matches!(
        checkout(&mut conn, &dev, &ct, over_cap()),
        Err(AppError::ManagerApprovalFailed(_))
    ));
    let appr = approval(&mut conn, &dev, &ct, "POS_DISCOUNT", "sale");
    let mut approved = over_cap();
    approved.manager_approval_id = Some(appr.clone());
    let s2 = checkout(&mut conn, &dev, &ct, approved).unwrap();
    assert_eq!(s2.invoice_no, "INV-OUT1-000002");
    assert_eq!(s2.total_paisa, 225_000);
    assert_eq!(s2.line_discount_paisa, 25_000);
    assert_eq!(on_hand(&conn, &outlet_id, &var_a), 7);
    // An approval authorises exactly one sale.
    let mut reuse = sale(
        "req-discount-02",
        vec![line(&var_a, 1, 25_000)],
        0,
        vec![cash(225_000, 225_000)],
    );
    reuse.manager_approval_id = Some(appr);
    assert!(matches!(
        checkout(&mut conn, &dev, &ct, reuse),
        Err(AppError::ManagerApprovalFailed(_))
    ));

    // ---- Exactly 5% needs no approval; customer attached to the sale ----
    let customer = create_customer(
        &mut conn,
        &dev,
        &ct,
        CreateCustomerInput {
            name: "Bilal Traders".into(),
            phone: "0300-1234567".into(),
            email: None,
            customer_type: "WHOLESALE".into(),
            address: None,
            city: Some("Lahore".into()),
        },
    )
    .unwrap();
    assert_eq!(customer.phone, "03001234567");
    assert_eq!(customer.code, "CUS-OUT1-000001");
    assert!(matches!(
        create_customer(
            &mut conn,
            &dev,
            &ct,
            CreateCustomerInput {
                name: "Someone Else".into(),
                phone: "0300 1234567".into(),
                email: None,
                customer_type: "RETAIL".into(),
                address: None,
                city: None,
            },
        ),
        Err(AppError::Conflict(_))
    ));
    assert_eq!(search_customers(&conn, &ct, "bilal", None).unwrap().len(), 1);
    assert_eq!(search_customers(&conn, &ct, "0300123", None).unwrap().len(), 1);

    let mut s3_input = sale(
        "req-sale-0003",
        vec![line(&var_b, 1, 5_000)],
        0,
        vec![digital("CARD", 95_000, "AUTH-4242")],
    );
    s3_input.customer_id = Some(customer.id.clone());
    let s3 = checkout(&mut conn, &dev, &ct, s3_input).unwrap();
    assert_eq!(s3.invoice_no, "INV-OUT1-000003");
    assert_eq!(s3.customer_name.as_deref(), Some("Bilal Traders"));

    // ---- Invoice-level discount is allocated to lines without losing a paisa ----
    let s4 = checkout(
        &mut conn,
        &dev,
        &ct,
        sale(
            "req-sale-0004",
            vec![line(&var_a, 1, 0), line(&var_b, 1, 0)],
            17_500,
            vec![digital("BANK_TRANSFER", 332_500, "TRX-998877")],
        ),
    )
    .unwrap();
    assert_eq!(s4.invoice_no, "INV-OUT1-000004");
    assert_eq!(s4.total_paisa, 332_500);
    let (alloc_sum, net_sum, cost_sum): (i64, i64, i64) = conn
        .query_row(
            "SELECT SUM(invoice_discount_alloc_paisa), SUM(line_net_paisa), SUM(qty * unit_cost_paisa)
             FROM sale_items WHERE sale_id = ?1",
            params![s4.sale_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(alloc_sum, 17_500);
    assert_eq!(net_sum, 332_500);
    let total_cost: i64 = conn
        .query_row("SELECT total_cost_paisa FROM sales WHERE id = ?1", params![s4.sale_id], |r| r.get(0))
        .unwrap();
    assert_eq!(total_cost, cost_sum);
    assert_eq!(on_hand(&conn, &outlet_id, &var_a), 6);
    assert_eq!(on_hand(&conn, &outlet_id, &var_b), 2);

    // ---- Receipts, reprints and visibility ----
    let r1 = get_receipt(&conn, &ct, &s1.sale_id).unwrap();
    assert_eq!(r1.print_count, 0);
    assert_eq!(r1.payments[0].method_label, "Cash");
    assert_eq!(r1.store_name, "LeatherRobeInds Flagship Outlet");
    let first = record_receipt_print(&mut conn, &dev, &ct, &s1.sale_id).unwrap();
    assert!(!first.is_reprint);
    let second = record_receipt_print(&mut conn, &dev, &ct, &s1.sale_id).unwrap();
    assert!(second.is_reprint);
    assert_eq!(second.print_number, 2);
    assert_eq!(get_receipt(&conn, &ct, &s1.sale_id).unwrap().print_count, 2);
    assert!(matches!(get_receipt(&conn, &c2t, &s1.sale_id), Err(AppError::Forbidden(_))));
    assert_eq!(
        list_sales(&conn, &ct, SaleListFilter::default()).unwrap().total,
        4
    );
    assert_eq!(
        list_sales(&conn, &c2t, SaleListFilter::default()).unwrap().total,
        0
    );
    let by_customer = list_sales(
        &conn,
        &admin.session_token,
        SaleListFilter { search: Some("bilal".into()), ..Default::default() },
    )
    .unwrap();
    assert_eq!(by_customer.total, 1);
    assert_eq!(by_customer.items[0].invoice_no, "INV-OUT1-000003");

    // Receipt settings: cashiers cannot change them, admins can.
    let defaults = get_receipt_settings(&conn, &ct).unwrap();
    assert_eq!(defaults.paper_width_mm, 80);
    let new_settings = ReceiptSettingsDto {
        store_name: "LeatherRobeInds".into(),
        address: "Mall Road, Lahore".into(),
        phone: "042-111-222".into(),
        footer: "Exchange within 7 days with receipt".into(),
        paper_width_mm: 58,
        auto_print: true,
    };
    assert!(matches!(
        save_receipt_settings(&mut conn, &dev, &ct, new_settings.clone()),
        Err(AppError::Forbidden(_))
    ));
    save_receipt_settings(&mut conn, &dev, &admin.session_token, new_settings.clone()).unwrap();
    let r1b = get_receipt(&conn, &ct, &s1.sale_id).unwrap();
    assert_eq!(r1b.store_name, "LeatherRobeInds");
    assert_eq!(r1b.paper_width_mm, 58);

    // ---- Completed sales are immutable at the engine level ----
    assert!(conn.execute("UPDATE sales SET total_paisa = 1", []).is_err());
    assert!(conn.execute("DELETE FROM sales", []).is_err());
    assert!(conn.execute("UPDATE sale_items SET qty = 99", []).is_err());
    assert!(conn.execute("DELETE FROM sale_items", []).is_err());
    assert!(conn.execute("UPDATE sale_payments SET amount_paisa = 1", []).is_err());
    assert!(conn.execute("DELETE FROM sale_payments", []).is_err());

    // ---- Drawer movements ----
    let too_much = add_drawer_movement(
        &mut conn,
        &dev,
        &ct,
        AddMovementInput { movement_type: "PAID_OUT".into(), amount_paisa: 99_999_999, reason: "Too much".into() },
    );
    assert!(matches!(too_much, Err(AppError::Validation(_))));
    add_drawer_movement(
        &mut conn,
        &dev,
        &ct,
        AddMovementInput { movement_type: "PAID_OUT".into(), amount_paisa: 50_000, reason: "Courier fee".into() },
    )
    .unwrap();
    let summary = add_drawer_movement(
        &mut conn,
        &dev,
        &ct,
        AddMovementInput { movement_type: "SAFE_DROP".into(), amount_paisa: 100_000, reason: "Excess cash to safe".into() },
    )
    .unwrap();

    // ---- Shift summary: every figure reconciled by hand ----
    // cash applied: 400_000 (S1) + 225_000 (S2) = 625_000
    // expected = 500_000 float + 625_000 − 50_000 paid out − 100_000 safe drop = 975_000
    assert_eq!(summary.sale_count, 4);
    assert_eq!(summary.gross_paisa, 1_300_000);
    assert_eq!(summary.discount_paisa, 47_500);
    assert_eq!(summary.net_sales_paisa, 1_252_500);
    assert_eq!(summary.cash_sales_paisa, 625_000);
    assert_eq!(summary.paid_out_paisa, 50_000);
    assert_eq!(summary.safe_drop_paisa, 100_000);
    assert_eq!(summary.expected_cash_paisa, 975_000);
    let method = |name: &str| {
        summary
            .payments
            .iter()
            .find(|p| p.method == name)
            .map(|p| p.amount_paisa)
            .unwrap_or(0)
    };
    assert_eq!(method("CASH"), 625_000);
    assert_eq!(method("JAZZCASH"), 200_000);
    assert_eq!(method("CARD"), 95_000);
    assert_eq!(method("BANK_TRANSFER"), 332_500);
    assert_eq!(
        method("CASH") + method("JAZZCASH") + method("CARD") + method("BANK_TRANSFER") + method("EASYPAISA"),
        summary.net_sales_paisa
    );
    assert_eq!(
        get_session_summary(&conn, &ct, &shift.id).unwrap().expected_cash_paisa,
        975_000
    );

    // ---- Closing the shift ----
    // Another cashier cannot close it.
    assert!(matches!(
        close_session(
            &mut conn,
            &dev,
            &c2t,
            CloseSessionInput {
                session_id: shift.id.clone(),
                counted_cash_paisa: 975_000,
                note: "".into(),
                manager_approval_id: None,
            },
        ),
        Err(AppError::Validation(_))
    ));
    // Short by Rs. 50: needs a note...
    assert!(matches!(
        close_session(
            &mut conn,
            &dev,
            &ct,
            CloseSessionInput {
                session_id: shift.id.clone(),
                counted_cash_paisa: 970_000,
                note: "".into(),
                manager_approval_id: None,
            },
        ),
        Err(AppError::Validation(_))
    ));
    // ...and a manager's approval.
    assert!(matches!(
        close_session(
            &mut conn,
            &dev,
            &ct,
            CloseSessionInput {
                session_id: shift.id.clone(),
                counted_cash_paisa: 970_000,
                note: "Short by Rs 50, recounted twice".into(),
                manager_approval_id: None,
            },
        ),
        Err(AppError::ManagerApprovalFailed(_))
    ));
    let close_appr = approval(&mut conn, &dev, &ct, "CASH_VARIANCE", "cash_session");
    let closed = close_session(
        &mut conn,
        &dev,
        &ct,
        CloseSessionInput {
            session_id: shift.id.clone(),
            counted_cash_paisa: 970_000,
            note: "Short by Rs 50, recounted twice".into(),
            manager_approval_id: Some(close_appr),
        },
    )
    .unwrap();
    assert_eq!(closed.session.status, "CLOSED");
    assert_eq!(closed.session.expected_cash_paisa, Some(975_000));
    assert_eq!(closed.session.variance_paisa, Some(-5_000));
    assert!(get_active_session(&conn, &ct).unwrap().is_none());
    assert_eq!(
        list_sessions(&conn, &ct, SessionListFilter { status: Some("CLOSED".into()), ..Default::default() })
            .unwrap()
            .total,
        1
    );

    // A closed shift is frozen, and no sale can be rung without a new one.
    assert!(conn
        .execute("UPDATE cash_sessions SET close_note = 'x' WHERE status = 'CLOSED'", [])
        .is_err());
    assert!(conn.execute("DELETE FROM cash_sessions", []).is_err());
    assert!(matches!(
        checkout(
            &mut conn,
            &dev,
            &ct,
            sale("req-after-close", vec![line(&var_a, 1, 0)], 0, vec![cash(250_000, 250_000)]),
        ),
        Err(AppError::Validation(_))
    ));

    // A balanced shift needs neither note nor approval.
    let shift2 = open_session(&mut conn, &dev, &ct, OpenSessionInput { opening_float_paisa: 100_000 }).unwrap();
    assert_eq!(shift2.session_no, "CSH-OUT1-000002");
    let closed2 = close_session(
        &mut conn,
        &dev,
        &ct,
        CloseSessionInput {
            session_id: shift2.id,
            counted_cash_paisa: 100_000,
            note: "".into(),
            manager_approval_id: None,
        },
    )
    .unwrap();
    assert_eq!(closed2.session.variance_paisa, Some(0));

    // ---- Whole-system invariants ----
    assert!(find_ledger_mismatches(&conn).unwrap().is_empty());
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM audit_logs WHERE action = 'SALE_COMPLETED'"), 4);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM stock_movements WHERE movement_type = 'SALE_OUT'"), 6);
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM sales s WHERE s.total_paisa <>
                (SELECT COALESCE(SUM(p.amount_paisa), 0) FROM sale_payments p WHERE p.sale_id = s.id)"
        ),
        0
    );
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM sales s WHERE s.total_paisa <>
                (SELECT COALESCE(SUM(i.line_net_paisa), 0) FROM sale_items i WHERE i.sale_id = s.id)"
        ),
        0
    );
}
