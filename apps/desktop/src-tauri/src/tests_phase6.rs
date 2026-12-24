//! Phase 6 integration test: automatic sync_outbox capture, offline retry backoff,
//! live HTTP push/pull against an embedded test server, idempotency, and conflict resolution.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use crate::db;
use crate::services::auth_service::{initialize_admin, InitializeAdminInput};
use crate::services::cash_service::{open_session, OpenSessionInput};
use crate::services::catalog_service::{list_categories, save_product, SaveProductInput, VariantInput};
use crate::services::inventory_service::{
    create_adjustment, AdjustmentItemInput, CreateAdjustmentInput,
};
use crate::services::sales_service::{
    checkout, CheckoutInput, CheckoutLineInput, CheckoutPaymentInput,
};
use crate::services::settings_service::{get_system_settings, save_system_settings};
use crate::services::sync_service::{
    get_sync_status, list_sync_conflicts, list_sync_outbox, resolve_sync_conflict, run_sync_now,
};

#[test]
fn phase6_offline_outbox_push_pull_and_conflicts() {
    let state = db::init_database(None).unwrap();
    let dev = state.device_id.clone();
    let mut conn = state.conn.lock().unwrap();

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

    let cats = list_categories(&conn, &admin.session_token, false).unwrap();
    let belts = cats.iter().find(|c| c.code == "BLT").unwrap();
    let prod = save_product(
        &mut conn,
        &dev,
        &admin.session_token,
        SaveProductInput {
            product_id: None,
            category_id: belts.id.clone(),
            name: "Formal Calfskin Belt".into(),
            description: "".into(),
            material: "Calfskin".into(),
            is_active: true,
            variants: vec![VariantInput {
                id: None,
                sku: "BLT-0001-34-BLK".into(),
                size: "34".into(),
                colour: "Black".into(),
                cost_price_paisa: Some(150_000),
                retail_price_paisa: 300_000,
                wholesale_price_paisa: 240_000,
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
            notes: "Initial belts".into(),
            items: vec![AdjustmentItemInput {
                variant_id: var_id.clone(),
                qty_delta: 5,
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
            opening_float_paisa: 100_000,
        },
    )
    .unwrap();

    // Offline sale automatically writes to sync_outbox via SQLite trigger
    let sale = checkout(
        &mut conn,
        &dev,
        &admin.session_token,
        CheckoutInput {
            client_request_id: "p6-offline-sale-1".into(),
            customer_id: None,
            price_tier: "RETAIL".into(),
            lines: vec![CheckoutLineInput {
                variant_id: var_id,
                qty: 1,
                line_discount_paisa: 0,
            }],
            invoice_discount_paisa: 0,
            payments: vec![CheckoutPaymentInput {
                method: "CASH".into(),
                amount_paisa: 300_000,
                tendered_paisa: Some(300_000),
                reference_no: None,
            }],
            notes: None,
            manager_approval_id: None,
        },
    )
    .unwrap();

    let status_before = get_sync_status(&conn, &admin.session_token).unwrap();
    assert!(status_before.pending_count >= 3);
    assert_eq!(status_before.synced_count, 0);

    let outbox = list_sync_outbox(&conn, &admin.session_token, Some("PENDING".into())).unwrap();
    assert!(outbox.iter().any(|o| o.entity_type == "sale" && o.entity_id == sale.sale_id));

    // Point to an unreachable port -> marks FAILED with retry_count = 1
    let mut sys = get_system_settings(&conn, &admin.session_token).unwrap();
    sys.central_server_url = "http://127.0.0.1:59999".into();
    save_system_settings(&mut conn, &dev, &admin.session_token, sys.clone()).unwrap();

    assert!(run_sync_now(&mut conn, &dev, &admin.session_token, None, None).is_err());
    let status_failed = get_sync_status(&conn, &admin.session_token).unwrap();
    assert!(status_failed.failed_count >= 3);
    assert!(status_failed.last_error.is_some());

    // Reset next_retry_at so we don't wait 15s in unit test, and spin up local HTTP sync responder
    conn.execute("UPDATE sync_outbox SET next_retry_at = NULL", [])
        .unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    sys.central_server_url = format!("http://{addr}");
    save_system_settings(&mut conn, &dev, &admin.session_token, sys).unwrap();

    let handle = thread::spawn(move || {
        // Handle 2 HTTP requests: POST /api/sync/push and GET /api/sync/pull
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 65536];
            let n = stream.read(&mut buf).unwrap();
            let req_text = String::from_utf8_lossy(&buf[..n]);
            let body_json = if req_text.starts_with("POST /api/sync/push") {
                let body_start = req_text.find("\r\n\r\n").map(|i| i + 4).unwrap_or(0);
                let parsed: serde_json::Value =
                    serde_json::from_str(&req_text[body_start..]).unwrap_or_default();
                let event_ids: Vec<String> = parsed["events"]
                    .as_array()
                    .unwrap_or(&vec![])
                    .iter()
                    .filter_map(|e| e["eventId"].as_str().map(str::to_string))
                    .collect();
                serde_json::json!({
                    "ackedEventIds": event_ids,
                    "conflicts": [{
                        "id": "conf-1",
                        "entityType": "product",
                        "entityId": "prod-1",
                        "localPayload": { "name": "Local" },
                        "serverPayload": { "name": "Server" },
                        "createdAt": "2026-12-16T00:00:00Z"
                    }],
                    "serverSeq": 42
                })
            } else {
                serde_json::json!({
                    "events": [{ "eventId": "remote-1" }],
                    "latestSeq": 43
                })
            };
            let payload = body_json.to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                payload.len(),
                payload
            );
            stream.write_all(resp.as_bytes()).unwrap();
        }
    });

    let sync_res = run_sync_now(&mut conn, &dev, &admin.session_token, None, Some(true)).unwrap();
    handle.join().unwrap();
    assert!(sync_res.pushed_count >= 3);
    assert_eq!(sync_res.pulled_count, 1);
    assert_eq!(sync_res.conflicts_detected, 1);
    assert_eq!(sync_res.server_seq, 43);

    let status_after = get_sync_status(&conn, &admin.session_token).unwrap();
    assert_eq!(status_after.pending_count, 0);
    assert_eq!(status_after.failed_count, 0);
    assert_eq!(status_after.open_conflicts_count, 1);
    assert_eq!(status_after.last_server_seq, 43);

    let conflicts = list_sync_conflicts(&conn, &admin.session_token).unwrap();
    assert_eq!(conflicts.len(), 1);
    resolve_sync_conflict(
        &mut conn,
        &dev,
        &admin.session_token,
        "conf-1".into(),
        "RESOLVED_SERVER".into(),
    )
    .unwrap();
    assert_eq!(
        get_sync_status(&conn, &admin.session_token)
            .unwrap()
            .open_conflicts_count,
        0
    );
}
