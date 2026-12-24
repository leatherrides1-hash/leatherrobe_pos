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
    SaveProductInput, VariantSearchInput, VariantSearchResultDto, VerifyProductInput,
};
use crate::services::inventory_service::{
    self, AdjustmentResultDto, CreateAdjustmentInput, CrossBranchSkuDto, LedgerVerificationDto,
    MovementFilter, MovementPage, StockLevelFilter, StockLevelPage,
};
use crate::services::location_service::{self, SaveLocationInput};
use crate::services::cash_service::{
    self, AddMovementInput, CashSessionDto, CashSessionPage, CashSessionSummaryDto,
    CloseSessionInput, OpenSessionInput, SessionListFilter,
};
use crate::services::customer_service::{
    self, CreateCustomerInput, CustomerDto, CustomerHistoryDto, CustomerListPage,
    UpdateCustomerInput,
};
use crate::services::employee_service::{self, EmployeeDto, SaveEmployeeInput};
use crate::services::expense_service::{
    self, BankDigitalAccountDto, CreateExpenseInput, DigitalLedgerResponse, ExpenseCategoryDto,
    ExpenseDto, ExpensePage, SaveBankDigitalAccountInput,
};
use crate::services::production_service::{
    self, ProductionBatchDetailDto, ProductionBatchPage, RecordProductionInput,
};
use crate::services::returns_service::{
    self, CreateSalesReturnInput, ReturnableSaleDto, SalesReturnPage, SalesReturnSummaryDto,
};
use crate::services::sales_service::{
    self, CheckoutInput, ReceiptDto, ReceiptPrintDto, SaleListFilter, SalePage,
};
use crate::services::backup_service::{self, BackupRecordDto, RestoreResultDto};
use crate::services::report_service::{
    self, AdminDashboardDto, BranchSalesRow, CashierSalesRow, ExpenseCategorySummaryRow,
    GrossProfitReportDto, MovementReportRow, PaymentReconciliationRow, PeriodSalesRow,
    ProductSalesRow, ReportFilter, ReturnRefundReportRow, StockValuationRow, TransferReportRow,
};
use crate::services::settings_service::{self, ReceiptSettingsDto, SystemSettingsDto};
use crate::services::sync_service::{
    self, HubStockResponseDto, SyncConflictDto, SyncOutboxItemDto, SyncRunResultDto,
    SyncStatusDto,
};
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
pub fn verify_product_for_location(
    state: State<'_, DbState>,
    session_token: String,
    input: VerifyProductInput,
) -> AppResult<()> {
    let mut conn = lock_conn(&state)?;
    catalog_service::verify_product_for_location(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn delete_product(
    state: State<'_, DbState>,
    session_token: String,
    product_id: String,
) -> AppResult<()> {
    let mut conn = lock_conn(&state)?;
    catalog_service::delete_product(&mut conn, &state.device_id, &session_token, &product_id)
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
pub fn get_cross_branch_availability(
    state: State<'_, DbState>,
    session_token: String,
    search: Option<String>,
    only_out_of_stock_here: bool,
    limit: Option<i64>,
) -> AppResult<Vec<CrossBranchSkuDto>> {
    let conn = lock_conn(&state)?;
    inventory_service::get_cross_branch_availability(
        &conn,
        &session_token,
        search,
        only_out_of_stock_here,
        limit,
    )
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

#[tauri::command]
pub fn list_customers(
    state: State<'_, DbState>,
    session_token: String,
    search: Option<String>,
    customer_type: Option<String>,
    include_inactive: bool,
    limit: Option<i64>,
    offset: Option<i64>,
) -> AppResult<CustomerListPage> {
    let conn = lock_conn(&state)?;
    customer_service::list_customers(
        &conn,
        &session_token,
        search,
        customer_type,
        include_inactive,
        limit,
        offset,
    )
}

#[tauri::command]
pub fn update_customer(
    state: State<'_, DbState>,
    session_token: String,
    input: UpdateCustomerInput,
) -> AppResult<CustomerDto> {
    let mut conn = lock_conn(&state)?;
    customer_service::update_customer(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn get_customer_history(
    state: State<'_, DbState>,
    session_token: String,
    customer_id: String,
) -> AppResult<CustomerHistoryDto> {
    let conn = lock_conn(&state)?;
    customer_service::get_customer_history(&conn, &session_token, &customer_id)
}

#[tauri::command]
pub fn list_employees(
    state: State<'_, DbState>,
    session_token: String,
    location_id: Option<String>,
    search: Option<String>,
    include_inactive: bool,
) -> AppResult<Vec<EmployeeDto>> {
    let conn = lock_conn(&state)?;
    employee_service::list_employees(&conn, &session_token, location_id, search, include_inactive)
}

#[tauri::command]
pub fn save_employee(
    state: State<'_, DbState>,
    session_token: String,
    input: SaveEmployeeInput,
) -> AppResult<EmployeeDto> {
    let mut conn = lock_conn(&state)?;
    employee_service::save_employee(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn list_production_batches(
    state: State<'_, DbState>,
    session_token: String,
    limit: Option<i64>,
    offset: Option<i64>,
) -> AppResult<ProductionBatchPage> {
    let conn = lock_conn(&state)?;
    production_service::list_production_batches(&conn, &session_token, limit, offset)
}

#[tauri::command]
pub fn get_production_batch(
    state: State<'_, DbState>,
    session_token: String,
    batch_id: String,
) -> AppResult<ProductionBatchDetailDto> {
    let conn = lock_conn(&state)?;
    production_service::get_production_batch(&conn, &session_token, &batch_id)
}

#[tauri::command]
pub fn record_production(
    state: State<'_, DbState>,
    session_token: String,
    input: RecordProductionInput,
) -> AppResult<ProductionBatchDetailDto> {
    let mut conn = lock_conn(&state)?;
    production_service::record_production(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn get_returnable_sale(
    state: State<'_, DbState>,
    session_token: String,
    invoice_or_id: String,
) -> AppResult<ReturnableSaleDto> {
    let conn = lock_conn(&state)?;
    returns_service::get_returnable_sale(&conn, &session_token, &invoice_or_id)
}

#[tauri::command]
pub fn list_sales_returns(
    state: State<'_, DbState>,
    session_token: String,
    limit: Option<i64>,
    offset: Option<i64>,
) -> AppResult<SalesReturnPage> {
    let conn = lock_conn(&state)?;
    returns_service::list_sales_returns(&conn, &session_token, limit, offset)
}

#[tauri::command]
pub fn create_sales_return(
    state: State<'_, DbState>,
    session_token: String,
    input: CreateSalesReturnInput,
) -> AppResult<SalesReturnSummaryDto> {
    let mut conn = lock_conn(&state)?;
    returns_service::create_sales_return(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn list_expense_categories(
    state: State<'_, DbState>,
    session_token: String,
) -> AppResult<Vec<ExpenseCategoryDto>> {
    let conn = lock_conn(&state)?;
    expense_service::list_expense_categories(&conn, &session_token)
}

#[tauri::command]
pub fn create_expense_category(
    state: State<'_, DbState>,
    session_token: String,
    name: String,
) -> AppResult<ExpenseCategoryDto> {
    let mut conn = lock_conn(&state)?;
    expense_service::create_expense_category(&mut conn, &state.device_id, &session_token, name)
}

#[tauri::command]
pub fn list_expenses(
    state: State<'_, DbState>,
    session_token: String,
    category_id: Option<String>,
    search: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> AppResult<ExpensePage> {
    let conn = lock_conn(&state)?;
    expense_service::list_expenses(&conn, &session_token, category_id, search, limit, offset)
}

#[tauri::command]
pub fn create_expense(
    state: State<'_, DbState>,
    session_token: String,
    input: CreateExpenseInput,
) -> AppResult<ExpenseDto> {
    let mut conn = lock_conn(&state)?;
    expense_service::create_expense(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn list_bank_digital_accounts(
    state: State<'_, DbState>,
    session_token: String,
) -> AppResult<Vec<BankDigitalAccountDto>> {
    let conn = lock_conn(&state)?;
    expense_service::list_bank_digital_accounts(&conn, &session_token)
}

#[tauri::command]
pub fn save_bank_digital_account(
    state: State<'_, DbState>,
    session_token: String,
    input: SaveBankDigitalAccountInput,
) -> AppResult<BankDigitalAccountDto> {
    let mut conn = lock_conn(&state)?;
    expense_service::save_bank_digital_account(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn list_digital_ledger(
    state: State<'_, DbState>,
    session_token: String,
    method_filter: Option<String>,
) -> AppResult<DigitalLedgerResponse> {
    let conn = lock_conn(&state)?;
    expense_service::list_digital_ledger(&conn, &session_token, method_filter)
}

#[tauri::command]
pub fn get_system_settings(
    state: State<'_, DbState>,
    session_token: String,
) -> AppResult<SystemSettingsDto> {
    let conn = lock_conn(&state)?;
    settings_service::get_system_settings(&conn, &session_token)
}

#[tauri::command]
pub fn save_system_settings(
    state: State<'_, DbState>,
    session_token: String,
    input: SystemSettingsDto,
) -> AppResult<SystemSettingsDto> {
    let mut conn = lock_conn(&state)?;
    settings_service::save_system_settings(&mut conn, &state.device_id, &session_token, input)
}

#[tauri::command]
pub fn get_admin_dashboard(
    state: State<'_, DbState>,
    session_token: String,
    location_id: Option<String>,
) -> AppResult<AdminDashboardDto> {
    let conn = lock_conn(&state)?;
    report_service::get_admin_dashboard(&conn, &session_token, location_id)
}

#[tauri::command]
pub fn report_period_sales(
    state: State<'_, DbState>,
    session_token: String,
    filter: ReportFilter,
    monthly: bool,
) -> AppResult<Vec<PeriodSalesRow>> {
    let conn = lock_conn(&state)?;
    report_service::report_period_sales(&conn, &session_token, &filter, monthly)
}

#[tauri::command]
pub fn report_branch_sales(
    state: State<'_, DbState>,
    session_token: String,
    filter: ReportFilter,
) -> AppResult<Vec<BranchSalesRow>> {
    let conn = lock_conn(&state)?;
    report_service::report_branch_sales(&conn, &session_token, &filter)
}

#[tauri::command]
pub fn report_product_sales(
    state: State<'_, DbState>,
    session_token: String,
    filter: ReportFilter,
) -> AppResult<Vec<ProductSalesRow>> {
    let conn = lock_conn(&state)?;
    report_service::report_product_sales(&conn, &session_token, &filter)
}

#[tauri::command]
pub fn report_cashier_sales(
    state: State<'_, DbState>,
    session_token: String,
    filter: ReportFilter,
) -> AppResult<Vec<CashierSalesRow>> {
    let conn = lock_conn(&state)?;
    report_service::report_cashier_sales(&conn, &session_token, &filter)
}

#[tauri::command]
pub fn report_gross_profit(
    state: State<'_, DbState>,
    session_token: String,
    filter: ReportFilter,
) -> AppResult<GrossProfitReportDto> {
    let conn = lock_conn(&state)?;
    report_service::report_gross_profit(&conn, &session_token, &filter)
}

#[tauri::command]
pub fn report_expenses(
    state: State<'_, DbState>,
    session_token: String,
    filter: ReportFilter,
) -> AppResult<Vec<ExpenseCategorySummaryRow>> {
    let conn = lock_conn(&state)?;
    report_service::report_expenses(&conn, &session_token, &filter)
}

#[tauri::command]
pub fn report_payment_reconciliation(
    state: State<'_, DbState>,
    session_token: String,
    filter: ReportFilter,
) -> AppResult<Vec<PaymentReconciliationRow>> {
    let conn = lock_conn(&state)?;
    report_service::report_payment_reconciliation(&conn, &session_token, &filter)
}

#[tauri::command]
pub fn report_stock_valuation(
    state: State<'_, DbState>,
    session_token: String,
    location_id: Option<String>,
) -> AppResult<Vec<StockValuationRow>> {
    let conn = lock_conn(&state)?;
    report_service::report_stock_valuation(&conn, &session_token, location_id)
}

#[tauri::command]
pub fn report_returns_refunds(
    state: State<'_, DbState>,
    session_token: String,
    filter: ReportFilter,
) -> AppResult<Vec<ReturnRefundReportRow>> {
    let conn = lock_conn(&state)?;
    report_service::report_returns_refunds(&conn, &session_token, &filter)
}

#[tauri::command]
pub fn report_transfer_history(
    state: State<'_, DbState>,
    session_token: String,
    filter: ReportFilter,
) -> AppResult<Vec<TransferReportRow>> {
    let conn = lock_conn(&state)?;
    report_service::report_transfer_history(&conn, &session_token, &filter)
}

#[tauri::command]
pub fn report_stock_movements(
    state: State<'_, DbState>,
    session_token: String,
    filter: ReportFilter,
) -> AppResult<Vec<MovementReportRow>> {
    let conn = lock_conn(&state)?;
    report_service::report_stock_movements(&conn, &session_token, &filter)
}

#[tauri::command]
pub fn list_backups(
    state: State<'_, DbState>,
    session_token: String,
) -> AppResult<Vec<BackupRecordDto>> {
    let conn = lock_conn(&state)?;
    backup_service::list_backups(&conn, &session_token)
}

#[tauri::command]
pub fn create_encrypted_backup(
    state: State<'_, DbState>,
    session_token: String,
    output_dir: Option<String>,
    passphrase: String,
    notes: String,
) -> AppResult<BackupRecordDto> {
    let mut conn = lock_conn(&state)?;
    backup_service::create_encrypted_backup(
        &mut conn,
        &state.db_path,
        &state.device_id,
        &session_token,
        output_dir,
        passphrase,
        notes,
    )
}

#[tauri::command]
pub fn restore_encrypted_backup(
    state: State<'_, DbState>,
    session_token: String,
    backup_file_path: String,
    passphrase: String,
    manager_approval_id: Option<String>,
) -> AppResult<RestoreResultDto> {
    let mut conn = lock_conn(&state)?;
    backup_service::restore_encrypted_backup(
        &mut conn,
        &state.db_path,
        &state.device_id,
        &session_token,
        backup_file_path,
        passphrase,
        manager_approval_id,
    )
}

#[tauri::command]
pub fn get_sync_status(
    state: State<'_, DbState>,
    session_token: String,
) -> AppResult<SyncStatusDto> {
    let conn = lock_conn(&state)?;
    sync_service::get_sync_status(&conn, &session_token)
}

#[tauri::command]
pub fn list_sync_outbox(
    state: State<'_, DbState>,
    session_token: String,
    status_filter: Option<String>,
) -> AppResult<Vec<SyncOutboxItemDto>> {
    let conn = lock_conn(&state)?;
    sync_service::list_sync_outbox(&conn, &session_token, status_filter)
}

#[tauri::command]
pub fn list_sync_conflicts(
    state: State<'_, DbState>,
    session_token: String,
) -> AppResult<Vec<SyncConflictDto>> {
    let conn = lock_conn(&state)?;
    sync_service::list_sync_conflicts(&conn, &session_token)
}

#[tauri::command]
pub fn resolve_sync_conflict(
    state: State<'_, DbState>,
    session_token: String,
    conflict_id: String,
    resolution: String,
) -> AppResult<()> {
    let mut conn = lock_conn(&state)?;
    sync_service::resolve_sync_conflict(
        &mut conn,
        &state.device_id,
        &session_token,
        conflict_id,
        resolution,
    )
}

#[tauri::command]
pub fn run_sync_now(
    state: State<'_, DbState>,
    session_token: String,
    shared_secret: Option<String>,
    force: Option<bool>,
) -> AppResult<SyncRunResultDto> {
    let mut conn = lock_conn(&state)?;
    sync_service::run_sync_now(&mut conn, &state.device_id, &session_token, shared_secret, force)
}

#[tauri::command]
pub fn get_hub_stock_availability(
    state: State<'_, DbState>,
    session_token: String,
    shared_secret: Option<String>,
    search: Option<String>,
    only_out_of_stock_here: bool,
    limit: Option<i64>,
) -> AppResult<HubStockResponseDto> {
    let conn = lock_conn(&state)?;
    sync_service::fetch_hub_stock_availability(
        &conn,
        &session_token,
        shared_secret.as_deref(),
        search,
        only_out_of_stock_here,
        limit,
    )
}
