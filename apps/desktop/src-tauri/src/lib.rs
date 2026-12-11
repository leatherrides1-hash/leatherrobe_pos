pub mod audit;
pub mod auth;
pub mod commands;
pub mod db;
pub mod error;
pub mod ids;
pub mod money;
pub mod services;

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
}
