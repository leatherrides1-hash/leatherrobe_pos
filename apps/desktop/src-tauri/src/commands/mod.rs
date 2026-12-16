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
use crate::services::catalog_service::{
    self, CategoryDto, ProductDto, ProductListFilter, ProductListPage, SaveCategoryInput,
    SaveProductInput, VariantSearchInput, VariantSearchResultDto,
};
use crate::services::inventory_service::{
    self, AdjustmentResultDto, CreateAdjustmentInput, LedgerVerificationDto, MovementFilter,
    MovementPage, StockLevelFilter, StockLevelPage,
};
use crate::services::location_service::{self, SaveLocationInput};
use crate::services::cash_service::{
    self, AddMovementInput, CashSessionDto, CashSessionPage, CashSessionSummaryDto,
    CloseSessionInput, OpenSessionInput, SessionListFilter,
};
use crate::services::customer_service::{self, CreateCustomerInput, CustomerDto};
use crate::services::sales_service::{
    self, CheckoutInput, ReceiptDto, ReceiptPrintDto, SaleListFilter, SalePage,
};
use crate::services::settings_service::{self, ReceiptSettingsDto};
use crate::services::transfer_service::{
    self, CancelTransferInput, CreateTransferInput, DispatchTransferInput, ReceiveTransferInput,
    TransferDetailDto, TransferListFilter, TransferNoteInput, TransferPage,
    UpdateTransferDraftInput,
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

#[tauri::command]
pub fn save_location(
    state: State<'_, DbState>,
    session_token: String,
    input: SaveLocationInput,
) -> AppResult<LocationDto> {
    let mut conn = lock_conn(&state)?;
    location_service::save_location(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn list_categories(
    state: State<'_, DbState>,
    session_token: String,
    include_inactive: bool,
) -> AppResult<Vec<CategoryDto>> {
    let conn = lock_conn(&state)?;
    catalog_service::list_categories(&conn, &session_token, include_inactive)
}

#[tauri::command]
pub fn save_category(
    state: State<'_, DbState>,
    session_token: String,
    input: SaveCategoryInput,
) -> AppResult<CategoryDto> {
    let mut conn = lock_conn(&state)?;
    catalog_service::save_category(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn list_products(
    state: State<'_, DbState>,
    session_token: String,
    filter: ProductListFilter,
) -> AppResult<ProductListPage> {
    let conn = lock_conn(&state)?;
    catalog_service::list_products(&conn, &session_token, filter)
}

#[tauri::command]
pub fn get_product(
    state: State<'_, DbState>,
    session_token: String,
    product_id: String,
) -> AppResult<ProductDto> {
    let conn = lock_conn(&state)?;
    catalog_service::get_product(&conn, &session_token, &product_id)
}

#[tauri::command]
pub fn suggest_product_code(
    state: State<'_, DbState>,
    session_token: String,
    category_id: String,
) -> AppResult<String> {
    let conn = lock_conn(&state)?;
    catalog_service::suggest_product_code(&conn, &session_token, &category_id)
}

#[tauri::command]
pub fn search_variants(
    state: State<'_, DbState>,
    session_token: String,
    input: VariantSearchInput,
) -> AppResult<Vec<VariantSearchResultDto>> {
    let conn = lock_conn(&state)?;
    catalog_service::search_variants(&conn, &session_token, input)
}

#[tauri::command]
pub fn save_product(
    state: State<'_, DbState>,
    session_token: String,
    input: SaveProductInput,
) -> AppResult<ProductDto> {
    let mut conn = lock_conn(&state)?;
    catalog_service::save_product(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn list_stock_levels(
    state: State<'_, DbState>,
    session_token: String,
    filter: StockLevelFilter,
) -> AppResult<StockLevelPage> {
    let conn = lock_conn(&state)?;
    inventory_service::list_stock_levels(&conn, &session_token, filter)
}

#[tauri::command]
pub fn count_low_stock(
    state: State<'_, DbState>,
    session_token: String,
    location_id: Option<String>,
) -> AppResult<i64> {
    let conn = lock_conn(&state)?;
    inventory_service::count_low_stock(&conn, &session_token, location_id)
}

#[tauri::command]
pub fn list_movements(
    state: State<'_, DbState>,
    session_token: String,
    filter: MovementFilter,
) -> AppResult<MovementPage> {
    let conn = lock_conn(&state)?;
    inventory_service::list_movements(&conn, &session_token, filter)
}

#[tauri::command]
pub fn create_adjustment(
    state: State<'_, DbState>,
    session_token: String,
    input: CreateAdjustmentInput,
) -> AppResult<AdjustmentResultDto> {
    let mut conn = lock_conn(&state)?;
    inventory_service::create_adjustment(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn verify_inventory_ledger(
    state: State<'_, DbState>,
    session_token: String,
) -> AppResult<LedgerVerificationDto> {
    let conn = lock_conn(&state)?;
    inventory_service::verify_inventory_ledger(&conn, &session_token)
}

#[tauri::command]
pub fn list_transfers(
    state: State<'_, DbState>,
    session_token: String,
    filter: TransferListFilter,
) -> AppResult<TransferPage> {
    let conn = lock_conn(&state)?;
    transfer_service::list_transfers(&conn, &session_token, filter)
}

#[tauri::command]
pub fn get_transfer(
    state: State<'_, DbState>,
    session_token: String,
    transfer_id: String,
) -> AppResult<TransferDetailDto> {
    let conn = lock_conn(&state)?;
    transfer_service::get_transfer(&conn, &session_token, &transfer_id)
}

#[tauri::command]
pub fn create_transfer(
    state: State<'_, DbState>,
    session_token: String,
    input: CreateTransferInput,
) -> AppResult<TransferDetailDto> {
    let mut conn = lock_conn(&state)?;
    transfer_service::create_transfer(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn update_transfer_draft(
    state: State<'_, DbState>,
    session_token: String,
    input: UpdateTransferDraftInput,
) -> AppResult<TransferDetailDto> {
    let mut conn = lock_conn(&state)?;
    transfer_service::update_transfer_draft(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn approve_transfer(
    state: State<'_, DbState>,
    session_token: String,
    input: TransferNoteInput,
) -> AppResult<TransferDetailDto> {
    let mut conn = lock_conn(&state)?;
    transfer_service::approve_transfer(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn dispatch_transfer(
    state: State<'_, DbState>,
    session_token: String,
    input: DispatchTransferInput,
) -> AppResult<TransferDetailDto> {
    let mut conn = lock_conn(&state)?;
    transfer_service::dispatch_transfer(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn receive_transfer(
    state: State<'_, DbState>,
    session_token: String,
    input: ReceiveTransferInput,
) -> AppResult<TransferDetailDto> {
    let mut conn = lock_conn(&state)?;
    transfer_service::receive_transfer(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn cancel_transfer(
    state: State<'_, DbState>,
    session_token: String,
    input: CancelTransferInput,
) -> AppResult<TransferDetailDto> {
    let mut conn = lock_conn(&state)?;
    transfer_service::cancel_transfer(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn search_customers(
    state: State<'_, DbState>,
    session_token: String,
    query: String,
    limit: Option<i64>,
) -> AppResult<Vec<CustomerDto>> {
    let conn = lock_conn(&state)?;
    customer_service::search_customers(&conn, &session_token, &query, limit)
}

#[tauri::command]
pub fn create_customer(
    state: State<'_, DbState>,
    session_token: String,
    input: CreateCustomerInput,
) -> AppResult<CustomerDto> {
    let mut conn = lock_conn(&state)?;
    customer_service::create_customer(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn get_active_cash_session(
    state: State<'_, DbState>,
    session_token: String,
) -> AppResult<Option<CashSessionDto>> {
    let conn = lock_conn(&state)?;
    cash_service::get_active_session(&conn, &session_token)
}

#[tauri::command]
pub fn open_cash_session(
    state: State<'_, DbState>,
    session_token: String,
    input: OpenSessionInput,
) -> AppResult<CashSessionDto> {
    let mut conn = lock_conn(&state)?;
    cash_service::open_session(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn get_cash_session_summary(
    state: State<'_, DbState>,
    session_token: String,
    session_id: String,
) -> AppResult<CashSessionSummaryDto> {
    let conn = lock_conn(&state)?;
    cash_service::get_session_summary(&conn, &session_token, &session_id)
}

#[tauri::command]
pub fn add_drawer_movement(
    state: State<'_, DbState>,
    session_token: String,
    input: AddMovementInput,
) -> AppResult<CashSessionSummaryDto> {
    let mut conn = lock_conn(&state)?;
    cash_service::add_drawer_movement(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn close_cash_session(
    state: State<'_, DbState>,
    session_token: String,
    input: CloseSessionInput,
) -> AppResult<CashSessionSummaryDto> {
    let mut conn = lock_conn(&state)?;
    cash_service::close_session(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn list_cash_sessions(
    state: State<'_, DbState>,
    session_token: String,
    filter: SessionListFilter,
) -> AppResult<CashSessionPage> {
    let conn = lock_conn(&state)?;
    cash_service::list_sessions(&conn, &session_token, filter)
}

#[tauri::command]
pub fn checkout(
    state: State<'_, DbState>,
    session_token: String,
    input: CheckoutInput,
) -> AppResult<ReceiptDto> {
    let mut conn = lock_conn(&state)?;
    sales_service::checkout(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn get_receipt(
    state: State<'_, DbState>,
    session_token: String,
    sale_id: String,
) -> AppResult<ReceiptDto> {
    let conn = lock_conn(&state)?;
    sales_service::get_receipt(&conn, &session_token, &sale_id)
}

#[tauri::command]
pub fn list_sales(
    state: State<'_, DbState>,
    session_token: String,
    filter: SaleListFilter,
) -> AppResult<SalePage> {
    let conn = lock_conn(&state)?;
    sales_service::list_sales(&conn, &session_token, filter)
}

#[tauri::command]
pub fn record_receipt_print(
    state: State<'_, DbState>,
    session_token: String,
    sale_id: String,
) -> AppResult<ReceiptPrintDto> {
    let mut conn = lock_conn(&state)?;
    sales_service::record_receipt_print(&mut conn, &state.device_id, &session_token, &sale_id)
}

#[tauri::command]
pub fn get_receipt_settings(
    state: State<'_, DbState>,
    session_token: String,
) -> AppResult<ReceiptSettingsDto> {
    let conn = lock_conn(&state)?;
    settings_service::get_receipt_settings(&conn, &session_token)
}

#[tauri::command]
pub fn save_receipt_settings(
    state: State<'_, DbState>,
    session_token: String,
    input: ReceiptSettingsDto,
) -> AppResult<ReceiptSettingsDto> {
    let mut conn = lock_conn(&state)?;
    settings_service::save_receipt_settings(&mut conn, &state.device_id, &session_token, input)
}
