import { invoke } from '@tauri-apps/api/core';
import type {
  AppErrorPayload,
  AuditLogPage,
  BootstrapStatusDto,
  LocationDto,
  ManagerApprovalDto,
  PermissionDto,
  RoleDto,
  SessionDto,
  UserDto,
} from '../types/phase1';
import type {
  AdjustmentResultDto,
  CategoryDto,
  CrossBranchSkuDto,
  HubStockResponseDto,
  LedgerVerificationDto,
  MovementPage,
  ProductDto,
  ProductListPage,
  StockLevelPage,
  TransferDetailDto,
  TransferPage,
  VariantSearchResultDto,
} from '../types/phase2';
import type {
  CashSessionDto,
  CashSessionPage,
  CashSessionSummaryDto,
  CustomerDto,
  ReceiptDto,
  ReceiptPrintDto,
  ReceiptSettingsDto,
  SalePage,
} from '../types/phase3';
import type {
  BankDigitalAccountDto,
  CustomerHistoryDto,
  CustomerListPage,
  DigitalLedgerResponse,
  EmployeeDto,
  ExpenseCategoryDto,
  ExpenseDto,
  ExpensePage,
  ProductionBatchDetailDto,
  ProductionBatchPage,
  ReturnableSaleDto,
  SalesReturnPage,
  SalesReturnSummaryDto,
} from '../types/phase4';
import type {
  AdminDashboardDto,
  BackupRecordDto,
  BranchSalesRow,
  CashierSalesRow,
  ExpenseCategorySummaryRow,
  GrossProfitReportDto,
  MovementReportRow,
  PaymentReconciliationRow,
  PeriodSalesRow,
  ProductSalesRow,
  RestoreResultDto,
  ReturnRefundReportRow,
  StockValuationRow,
  SystemSettingsDto,
  TransferReportRow,
} from '../types/phase5';
import type {
  SyncConflictDto,
  SyncOutboxItemDto,
  SyncRunResultDto,
  SyncStatusDto,
} from '../types/phase6';

export class ApiError extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = 'ApiError';
    this.code = code;
  }
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (err) {
    if (typeof err === 'object' && err !== null && 'code' in err && 'message' in err) {
      const payload = err as AppErrorPayload;
      throw new ApiError(payload.code, payload.message);
    }
    throw new ApiError('UNKNOWN_ERROR', String(err));
  }
}

export const api = {
  getBootstrapStatus: () => call<BootstrapStatusDto>('get_bootstrap_status'),

  initializeAdmin: (input: {
    username: string;
    fullName: string;
    password: string;
    pin?: string;
    factoryName?: string;
    outletName?: string;
  }) => call<SessionDto>('initialize_admin', { input }),

  login: (input: { username: string; password: string; locationId: string }) =>
    call<SessionDto>('login', { input }),

  logout: (sessionToken: string) => call<void>('logout', { sessionToken }),

  getCurrentSession: (sessionToken: string) =>
    call<SessionDto>('get_current_session', { sessionToken }),

  changeOwnPassword: (
    sessionToken: string,
    input: { currentPassword: string; newPassword: string },
  ) => call<void>('change_own_password', { sessionToken, input }),

  verifyManagerApproval: (
    sessionToken: string,
    input: {
      managerUsername: string;
      managerSecret: string;
      actionType: string;
      targetEntity: string;
      targetId: string;
      reason: string;
    },
  ) => call<ManagerApprovalDto>('verify_manager_approval', { sessionToken, input }),

  listLocations: (sessionToken: string) =>
    call<LocationDto[]>('list_locations', { sessionToken }),

  listPermissions: (sessionToken: string) =>
    call<PermissionDto[]>('list_permissions', { sessionToken }),

  listRoles: (sessionToken: string) => call<RoleDto[]>('list_roles', { sessionToken }),

  updateRolePermissions: (
    sessionToken: string,
    input: { roleId: string; maxDiscountBps: number; permissionCodes: string[] },
  ) => call<RoleDto>('update_role_permissions', { sessionToken, input }),

  listUsers: (sessionToken: string) => call<UserDto[]>('list_users', { sessionToken }),

  createUser: (
    sessionToken: string,
    input: {
      username: string;
      fullName: string;
      password: string;
      pin?: string;
      roleId: string;
      defaultLocationId: string;
      locationIds: string[];
    },
  ) => call<UserDto>('create_user', { sessionToken, input }),

  updateUser: (
    sessionToken: string,
    input: {
      userId: string;
      fullName: string;
      roleId: string;
      defaultLocationId: string;
      locationIds: string[];
      isActive: boolean;
      resetPassword?: string;
      resetPin?: string;
    },
  ) => call<UserDto>('update_user', { sessionToken, input }),

  listAuditLogs: (
    sessionToken: string,
    filter: {
      locationId?: string;
      action?: string;
      entityType?: string;
      search?: string;
      limit?: number;
      offset?: number;
    },
  ) => call<AuditLogPage>('list_audit_logs', { sessionToken, filter }),

  saveLocation: (
    sessionToken: string,
    input: {
      locationId?: string;
      code?: string;
      name: string;
      locationType?: 'FACTORY' | 'WAREHOUSE' | 'OUTLET';
      invoicePrefix?: string;
      address: string;
      phone: string;
      isActive: boolean;
    },
  ) => call<LocationDto>('save_location', { sessionToken, input }),

  listCategories: (sessionToken: string, includeInactive = false) =>
    call<CategoryDto[]>('list_categories', { sessionToken, includeInactive }),

  saveCategory: (
    sessionToken: string,
    input: {
      categoryId?: string;
      code?: string;
      name: string;
      sortOrder: number;
      isActive: boolean;
    },
  ) => call<CategoryDto>('save_category', { sessionToken, input }),

  listProducts: (
    sessionToken: string,
    filter: {
      search?: string;
      categoryId?: string;
      scope?: 'ALL' | 'OWN' | 'INDUSTRY_PENDING' | 'VERIFIED';
      includeInactive?: boolean;
      limit?: number;
      offset?: number;
    },
  ) => call<ProductListPage>('list_products', { sessionToken, filter }),

  verifyProductForLocation: (
    sessionToken: string,
    input: {
      productId: string;
      status: 'VERIFIED' | 'REJECTED';
      comment: string;
    },
  ) => call<void>('verify_product_for_location', { sessionToken, input }),

  deleteProduct: (sessionToken: string, productId: string) =>
    call<void>('delete_product', { sessionToken, productId }),

  getProduct: (sessionToken: string, productId: string) =>
    call<ProductDto>('get_product', { sessionToken, productId }),

  suggestProductCode: (sessionToken: string, categoryId: string) =>
    call<string>('suggest_product_code', { sessionToken, categoryId }),

  searchVariants: (
    sessionToken: string,
    input: {
      query: string;
      locationId?: string;
      includeInactive?: boolean;
      limit?: number;
    },
  ) => call<VariantSearchResultDto[]>('search_variants', { sessionToken, input }),

  saveProduct: (
    sessionToken: string,
    input: {
      productId?: string;
      categoryId: string;
      name: string;
      description: string;
      material: string;
      isActive: boolean;
      variants: {
        id?: string;
        sku: string;
        size: string;
        colour: string;
        costPricePaisa?: number;
        retailPricePaisa: number;
        wholesalePricePaisa: number;
        reorderLevel: number;
        openingStockQty?: number;
        isActive: boolean;
      }[];
    },
  ) => call<ProductDto>('save_product', { sessionToken, input }),

  listStockLevels: (
    sessionToken: string,
    filter: {
      locationId?: string;
      search?: string;
      categoryId?: string;
      lowStockOnly?: boolean;
      includeZero?: boolean;
      limit?: number;
      offset?: number;
    },
  ) => call<StockLevelPage>('list_stock_levels', { sessionToken, filter }),

  countLowStock: (sessionToken: string, locationId?: string) =>
    call<number>('count_low_stock', { sessionToken, locationId }),

  listMovements: (
    sessionToken: string,
    filter: {
      locationId?: string;
      variantId?: string;
      movementType?: string;
      referenceId?: string;
      search?: string;
      fromUtc?: string;
      toUtc?: string;
      limit?: number;
      offset?: number;
    },
  ) => call<MovementPage>('list_movements', { sessionToken, filter }),

  createAdjustment: (
    sessionToken: string,
    input: {
      reasonCode: string;
      notes: string;
      items: { variantId: string; qtyDelta: number }[];
      managerApprovalId?: string;
    },
  ) => call<AdjustmentResultDto>('create_adjustment', { sessionToken, input }),

  verifyInventoryLedger: (sessionToken: string) =>
    call<LedgerVerificationDto>('verify_inventory_ledger', { sessionToken }),

  getCrossBranchAvailability: (
    sessionToken: string,
    params: { search?: string; onlyOutOfStockHere: boolean; limit?: number },
  ) => call<CrossBranchSkuDto[]>('get_cross_branch_availability', { sessionToken, ...params }),

  getHubStockAvailability: (
    sessionToken: string,
    params: { search?: string; onlyOutOfStockHere: boolean; limit?: number; sharedSecret?: string },
  ) => call<HubStockResponseDto>('get_hub_stock_availability', { sessionToken, ...params }),

  listTransfers: (
    sessionToken: string,
    filter: {
      status?: string;
      locationId?: string;
      search?: string;
      limit?: number;
      offset?: number;
    },
  ) => call<TransferPage>('list_transfers', { sessionToken, filter }),

  getTransfer: (sessionToken: string, transferId: string) =>
    call<TransferDetailDto>('get_transfer', { sessionToken, transferId }),

  createTransfer: (
    sessionToken: string,
    input: {
      fromLocationId: string;
      toLocationId: string;
      notes: string;
      items: { variantId: string; qty: number }[];
    },
  ) => call<TransferDetailDto>('create_transfer', { sessionToken, input }),

  updateTransferDraft: (
    sessionToken: string,
    input: {
      transferId: string;
      notes: string;
      items: { variantId: string; qty: number }[];
    },
  ) => call<TransferDetailDto>('update_transfer_draft', { sessionToken, input }),

  approveTransfer: (
    sessionToken: string,
    input: { transferId: string; notes: string },
  ) => call<TransferDetailDto>('approve_transfer', { sessionToken, input }),

  dispatchTransfer: (
    sessionToken: string,
    input: {
      transferId: string;
      notes: string;
      items: { itemId: string; dispatchedQty: number }[];
    },
  ) => call<TransferDetailDto>('dispatch_transfer', { sessionToken, input }),

  receiveTransfer: (
    sessionToken: string,
    input: {
      transferId: string;
      notes: string;
      deliveryComment?: string;
      items: { itemId: string; receivedQty: number; discrepancyNote: string }[];
      managerApprovalId?: string;
    },
  ) => call<TransferDetailDto>('receive_transfer', { sessionToken, input }),

  cancelTransfer: (
    sessionToken: string,
    input: { transferId: string; reason: string },
  ) => call<TransferDetailDto>('cancel_transfer', { sessionToken, input }),

  searchCustomers: (sessionToken: string, query: string, limit?: number) =>
    call<CustomerDto[]>('search_customers', { sessionToken, query, limit }),

  createCustomer: (
    sessionToken: string,
    input: {
      name: string;
      phone: string;
      email?: string;
      customerType: 'RETAIL' | 'WHOLESALE';
      address?: string;
      city?: string;
    },
  ) => call<CustomerDto>('create_customer', { sessionToken, input }),

  getActiveCashSession: (sessionToken: string) =>
    call<CashSessionDto | null>('get_active_cash_session', { sessionToken }),

  openCashSession: (sessionToken: string, input: { openingFloatPaisa: number }) =>
    call<CashSessionDto>('open_cash_session', { sessionToken, input }),

  getCashSessionSummary: (sessionToken: string, sessionId: string) =>
    call<CashSessionSummaryDto>('get_cash_session_summary', { sessionToken, sessionId }),

  addDrawerMovement: (
    sessionToken: string,
    input: { movementType: 'PAID_IN' | 'PAID_OUT' | 'SAFE_DROP'; amountPaisa: number; reason: string },
  ) => call<CashSessionSummaryDto>('add_drawer_movement', { sessionToken, input }),

  closeCashSession: (
    sessionToken: string,
    input: {
      sessionId: string;
      countedCashPaisa: number;
      note: string;
      managerApprovalId?: string;
    },
  ) => call<CashSessionSummaryDto>('close_cash_session', { sessionToken, input }),

  listCashSessions: (
    sessionToken: string,
    filter: { status?: string; limit?: number; offset?: number },
  ) => call<CashSessionPage>('list_cash_sessions', { sessionToken, filter }),

  checkout: (
    sessionToken: string,
    input: {
      clientRequestId: string;
      customerId?: string;
      priceTier: 'RETAIL' | 'WHOLESALE';
      lines: { variantId: string; qty: number; lineDiscountPaisa: number }[];
      invoiceDiscountPaisa: number;
      payments: {
        method: string;
        amountPaisa: number;
        tenderedPaisa?: number;
        referenceNo?: string;
      }[];
      notes?: string;
      managerApprovalId?: string;
    },
  ) => call<ReceiptDto>('checkout', { sessionToken, input }),

  getReceipt: (sessionToken: string, saleId: string) =>
    call<ReceiptDto>('get_receipt', { sessionToken, saleId }),

  listSales: (
    sessionToken: string,
    filter: {
      search?: string;
      sessionId?: string;
      fromUtc?: string;
      toUtc?: string;
      limit?: number;
      offset?: number;
    },
  ) => call<SalePage>('list_sales', { sessionToken, filter }),

  recordReceiptPrint: (sessionToken: string, saleId: string) =>
    call<ReceiptPrintDto>('record_receipt_print', { sessionToken, saleId }),

  getReceiptSettings: (sessionToken: string) =>
    call<ReceiptSettingsDto>('get_receipt_settings', { sessionToken }),

  saveReceiptSettings: (sessionToken: string, input: ReceiptSettingsDto) =>
    call<ReceiptSettingsDto>('save_receipt_settings', { sessionToken, input }),

  listCustomers: (
    sessionToken: string,
    params: {
      search?: string;
      customerType?: string;
      includeInactive?: boolean;
      limit?: number;
      offset?: number;
    },
  ) =>
    call<CustomerListPage>('list_customers', {
      sessionToken,
      search: params.search,
      customerType: params.customerType,
      includeInactive: params.includeInactive ?? false,
      limit: params.limit,
      offset: params.offset,
    }),

  updateCustomer: (
    sessionToken: string,
    input: {
      customerId: string;
      name: string;
      phone: string;
      email?: string;
      customerType: 'RETAIL' | 'WHOLESALE';
      address?: string;
      city?: string;
      notes?: string;
      isActive: boolean;
    },
  ) => call<CustomerDto>('update_customer', { sessionToken, input }),

  getCustomerHistory: (sessionToken: string, customerId: string) =>
    call<CustomerHistoryDto>('get_customer_history', { sessionToken, customerId }),

  listEmployees: (
    sessionToken: string,
    params: { locationId?: string; search?: string; includeInactive?: boolean },
  ) =>
    call<EmployeeDto[]>('list_employees', {
      sessionToken,
      locationId: params.locationId,
      search: params.search,
      includeInactive: params.includeInactive ?? false,
    }),

  saveEmployee: (
    sessionToken: string,
    input: {
      employeeId?: string;
      fullName: string;
      phone: string;
      cnicLast4?: string;
      designation: string;
      locationId: string;
      userId?: string;
      hireDate: string;
      baseSalaryPaisa: number;
      isActive: boolean;
    },
  ) => call<EmployeeDto>('save_employee', { sessionToken, input }),

  listProductionBatches: (sessionToken: string, limit?: number, offset?: number) =>
    call<ProductionBatchPage>('list_production_batches', { sessionToken, limit, offset }),

  getProductionBatch: (sessionToken: string, batchId: string) =>
    call<ProductionBatchDetailDto>('get_production_batch', { sessionToken, batchId }),

  recordProduction: (
    sessionToken: string,
    input: {
      workerEmployeeId?: string;
      notes: string;
      items: { variantId: string; qty: number; unitCostPaisa?: number }[];
    },
  ) => call<ProductionBatchDetailDto>('record_production', { sessionToken, input }),

  getReturnableSale: (sessionToken: string, invoiceOrId: string) =>
    call<ReturnableSaleDto>('get_returnable_sale', { sessionToken, invoiceOrId }),

  listSalesReturns: (sessionToken: string, limit?: number, offset?: number) =>
    call<SalesReturnPage>('list_sales_returns', { sessionToken, limit, offset }),

  createSalesReturn: (
    sessionToken: string,
    input: {
      clientRequestId: string;
      originalSaleId: string;
      returnType: 'RETURN' | 'EXCHANGE';
      reason: string;
      items: { originalSaleItemId: string; qty: number; restockFlag: boolean }[];
      refunds: { method: string; amountPaisa: number; referenceNo?: string }[];
      exchangeItems: { variantId: string; qty: number }[];
      exchangePayments: { method: string; amountPaisa: number; referenceNo?: string }[];
      managerApprovalId?: string;
    },
  ) => call<SalesReturnSummaryDto>('create_sales_return', { sessionToken, input }),

  listExpenseCategories: (sessionToken: string) =>
    call<ExpenseCategoryDto[]>('list_expense_categories', { sessionToken }),

  createExpenseCategory: (sessionToken: string, name: string) =>
    call<ExpenseCategoryDto>('create_expense_category', { sessionToken, name }),

  listExpenses: (
    sessionToken: string,
    params: { categoryId?: string; search?: string; limit?: number; offset?: number },
  ) =>
    call<ExpensePage>('list_expenses', {
      sessionToken,
      categoryId: params.categoryId,
      search: params.search,
      limit: params.limit,
      offset: params.offset,
    }),

  createExpense: (
    sessionToken: string,
    input: {
      categoryId: string;
      paymentMethod: string;
      amountPaisa: number;
      paidTo: string;
      referenceNo?: string;
      description: string;
      expenseDate: string;
    },
  ) => call<ExpenseDto>('create_expense', { sessionToken, input }),

  listBankDigitalAccounts: (sessionToken: string) =>
    call<BankDigitalAccountDto[]>('list_bank_digital_accounts', { sessionToken }),

  saveBankDigitalAccount: (
    sessionToken: string,
    input: {
      accountId?: string;
      locationId?: string;
      accountType: 'BANK' | 'CARD_POS' | 'JAZZCASH' | 'EASYPAISA';
      accountName: string;
      accountNumber: string;
      isActive: boolean;
    },
  ) => call<BankDigitalAccountDto>('save_bank_digital_account', { sessionToken, input }),

  listDigitalLedger: (sessionToken: string, methodFilter?: string) =>
    call<DigitalLedgerResponse>('list_digital_ledger', { sessionToken, methodFilter }),

  getSystemSettings: (sessionToken: string) =>
    call<SystemSettingsDto>('get_system_settings', { sessionToken }),

  saveSystemSettings: (sessionToken: string, input: SystemSettingsDto) =>
    call<SystemSettingsDto>('save_system_settings', { sessionToken, input }),

  getAdminDashboard: (sessionToken: string, locationId?: string) =>
    call<AdminDashboardDto>('get_admin_dashboard', { sessionToken, locationId }),

  reportPeriodSales: (
    sessionToken: string,
    filter: { fromDate: string; toDate: string; locationId?: string },
    monthly: boolean,
  ) => call<PeriodSalesRow[]>('report_period_sales', { sessionToken, filter, monthly }),

  reportBranchSales: (
    sessionToken: string,
    filter: { fromDate: string; toDate: string; locationId?: string },
  ) => call<BranchSalesRow[]>('report_branch_sales', { sessionToken, filter }),

  reportProductSales: (
    sessionToken: string,
    filter: { fromDate: string; toDate: string; locationId?: string },
  ) => call<ProductSalesRow[]>('report_product_sales', { sessionToken, filter }),

  reportCashierSales: (
    sessionToken: string,
    filter: { fromDate: string; toDate: string; locationId?: string },
  ) => call<CashierSalesRow[]>('report_cashier_sales', { sessionToken, filter }),

  reportGrossProfit: (
    sessionToken: string,
    filter: { fromDate: string; toDate: string; locationId?: string },
  ) => call<GrossProfitReportDto>('report_gross_profit', { sessionToken, filter }),

  reportExpenses: (
    sessionToken: string,
    filter: { fromDate: string; toDate: string; locationId?: string },
  ) => call<ExpenseCategorySummaryRow[]>('report_expenses', { sessionToken, filter }),

  reportPaymentReconciliation: (
    sessionToken: string,
    filter: { fromDate: string; toDate: string; locationId?: string },
  ) => call<PaymentReconciliationRow[]>('report_payment_reconciliation', { sessionToken, filter }),

  reportStockValuation: (sessionToken: string, locationId?: string) =>
    call<StockValuationRow[]>('report_stock_valuation', { sessionToken, locationId }),

  reportReturnsRefunds: (
    sessionToken: string,
    filter: { fromDate: string; toDate: string; locationId?: string },
  ) => call<ReturnRefundReportRow[]>('report_returns_refunds', { sessionToken, filter }),

  reportTransferHistory: (
    sessionToken: string,
    filter: { fromDate: string; toDate: string; locationId?: string },
  ) => call<TransferReportRow[]>('report_transfer_history', { sessionToken, filter }),

  reportStockMovements: (
    sessionToken: string,
    filter: { fromDate: string; toDate: string; locationId?: string },
  ) => call<MovementReportRow[]>('report_stock_movements', { sessionToken, filter }),

  listBackups: (sessionToken: string) =>
    call<BackupRecordDto[]>('list_backups', { sessionToken }),

  createEncryptedBackup: (
    sessionToken: string,
    params: { outputDir?: string; passphrase: string; notes: string },
  ) =>
    call<BackupRecordDto>('create_encrypted_backup', {
      sessionToken,
      outputDir: params.outputDir,
      passphrase: params.passphrase,
      notes: params.notes,
    }),

  restoreEncryptedBackup: (
    sessionToken: string,
    params: { backupFilePath: string; passphrase: string; managerApprovalId?: string },
  ) =>
    call<RestoreResultDto>('restore_encrypted_backup', {
      sessionToken,
      backupFilePath: params.backupFilePath,
      passphrase: params.passphrase,
      managerApprovalId: params.managerApprovalId,
    }),

  getSyncStatus: (sessionToken: string) =>
    call<SyncStatusDto>('get_sync_status', { sessionToken }),

  listSyncOutbox: (sessionToken: string, statusFilter?: string) =>
    call<SyncOutboxItemDto[]>('list_sync_outbox', { sessionToken, statusFilter }),

  listSyncConflicts: (sessionToken: string) =>
    call<SyncConflictDto[]>('list_sync_conflicts', { sessionToken }),

  resolveSyncConflict: (
    sessionToken: string,
    conflictId: string,
    resolution: 'RESOLVED_SERVER' | 'RESOLVED_CLIENT',
  ) => call<void>('resolve_sync_conflict', { sessionToken, conflictId, resolution }),

  runSyncNow: (sessionToken: string, sharedSecret?: string, force?: boolean) =>
    call<SyncRunResultDto>('run_sync_now', { sessionToken, sharedSecret, force }),
};
