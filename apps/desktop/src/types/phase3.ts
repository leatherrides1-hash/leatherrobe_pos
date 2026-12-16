export type PaymentMethod = 'CASH' | 'BANK_TRANSFER' | 'CARD' | 'JAZZCASH' | 'EASYPAISA';

export const PAYMENT_METHODS: { code: PaymentMethod; label: string }[] = [
  { code: 'CASH', label: 'Cash' },
  { code: 'CARD', label: 'Debit/Credit Card' },
  { code: 'JAZZCASH', label: 'JazzCash' },
  { code: 'EASYPAISA', label: 'Easypaisa' },
  { code: 'BANK_TRANSFER', label: 'Bank Transfer' },
];

export const paymentMethodLabel = (code: string): string =>
  PAYMENT_METHODS.find((m) => m.code === code)?.label ?? code;

export interface CustomerDto {
  id: string;
  code: string;
  name: string;
  phone: string;
  email: string;
  customerType: 'RETAIL' | 'WHOLESALE';
  address: string;
  city: string;
  isActive: boolean;
}

export interface CashSessionDto {
  id: string;
  sessionNo: string;
  locationId: string;
  locationCode: string;
  cashierUserId: string;
  cashierName: string;
  status: 'OPEN' | 'CLOSED';
  openedAt: string;
  openingFloatPaisa: number;
  closedAt: string | null;
  closedByName: string | null;
  expectedCashPaisa: number | null;
  countedCashPaisa: number | null;
  variancePaisa: number | null;
  closeNote: string;
}

export interface MethodTotalDto {
  method: PaymentMethod;
  amountPaisa: number;
  paymentCount: number;
}

export interface DrawerMovementDto {
  id: string;
  movementType: 'PAID_IN' | 'PAID_OUT' | 'SAFE_DROP';
  amountPaisa: number;
  reason: string;
  createdByName: string;
  createdAt: string;
}

export interface CashSessionSummaryDto {
  session: CashSessionDto;
  saleCount: number;
  grossPaisa: number;
  discountPaisa: number;
  netSalesPaisa: number;
  payments: MethodTotalDto[];
  cashSalesPaisa: number;
  paidInPaisa: number;
  paidOutPaisa: number;
  safeDropPaisa: number;
  expectedCashPaisa: number;
  movements: DrawerMovementDto[];
}

export interface CashSessionPage {
  items: CashSessionDto[];
  total: number;
}

export interface ReceiptLineDto {
  lineNo: number;
  sku: string;
  name: string;
  size: string;
  colour: string;
  qty: number;
  unitPricePaisa: number;
  lineDiscountPaisa: number;
  lineTotalPaisa: number;
}

export interface ReceiptPaymentDto {
  method: PaymentMethod;
  methodLabel: string;
  amountPaisa: number;
  tenderedPaisa: number;
  referenceNo: string;
}

export interface ReceiptDto {
  saleId: string;
  invoiceNo: string;
  soldAt: string;
  locationCode: string;
  locationName: string;
  storeName: string;
  address: string;
  phone: string;
  footer: string;
  paperWidthMm: number;
  autoPrint: boolean;
  cashierName: string;
  customerName: string | null;
  customerPhone: string | null;
  priceTier: 'RETAIL' | 'WHOLESALE';
  lines: ReceiptLineDto[];
  grossPaisa: number;
  lineDiscountPaisa: number;
  invoiceDiscountPaisa: number;
  totalPaisa: number;
  payments: ReceiptPaymentDto[];
  changePaisa: number;
  notes: string;
  printCount: number;
}

export interface SaleSummaryDto {
  id: string;
  invoiceNo: string;
  soldAt: string;
  cashierName: string;
  customerName: string | null;
  totalPaisa: number;
  itemCount: number;
  paymentMethods: PaymentMethod[];
  printCount: number;
}

export interface SalePage {
  items: SaleSummaryDto[];
  total: number;
}

export interface ReceiptPrintDto {
  isReprint: boolean;
  printNumber: number;
}

export interface ReceiptSettingsDto {
  storeName: string;
  address: string;
  phone: string;
  footer: string;
  paperWidthMm: number;
  autoPrint: boolean;
}
