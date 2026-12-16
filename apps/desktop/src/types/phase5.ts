export interface SystemSettingsDto {
  businessName: string;
  centralServerUrl: string;
  syncIntervalSeconds: number;
  defaultLowStockThreshold: number;
  backupDirectory: string;
}

export interface DailyTrendPoint {
  date: string;
  netSalesPaisa: number;
  invoiceCount: number;
}

export interface TopSkuPoint {
  sku: string;
  productName: string;
  unitsSold: number;
  netSalesPaisa: number;
}

export interface AdminDashboardDto {
  todaySalesPaisa: number;
  todayInvoices: number;
  monthSalesPaisa: number;
  monthReturnsPaisa: number;
  monthExpensesPaisa: number;
  monthGrossProfitPaisa: number | null;
  lowStockCount: number;
  openTransfersCount: number;
  openShiftExpectedCashPaisa: number | null;
  last7Days: DailyTrendPoint[];
  topSkus: TopSkuPoint[];
}

export interface PeriodSalesRow {
  period: string;
  invoiceCount: number;
  grossPaisa: number;
  discountPaisa: number;
  netSalesPaisa: number;
  returnsPaisa: number;
  netAfterReturnsPaisa: number;
}

export interface BranchSalesRow {
  locationCode: string;
  locationName: string;
  invoiceCount: number;
  netSalesPaisa: number;
  returnsPaisa: number;
  expensesPaisa: number;
}

export interface ProductSalesRow {
  sku: string;
  productName: string;
  categoryName: string;
  unitsSold: number;
  netRevenuePaisa: number;
  cogsPaisa: number | null;
  grossProfitPaisa: number | null;
}

export interface CashierSalesRow {
  username: string;
  fullName: string;
  invoiceCount: number;
  netSalesPaisa: number;
  avgTicketPaisa: number;
}

export interface GrossProfitReportDto {
  grossSalesPaisa: number;
  discountsPaisa: number;
  netSalesPaisa: number;
  returnsPaisa: number;
  netRevenuePaisa: number;
  cogsPaisa: number;
  returnedCostPaisa: number;
  netCogsPaisa: number;
  grossProfitPaisa: number;
  grossMarginBps: number;
  expensesPaisa: number;
  netOperatingProfitPaisa: number;
}

export interface ExpenseCategorySummaryRow {
  categoryName: string;
  expenseCount: number;
  totalPaisa: number;
}

export interface PaymentReconciliationRow {
  method: string;
  salesInflowPaisa: number;
  returnOutflowPaisa: number;
  expenseOutflowPaisa: number;
  netPaisa: number;
}

export interface StockValuationRow {
  locationCode: string;
  sku: string;
  productName: string;
  categoryName: string;
  onHandQty: number;
  inTransitQty: number;
  unitCostPaisa: number;
  retailPricePaisa: number;
  totalCostPaisa: number;
  totalRetailPaisa: number;
}

export interface ReturnRefundReportRow {
  returnNo: string;
  originalInvoiceNo: string;
  returnType: string;
  reason: string;
  refundTotalPaisa: number;
  cashierName: string;
  returnedAt: string;
}

export interface TransferReportRow {
  transferNo: string;
  fromCode: string;
  toCode: string;
  status: string;
  totalRequested: number;
  totalDispatched: number;
  totalReceived: number;
  createdAt: string;
}

export interface MovementReportRow {
  createdAt: string;
  locationCode: string;
  sku: string;
  productName: string;
  movementType: string;
  bucket: string;
  qtyDelta: number;
  referenceNo: string;
}

export interface BackupRecordDto {
  id: string;
  locationCode: string;
  backupType: string;
  filePath: string;
  sizeBytes: number;
  checksumSha256: string;
  encrypted: boolean;
  notes: string;
  createdByName: string;
  createdAt: string;
}

export interface RestoreResultDto {
  verified: boolean;
  restoredToLiveDb: boolean;
  message: string;
}
