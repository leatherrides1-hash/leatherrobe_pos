use tauri::State;

use crate::audit::{AuditLogFilter, AuditLogPage};
use crate::db::DbState;
use crate::error::{AppError, AppResult};
use crate::services::admin_service::{
    self, CreateUserInput, PermissionDto, RoleDto, UpdateRolePermissionsInput, UpdateUserInput,
    UserDto,
};
use crate::services::auth_service::{
    self, BootstrapStatusDto, ChangePasswordInput, InitializeAdminInput, LocationDto, LoginInput,
    ManagerApprovalDto, ManagerApprovalInput, SessionDto,
};

fn lock_conn<'a>(state: &'a State<'_, DbState>) -> AppResult<std::sync::MutexGuard<'a, rusqlite::Connection>> {
    state
        .conn
        .lock()
        .map_err(|_| AppError::Internal("Database mutex poisoned".into()))
}

#[tauri::command]
pub fn get_bootstrap_status(state: State<'_, DbState>) -> AppResult<BootstrapStatusDto> {
    let conn = lock_conn(&state)?;
    auth_service::get_bootstrap_status(&conn, &state.device_id)
}

#[tauri::command]
pub fn initialize_admin(
    state: State<'_, DbState>,
    input: InitializeAdminInput,
) -> AppResult<SessionDto> {
    let mut conn = lock_conn(&state)?;
    auth_service::initialize_admin(&mut conn, &state.device_id, input)
}

#[tauri::command]
pub fn login(state: State<'_, DbState>, input: LoginInput) -> AppResult<SessionDto> {
    let mut conn = lock_conn(&state)?;
    auth_service::login(&mut conn, &state.device_id, input)
}

#[tauri::command]
pub fn logout(state: State<'_, DbState>, session_token: String) -> AppResult<()> {
    let mut conn = lock_conn(&state)?;
    auth_service::logout(&mut conn, &state.device_id, &session_token)
}

#[tauri::command]
pub fn get_current_session(
    state: State<'_, DbState>,
    session_token: String,
) -> AppResult<SessionDto> {
    let conn = lock_conn(&state)?;
    auth_service::get_current_session(&conn, &session_token)
}

#[tauri::command]
pub fn change_own_password(
    state: State<'_, DbState>,
    session_token: String,
    input: ChangePasswordInput,
) -> AppResult<()> {
    let mut conn = lock_conn(&state)?;
    auth_service::change_own_password(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn verify_manager_approval(
    state: State<'_, DbState>,
    session_token: String,
    input: ManagerApprovalInput,
) -> AppResult<ManagerApprovalDto> {
    let mut conn = lock_conn(&state)?;
    auth_service::verify_manager_approval(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn list_locations(
    state: State<'_, DbState>,
    session_token: String,
) -> AppResult<Vec<LocationDto>> {
    let conn = lock_conn(&state)?;
    admin_service::list_locations(&conn, &session_token)
}

#[tauri::command]
pub fn list_permissions(
    state: State<'_, DbState>,
    session_token: String,
) -> AppResult<Vec<PermissionDto>> {
    let conn = lock_conn(&state)?;
    admin_service::list_permissions(&conn, &session_token)
}

#[tauri::command]
pub fn list_roles(state: State<'_, DbState>, session_token: String) -> AppResult<Vec<RoleDto>> {
    let conn = lock_conn(&state)?;
    admin_service::list_roles(&conn, &session_token)
}

#[tauri::command]
pub fn update_role_permissions(
    state: State<'_, DbState>,
    session_token: String,
    input: UpdateRolePermissionsInput,
) -> AppResult<RoleDto> {
    let mut conn = lock_conn(&state)?;
    admin_service::update_role_permissions(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn list_users(state: State<'_, DbState>, session_token: String) -> AppResult<Vec<UserDto>> {
    let conn = lock_conn(&state)?;
    admin_service::list_users(&conn, &session_token)
}

#[tauri::command]
pub fn create_user(
    state: State<'_, DbState>,
    session_token: String,
    input: CreateUserInput,
) -> AppResult<UserDto> {
    let mut conn = lock_conn(&state)?;
    admin_service::create_user(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn update_user(
    state: State<'_, DbState>,
    session_token: String,
    input: UpdateUserInput,
) -> AppResult<UserDto> {
    let mut conn = lock_conn(&state)?;
    admin_service::update_user(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn list_audit_logs(
    state: State<'_, DbState>,
    session_token: String,
    filter: AuditLogFilter,
) -> AppResult<AuditLogPage> {
    let conn = lock_conn(&state)?;
    admin_service::list_audit_logs(&conn, &session_token, filter)
}
