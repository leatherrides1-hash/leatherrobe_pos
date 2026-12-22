use crate::db;
use crate::services::auth_service::{
    get_bootstrap_status, initialize_admin, login, InitializeAdminInput, LoginInput,
};
use crate::services::catalog_service::{
    delete_product, list_categories, list_products, save_product, verify_product_for_location,
    ProductListFilter, SaveProductInput, VariantInput, VerifyProductInput,
};
use crate::services::inventory_service::{
    create_adjustment, get_cross_branch_availability, AdjustmentItemInput, CreateAdjustmentInput,
};
use crate::services::location_service::{save_location, SaveLocationInput};
use crate::services::transfer_service::{
    approve_transfer, create_transfer, dispatch_transfer, receive_transfer, CreateTransferInput,
    DispatchItemInput, DispatchTransferInput, ReceiveItemInput, ReceiveTransferInput,
    TransferItemInput, TransferNoteInput,
};

#[test]
fn phase7_branch_catalog_cross_stock_and_delivery_verification() {
    let state = db::init_database(None).expect("in-memory DB init");
    let mut conn = state.conn.lock().unwrap();

    let status = get_bootstrap_status(&conn, &state.device_id).unwrap();
    let factory_id = status
        .locations
        .iter()
        .find(|l| l.location_type == "FACTORY")
        .unwrap()
        .id
        .clone();
    let outlet1_id = status
        .locations
        .iter()
        .find(|l| l.location_type == "OUTLET")
        .unwrap()
        .id
        .clone();

    initialize_admin(
        &mut conn,
        &state.device_id,
        InitializeAdminInput {
            username: "admin".into(),
            full_name: "Admin Owner".into(),
            password: "Password#123".into(),
            pin: None,
            factory_name: None,
            outlet_name: None,
        },
    )
    .unwrap();

    let fac_session = login(
        &mut conn,
        &state.device_id,
        LoginInput {
            username: "admin".into(),
            password: "Password#123".into(),
            location_id: factory_id.clone(),
        },
    )
    .unwrap();

    // Create a second outlet (OUT-02) to test parent_warehouse_id and cross-outlet visibility.
    let outlet2 = save_location(
        &mut conn,
        &state.device_id,
        &fac_session.session_token,
        SaveLocationInput {
            location_id: None,
            code: Some("OUT-02".into()),
            name: "Gulberg Outlet".into(),
            location_type: Some("OUTLET".into()),
            invoice_prefix: Some("O2".into()),
            address: "Lahore".into(),
            phone: "03001112233".into(),
            is_active: true,
        },
    )
    .unwrap();

    let parent_wh: Option<String> = conn
        .query_row(
            "SELECT parent_warehouse_id FROM locations WHERE id = ?1",
            rusqlite::params![outlet2.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(parent_wh.as_deref(), Some(factory_id.as_str()));

    let categories = list_categories(&conn, &fac_session.session_token, false).unwrap();
    let cat_id = categories[0].id.clone();

    // (a) Industry (FACTORY) adds a main product -> Outlet sees it as PENDING and verifies/flags it.
    let ind_product = save_product(
        &mut conn,
        &state.device_id,
        &fac_session.session_token,
        SaveProductInput {
            product_id: None,
            category_id: cat_id.clone(),
            name: "Industry Biker Jacket".into(),
            description: "Main factory jacket".into(),
            material: "Cowhide".into(),
            is_active: true,
            variants: vec![VariantInput {
                id: None,
                sku: "IND-JKT-M-BLK".into(),
                size: "M".into(),
                colour: "Black".into(),
                cost_price_paisa: Some(900_000),
                retail_price_paisa: 1_500_000,
                wholesale_price_paisa: 1_200_000,
                reorder_level: 2,
                opening_stock_qty: None,
                is_active: true,
            }],
        },
    )
    .unwrap();
    assert_eq!(ind_product.origin_location_id.as_deref(), Some(factory_id.as_str()));

    let out1_session = login(
        &mut conn,
        &state.device_id,
        LoginInput {
            username: "admin".into(),
            password: "Password#123".into(),
            location_id: outlet1_id.clone(),
        },
    )
    .unwrap();

    let pending_page = list_products(
        &conn,
        &out1_session.session_token,
        ProductListFilter {
            scope: Some("INDUSTRY_PENDING".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(pending_page.items.len(), 1);
    assert_eq!(pending_page.items[0].verification_status.as_deref(), Some("PENDING"));

    // Outlet verifies the Industry product
    verify_product_for_location(
        &mut conn,
        &state.device_id,
        &out1_session.session_token,
        VerifyProductInput {
            product_id: ind_product.id.clone(),
            status: "VERIFIED".into(),
            comment: "Checked and approved for display".into(),
        },
    )
    .unwrap();

    let verified_page = list_products(
        &conn,
        &out1_session.session_token,
        ProductListFilter {
            scope: Some("VERIFIED".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(verified_page.items.len(), 1);
    assert_eq!(verified_page.items[0].verification_status.as_deref(), Some("VERIFIED"));

    // (b) Outlet creates its own product -> appears in OWN scope
    let own_product = save_product(
        &mut conn,
        &state.device_id,
        &out1_session.session_token,
        SaveProductInput {
            product_id: None,
            category_id: cat_id,
            name: "Outlet Custom Belt".into(),
            description: "Local outlet item".into(),
            material: "Buffalo".into(),
            is_active: true,
            variants: vec![VariantInput {
                id: None,
                sku: "OUT1-BLT-34-BRN".into(),
                size: "34".into(),
                colour: "Brown".into(),
                cost_price_paisa: Some(150_000),
                retail_price_paisa: 300_000,
                wholesale_price_paisa: 240_000,
                reorder_level: 3,
                opening_stock_qty: Some(4),
                is_active: true,
            }],
        },
    )
    .unwrap();
    assert_eq!(own_product.origin_location_id.as_deref(), Some(outlet1_id.as_str()));
    assert_eq!(own_product.variants[0].total_on_hand, 4);

    let own_page = list_products(
        &conn,
        &out1_session.session_token,
        ProductListFilter {
            scope: Some("OWN".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(own_page.items.len(), 1);
    assert_eq!(own_page.items[0].name, "Outlet Custom Belt");

    // (c) Cross-branch availability: stock IND-JKT-M-BLK at Factory (5) and OUT-02 (3), 0 at OUT-01.
    let ind_var_id = ind_product.variants[0].id.clone();
    create_adjustment(
        &mut conn,
        &state.device_id,
        &fac_session.session_token,
        CreateAdjustmentInput {
            reason_code: "OPENING_STOCK".into(),
            notes: "Opening factory stock".into(),
            items: vec![AdjustmentItemInput {
                variant_id: ind_var_id.clone(),
                qty_delta: 5,
            }],
            manager_approval_id: None,
        },
    )
    .unwrap();

    let out2_session = login(
        &mut conn,
        &state.device_id,
        LoginInput {
            username: "admin".into(),
            password: "Password#123".into(),
            location_id: outlet2.id.clone(),
        },
    )
    .unwrap();
    create_adjustment(
        &mut conn,
        &state.device_id,
        &out2_session.session_token,
        CreateAdjustmentInput {
            reason_code: "OPENING_STOCK".into(),
            notes: "Opening OUT-02 stock".into(),
            items: vec![AdjustmentItemInput {
                variant_id: ind_var_id.clone(),
                qty_delta: 3,
            }],
            manager_approval_id: None,
        },
    )
    .unwrap();

    // OUT-01 checks where out-of-stock products are available
    let cross = get_cross_branch_availability(
        &conn,
        &out1_session.session_token,
        Some("IND-JKT".into()),
        true,
        Some(50),
    )
    .unwrap();
    assert_eq!(cross.len(), 1);
    assert_eq!(cross[0].current_location_on_hand, 0);
    assert_eq!(cross[0].total_network_on_hand, 8);
    assert!(cross[0]
        .locations
        .iter()
        .any(|c| c.location_id == factory_id && c.on_hand_qty == 5));
    assert!(cross[0]
        .locations
        .iter()
        .any(|c| c.location_id == outlet2.id && c.on_hand_qty == 3));

    // (d) Factory dispatches 2 units to OUT-01; OUT-01 marks 0 available with delivery_comment.
    let trf = create_transfer(
        &mut conn,
        &state.device_id,
        &fac_session.session_token,
        CreateTransferInput {
            from_location_id: factory_id,
            to_location_id: outlet1_id,
            notes: "Delivery for Outlet 1".into(),
            items: vec![TransferItemInput {
                variant_id: ind_var_id,
                qty: 2,
            }],
        },
    )
    .unwrap();
    let trf_id = trf.summary.id.clone();
    let trf_item_id = trf.items[0].id.clone();

    approve_transfer(
        &mut conn,
        &state.device_id,
        &fac_session.session_token,
        TransferNoteInput {
            transfer_id: trf_id.clone(),
            notes: "Approved".into(),
        },
    )
    .unwrap();

    dispatch_transfer(
        &mut conn,
        &state.device_id,
        &fac_session.session_token,
        DispatchTransferInput {
            transfer_id: trf_id.clone(),
            notes: "Dispatched".into(),
            items: vec![DispatchItemInput {
                item_id: trf_item_id.clone(),
                dispatched_qty: 2,
            }],
        },
    )
    .unwrap();

    let received = receive_transfer(
        &mut conn,
        &state.device_id,
        &out1_session.session_token,
        ReceiveTransferInput {
            transfer_id: trf_id,
            notes: "Delivery checked at outlet".into(),
            delivery_comment: Some("Box arrived without jacket inside".into()),
            items: vec![ReceiveItemInput {
                item_id: trf_item_id,
                received_qty: 0,
                discrepancy_note: "Not available in delivery parcel".into(),
            }],
            manager_approval_id: None,
        },
    )
    .unwrap();
    assert_eq!(received.summary.status, "RECEIVED");
    assert_eq!(
        received.summary.delivery_comment,
        "Box arrived without jacket inside"
    );
    assert_eq!(received.summary.total_received, 0);

    // (e) Delete product: product with history is rejected, unused product is deleted cleanly.
    assert!(delete_product(&mut conn, &state.device_id, &fac_session.session_token, &ind_product.id).is_err());
    let temp_prod = save_product(
        &mut conn,
        &state.device_id,
        &out1_session.session_token,
        SaveProductInput {
            product_id: None,
            category_id: categories[0].id.clone(),
            name: "Temp Unused Item".into(),
            description: "".into(),
            material: "".into(),
            is_active: true,
            variants: vec![VariantInput {
                id: None,
                sku: "TMP-001".into(),
                size: "S".into(),
                colour: "Tan".into(),
                cost_price_paisa: Some(10_000),
                retail_price_paisa: 20_000,
                wholesale_price_paisa: 15_000,
                reorder_level: 1,
                opening_stock_qty: None,
                is_active: true,
            }],
        },
    )
    .unwrap();
    delete_product(&mut conn, &state.device_id, &out1_session.session_token, &temp_prod.id).unwrap();
}
