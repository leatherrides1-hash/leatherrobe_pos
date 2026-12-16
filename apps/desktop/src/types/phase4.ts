import type { CustomerDto, PaymentMethod } from './phase3';

export interface EmployeeDto {
  id: string;
  employeeCode: string;
  fullName: string;
  phone: string;
  cnicLast4: string;
  designation: string;
  locationId: string;
  locationCode: string;
  locationName: string;
  userId: string | null;
  username: string | null;
  hireDate: string;
  baseSalaryPaisa: number;
  isActive: boolean;
  createdAt: string;
}

export interface ProductionBatchSummaryDto {
  id: string;
  batchNo: string;
  locationCode: string;
  locationName: string;
  workerName: string | null;
  notes: string;
  itemCount: number;
  totalUnits: number;
  totalCostPaisa: number | null;
  producedAt: string;
  createdByName: string;
}

export interface ProductionBatchItemDto {
  id: string;
  variantId: string;
  sku: string;
  productName: string;
  size: string;
  colour: string;
  qty: number;
  unitCostPaisa: number | null;
}

export interface ProductionBatchDetailDto {
  summary: ProductionBatchSummaryDto;
  items: ProductionBatchItemDto[];
}

export interface ProductionBatchPage {
  items: ProductionBatchSummaryDto[];
  total: number;
}

export interface CustomerListPage {
  items: CustomerDto[];
  total: number;
}

export interface CustomerSaleHistoryItem {
  saleId: string;
  invoiceNo: string;
  locationCode: string;
  totalPaisa: number;
  soldAt: string;
}

export interface CustomerHistoryDto {
  customer: CustomerDto;
  visitCount: number;
  totalSpentPaisa: number;
  recentSales: CustomerSaleHistoryItem[];
}

export interface ReturnableLineDto {
  saleItemId: string;
  variantId: string;
  sku: string;
  productName: string;
  size: string;
  colour: string;
  soldQty: number;
  alreadyReturnedQty: number;
  remainingQty: number;
  lineNetPaisa: number;
  alreadyRefundedPaisa: number;
  remainingRefundPaisa: number;
}

export interface ReturnableSaleDto {
  saleId: string;
  invoiceNo: string;
  soldAt: string;
  cashierName: string;
  customerId: string | null;
  customerName: string | null;
  priceTier: 'RETAIL' | 'WHOLESALE';
  totalPaisa: number;
  lines: ReturnableLineDto[];
}

export interface SalesReturnSummaryDto {
  id: string;
  returnNo: string;
  originalInvoiceNo: string;
  returnType: 'RETURN' | 'EXCHANGE';
  reason: string;
  refundTotalPaisa: number;
  exchangeInvoiceNo: string | null;
  cashierName: string;
  returnedAt: string;
}

export interface SalesReturnPage {
  items: SalesReturnSummaryDto[];
  total: number;
}

export interface ExpenseCategoryDto {
  id: string;
  name: string;
  isActive: boolean;
}

export interface ExpenseDto {
  id: string;
  expenseNo: string;
  locationCode: string;
  categoryName: string;
  paymentMethod: PaymentMethod;
  amountPaisa: number;
  paidTo: string;
  referenceNo: string;
  description: string;
  expenseDate: string;
  createdByName: string;
  createdAt: string;
}

export interface ExpensePage {
  items: ExpenseDto[];
  total: number;
  totalAmountPaisa: number;
}

export interface BankDigitalAccountDto {
  id: string;
  locationId: string | null;
  locationCode: string | null;
  accountType: 'BANK' | 'CARD_POS' | 'JAZZCASH' | 'EASYPAISA';
  accountName: string;
  accountNumber: string;
  isActive: boolean;
}

export interface DigitalPaymentLedgerItem {
  id: string;
  sourceType: 'SALE' | 'REFUND' | 'EXPENSE';
  referenceDoc: string;
  method: PaymentMethod;
  direction: 'INFLOW' | 'OUTFLOW';
  amountPaisa: number;
  referenceNo: string;
  occurredAt: string;
}

export interface DigitalMethodSummary {
  method: PaymentMethod;
  inflowsPaisa: number;
  outflowsPaisa: number;
  netPaisa: number;
}

export interface DigitalLedgerResponse {
  summaries: DigitalMethodSummary[];
  items: DigitalPaymentLedgerItem[];
}
