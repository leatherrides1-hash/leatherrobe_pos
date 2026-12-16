import React, { useCallback, useEffect, useState } from 'react';
import { Download, FileSpreadsheet, Printer } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { LocationDto, SessionDto } from '../../types/phase1';
import type {
  BranchSalesRow,
  CashierSalesRow,
  ExpenseCategorySummaryRow,
  GrossProfitReportDto,
  MovementReportRow,
  PaymentReconciliationRow,
  PeriodSalesRow,
  ProductSalesRow,
  ReturnRefundReportRow,
  StockValuationRow,
  TransferReportRow,
} from '../../types/phase5';
import { formatBpsPercent, formatPkr } from '../../utils/money';

interface Props {
  session: SessionDto;
}

type ReportKey =
  | 'daily_sales'
  | 'monthly_sales'
  | 'branch_sales'
  | 'product_sales'
  | 'cashier_sales'
  | 'gross_profit'
  | 'expenses'
  | 'payment_reconciliation'
  | 'stock_valuation'
  | 'stock_movement'
  | 'transfer_history'
  | 'returns_refunds';

function downloadCsv(filename: string, headers: string[], rows: (string | number)[][]) {
  const esc = (v: string | number) => `"${String(v).replace(/"/g, '""')}"`;
  const lines = [headers.map(esc).join(','), ...rows.map((r) => r.map(esc).join(','))];
  const blob = new Blob([lines.join('\n')], { type: 'text/csv;charset=utf-8;' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

export const ReportsPanel: React.FC<Props> = ({ session }) => {
  const canProfit = session.permissions.includes('reports.profit');
  const [locations, setLocations] = useState<LocationDto[]>([]);
  const [report, setReport] = useState<ReportKey>('daily_sales');
  const [locationId, setLocationId] = useState('');
  const [fromDate, setFromDate] = useState(() => {
    const d = new Date();
    d.setDate(1);
    return d.toISOString().slice(0, 10);
  });
  const [toDate, setToDate] = useState(() => new Date().toISOString().slice(0, 10));

  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [periodRows, setPeriodRows] = useState<PeriodSalesRow[]>([]);
  const [branchRows, setBranchRows] = useState<BranchSalesRow[]>([]);
  const [productRows, setProductRows] = useState<ProductSalesRow[]>([]);
  const [cashierRows, setCashierRows] = useState<CashierSalesRow[]>([]);
  const [grossProfit, setGrossProfit] = useState<GrossProfitReportDto | null>(null);
  const [expenseRows, setExpenseRows] = useState<ExpenseCategorySummaryRow[]>([]);
  const [reconRows, setReconRows] = useState<PaymentReconciliationRow[]>([]);
  const [valRows, setValRows] = useState<StockValuationRow[]>([]);
  const [returnRows, setReturnRows] = useState<ReturnRefundReportRow[]>([]);
  const [transferRows, setTransferRows] = useState<TransferReportRow[]>([]);
  const [movementRows, setMovementRows] = useState<MovementReportRow[]>([]);

  useEffect(() => {
    void api.listLocations(session.sessionToken).then(setLocations).catch(() => {});
  }, [session.sessionToken]);

  const runReport = useCallback(async () => {
    setLoading(true);
    setError(null);
    const filter = {
      fromDate,
      toDate,
      locationId: locationId || undefined,
    };
    try {
      switch (report) {
        case 'daily_sales':
          setPeriodRows(await api.reportPeriodSales(session.sessionToken, filter, false));
          break;
        case 'monthly_sales':
          setPeriodRows(await api.reportPeriodSales(session.sessionToken, filter, true));
          break;
        case 'branch_sales':
          setBranchRows(await api.reportBranchSales(session.sessionToken, filter));
          break;
        case 'product_sales':
          setProductRows(await api.reportProductSales(session.sessionToken, filter));
          break;
        case 'cashier_sales':
          setCashierRows(await api.reportCashierSales(session.sessionToken, filter));
          break;
        case 'gross_profit':
          setGrossProfit(await api.reportGrossProfit(session.sessionToken, filter));
          break;
        case 'expenses':
          setExpenseRows(await api.reportExpenses(session.sessionToken, filter));
          break;
        case 'payment_reconciliation':
          setReconRows(await api.reportPaymentReconciliation(session.sessionToken, filter));
          break;
        case 'stock_valuation':
          setValRows(
            await api.reportStockValuation(session.sessionToken, locationId || undefined),
          );
          break;
        case 'returns_refunds':
          setReturnRows(await api.reportReturnsRefunds(session.sessionToken, filter));
          break;
        case 'transfer_history':
          setTransferRows(await api.reportTransferHistory(session.sessionToken, filter));
          break;
        case 'stock_movement':
          setMovementRows(await api.reportStockMovements(session.sessionToken, filter));
          break;
      }
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [fromDate, locationId, report, session.sessionToken, toDate]);

  useEffect(() => {
    void runReport();
  }, [runReport]);

  const exportCsv = () => {
    switch (report) {
      case 'daily_sales':
      case 'monthly_sales':
        downloadCsv(
          `${report}_${fromDate}_${toDate}.csv`,
          ['Period', 'Invoices', 'Gross PKR', 'Discount PKR', 'Net Sales PKR', 'Returns PKR', 'Net After Returns PKR'],
          periodRows.map((r) => [
            r.period,
            r.invoiceCount,
            r.grossPaisa / 100,
            r.discountPaisa / 100,
            r.netSalesPaisa / 100,
            r.returnsPaisa / 100,
            r.netAfterReturnsPaisa / 100,
          ]),
        );
        break;
      case 'branch_sales':
        downloadCsv(
          `branch_sales_${fromDate}_${toDate}.csv`,
          ['Code', 'Branch', 'Invoices', 'Net Sales PKR', 'Returns PKR', 'Expenses PKR'],
          branchRows.map((r) => [
            r.locationCode,
            r.locationName,
            r.invoiceCount,
            r.netSalesPaisa / 100,
            r.returnsPaisa / 100,
            r.expensesPaisa / 100,
          ]),
        );
        break;
      case 'product_sales':
        downloadCsv(
          `product_sales_${fromDate}_${toDate}.csv`,
          ['SKU', 'Product', 'Category', 'Units', 'Revenue PKR'],
          productRows.map((r) => [r.sku, r.productName, r.categoryName, r.unitsSold, r.netRevenuePaisa / 100]),
        );
        break;
      case 'cashier_sales':
        downloadCsv(
          `cashier_sales_${fromDate}_${toDate}.csv`,
          ['Username', 'Cashier', 'Invoices', 'Net Sales PKR', 'Avg Ticket PKR'],
          cashierRows.map((r) => [r.username, r.fullName, r.invoiceCount, r.netSalesPaisa / 100, r.avgTicketPaisa / 100]),
        );
        break;
      case 'payment_reconciliation':
        downloadCsv(
          `payment_recon_${fromDate}_${toDate}.csv`,
          ['Method', 'Sales Inflow PKR', 'Return Outflow PKR', 'Expense Outflow PKR', 'Net PKR'],
          reconRows.map((r) => [
            r.method,
            r.salesInflowPaisa / 100,
            r.returnOutflowPaisa / 100,
            r.expenseOutflowPaisa / 100,
            r.netPaisa / 100,
          ]),
        );
        break;
      case 'stock_valuation':
        downloadCsv(
          `stock_valuation.csv`,
          ['Location', 'SKU', 'Product', 'On Hand', 'In Transit', 'Unit Cost PKR', 'Total Cost PKR', 'Total Retail PKR'],
          valRows.map((r) => [
            r.locationCode,
            r.sku,
            r.productName,
            r.onHandQty,
            r.inTransitQty,
            r.unitCostPaisa / 100,
            r.totalCostPaisa / 100,
            r.totalRetailPaisa / 100,
          ]),
        );
        break;
      default:
        break;
    }
  };

  const tabs: { key: ReportKey; label: string; profitOnly?: boolean }[] = [
    { key: 'daily_sales', label: 'Daily Sales' },
    { key: 'monthly_sales', label: 'Monthly Sales' },
    { key: 'branch_sales', label: 'Branch Sales' },
    { key: 'product_sales', label: 'Product Sales' },
    { key: 'cashier_sales', label: 'Cashier Sales' },
    { key: 'gross_profit', label: 'Gross Profit', profitOnly: true },
    { key: 'expenses', label: 'Expenses' },
    { key: 'payment_reconciliation', label: 'Payment Recon' },
    { key: 'stock_valuation', label: 'Stock Valuation', profitOnly: true },
    { key: 'stock_movement', label: 'Stock Movement' },
    { key: 'transfer_history', label: 'Transfers' },
    { key: 'returns_refunds', label: 'Returns & Refunds' },
  ];

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3 print:hidden">
        <div>
          <h2 className="text-lg font-bold text-stone-100 flex items-center gap-2">
            <FileSpreadsheet className="w-5 h-5 text-amber-400" />
            Business &amp; Financial Reports
          </h2>
          <p className="text-xs text-stone-400">
            Exact PKR paisa-backed reports across sales, profit, expenses, payments, and stock.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={exportCsv}
            className="inline-flex items-center gap-1.5 rounded-lg border border-stone-700 bg-stone-900 px-3 py-1.5 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
          >
            <Download className="w-3.5 h-3.5" /> Export CSV
          </button>
          <button
            type="button"
            onClick={() => window.print()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-stone-700 bg-stone-900 px-3 py-1.5 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
          >
            <Printer className="w-3.5 h-3.5" /> Print
          </button>
        </div>
      </div>

      {/* Report selector */}
      <div className="flex flex-wrap gap-1.5 print:hidden">
        {tabs
          .filter((t) => !t.profitOnly || canProfit)
          .map((t) => (
            <button
              key={t.key}
              type="button"
              onClick={() => setReport(t.key)}
              className={`rounded-lg px-3 py-1.5 text-xs font-semibold cursor-pointer ${
                report === t.key
                  ? 'bg-amber-600 text-stone-950'
                  : 'bg-stone-900 border border-stone-800 text-stone-300 hover:bg-stone-800'
              }`}
            >
              {t.label}
            </button>
          ))}
      </div>

      {/* Filters */}
      <div className="flex flex-wrap items-center gap-3 text-xs print:hidden">
        <input
          type="date"
          value={fromDate}
          onChange={(e) => setFromDate(e.target.value)}
          className="rounded-lg bg-stone-900 border border-stone-700 px-3 py-1.5 text-stone-100"
        />
        <span className="text-stone-500">to</span>
        <input
          type="date"
          value={toDate}
          onChange={(e) => setToDate(e.target.value)}
          className="rounded-lg bg-stone-900 border border-stone-700 px-3 py-1.5 text-stone-100"
        />
        <select
          value={locationId}
          onChange={(e) => setLocationId(e.target.value)}
          className="rounded-lg bg-stone-900 border border-stone-700 px-3 py-1.5 text-stone-100"
        >
          <option value="">All Locations</option>
          {locations.map((l) => (
            <option key={l.id} value={l.id}>
              [{l.code}] {l.name}
            </option>
          ))}
        </select>
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-2.5 text-sm text-red-200">
          {error}
        </div>
      )}

      <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
        {loading ? (
          <div className="p-6 text-sm text-stone-400">Running report...</div>
        ) : (
          <>
            {(report === 'daily_sales' || report === 'monthly_sales') && (
              <table className="w-full text-left text-xs">
                <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                  <tr>
                    <th className="px-4 py-2.5">Period</th>
                    <th className="px-4 py-2.5 text-right">Invoices</th>
                    <th className="px-4 py-2.5 text-right">Gross</th>
                    <th className="px-4 py-2.5 text-right">Discounts</th>
                    <th className="px-4 py-2.5 text-right">Net Sales</th>
                    <th className="px-4 py-2.5 text-right">Returns</th>
                    <th className="px-4 py-2.5 text-right">Net After Returns</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-800">
                  {periodRows.map((r) => (
                    <tr key={r.period}>
                      <td className="px-4 py-2.5 font-mono text-amber-300">{r.period}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{r.invoiceCount}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{formatPkr(r.grossPaisa)}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{formatPkr(r.discountPaisa)}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{formatPkr(r.netSalesPaisa)}</td>
                      <td className="px-4 py-2.5 text-right font-mono text-red-300">{formatPkr(r.returnsPaisa)}</td>
                      <td className="px-4 py-2.5 text-right font-mono font-bold text-emerald-300">{formatPkr(r.netAfterReturnsPaisa)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}

            {report === 'branch_sales' && (
              <table className="w-full text-left text-xs">
                <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                  <tr>
                    <th className="px-4 py-2.5">Code</th>
                    <th className="px-4 py-2.5">Branch</th>
                    <th className="px-4 py-2.5 text-right">Invoices</th>
                    <th className="px-4 py-2.5 text-right">Net Sales</th>
                    <th className="px-4 py-2.5 text-right">Returns</th>
                    <th className="px-4 py-2.5 text-right">Expenses</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-800">
                  {branchRows.map((r) => (
                    <tr key={r.locationCode}>
                      <td className="px-4 py-2.5 font-mono text-amber-300">{r.locationCode}</td>
                      <td className="px-4 py-2.5">{r.locationName}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{r.invoiceCount}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{formatPkr(r.netSalesPaisa)}</td>
                      <td className="px-4 py-2.5 text-right font-mono text-red-300">{formatPkr(r.returnsPaisa)}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{formatPkr(r.expensesPaisa)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}

            {report === 'product_sales' && (
              <table className="w-full text-left text-xs">
                <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                  <tr>
                    <th className="px-4 py-2.5">SKU</th>
                    <th className="px-4 py-2.5">Product</th>
                    <th className="px-4 py-2.5">Category</th>
                    <th className="px-4 py-2.5 text-right">Units</th>
                    <th className="px-4 py-2.5 text-right">Revenue</th>
                    {canProfit && <th className="px-4 py-2.5 text-right">COGS</th>}
                    {canProfit && <th className="px-4 py-2.5 text-right">Profit</th>}
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-800">
                  {productRows.map((r) => (
                    <tr key={r.sku}>
                      <td className="px-4 py-2.5 font-mono text-amber-300">{r.sku}</td>
                      <td className="px-4 py-2.5">{r.productName}</td>
                      <td className="px-4 py-2.5 text-stone-400">{r.categoryName}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{r.unitsSold}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{formatPkr(r.netRevenuePaisa)}</td>
                      {canProfit && <td className="px-4 py-2.5 text-right font-mono">{r.cogsPaisa !== null ? formatPkr(r.cogsPaisa) : '—'}</td>}
                      {canProfit && <td className="px-4 py-2.5 text-right font-mono text-emerald-300">{r.grossProfitPaisa !== null ? formatPkr(r.grossProfitPaisa) : '—'}</td>}
                    </tr>
                  ))}
                </tbody>
              </table>
            )}

            {report === 'cashier_sales' && (
              <table className="w-full text-left text-xs">
                <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                  <tr>
                    <th className="px-4 py-2.5">Username</th>
                    <th className="px-4 py-2.5">Cashier</th>
                    <th className="px-4 py-2.5 text-right">Invoices</th>
                    <th className="px-4 py-2.5 text-right">Net Sales</th>
                    <th className="px-4 py-2.5 text-right">Avg Ticket</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-800">
                  {cashierRows.map((r) => (
                    <tr key={r.username}>
                      <td className="px-4 py-2.5 font-mono text-amber-300">{r.username}</td>
                      <td className="px-4 py-2.5">{r.fullName}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{r.invoiceCount}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{formatPkr(r.netSalesPaisa)}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{formatPkr(r.avgTicketPaisa)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}

            {report === 'gross_profit' && grossProfit && (
              <div className="p-5 grid grid-cols-2 md:grid-cols-4 gap-4 text-xs">
                <div className="bg-stone-950 border border-stone-800 rounded-lg p-3">
                  <div className="text-stone-400">Net Revenue (after returns)</div>
                  <div className="text-base font-bold font-mono text-stone-100 mt-1">{formatPkr(grossProfit.netRevenuePaisa)}</div>
                </div>
                <div className="bg-stone-950 border border-stone-800 rounded-lg p-3">
                  <div className="text-stone-400">Net COGS</div>
                  <div className="text-base font-bold font-mono text-stone-100 mt-1">{formatPkr(grossProfit.netCogsPaisa)}</div>
                </div>
                <div className="bg-stone-950 border border-stone-800 rounded-lg p-3">
                  <div className="text-stone-400">Gross Profit ({formatBpsPercent(grossProfit.grossMarginBps)})</div>
                  <div className="text-base font-bold font-mono text-emerald-400 mt-1">{formatPkr(grossProfit.grossProfitPaisa)}</div>
                </div>
                <div className="bg-stone-950 border border-stone-800 rounded-lg p-3">
                  <div className="text-stone-400">Net Operating (after {formatPkr(grossProfit.expensesPaisa)} exp)</div>
                  <div className="text-base font-bold font-mono text-amber-300 mt-1">{formatPkr(grossProfit.netOperatingProfitPaisa)}</div>
                </div>
              </div>
            )}

            {report === 'expenses' && (
              <table className="w-full text-left text-xs">
                <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                  <tr>
                    <th className="px-4 py-2.5">Expense Category</th>
                    <th className="px-4 py-2.5 text-right">Count</th>
                    <th className="px-4 py-2.5 text-right">Total PKR</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-800">
                  {expenseRows.map((r) => (
                    <tr key={r.categoryName}>
                      <td className="px-4 py-2.5">{r.categoryName}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{r.expenseCount}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{formatPkr(r.totalPaisa)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}

            {report === 'payment_reconciliation' && (
              <table className="w-full text-left text-xs">
                <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                  <tr>
                    <th className="px-4 py-2.5">Method</th>
                    <th className="px-4 py-2.5 text-right">Sales Inflow</th>
                    <th className="px-4 py-2.5 text-right">Return Outflow</th>
                    <th className="px-4 py-2.5 text-right">Expense Outflow</th>
                    <th className="px-4 py-2.5 text-right">Net</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-800">
                  {reconRows.map((r) => (
                    <tr key={r.method}>
                      <td className="px-4 py-2.5 font-mono text-amber-300">{r.method}</td>
                      <td className="px-4 py-2.5 text-right font-mono text-emerald-300">{formatPkr(r.salesInflowPaisa)}</td>
                      <td className="px-4 py-2.5 text-right font-mono text-red-300">{formatPkr(r.returnOutflowPaisa)}</td>
                      <td className="px-4 py-2.5 text-right font-mono text-red-300">{formatPkr(r.expenseOutflowPaisa)}</td>
                      <td className="px-4 py-2.5 text-right font-mono font-bold">{formatPkr(r.netPaisa)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}

            {report === 'stock_valuation' && (
              <table className="w-full text-left text-xs">
                <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                  <tr>
                    <th className="px-4 py-2.5">Loc</th>
                    <th className="px-4 py-2.5">SKU</th>
                    <th className="px-4 py-2.5">Product</th>
                    <th className="px-4 py-2.5 text-right">On Hand</th>
                    <th className="px-4 py-2.5 text-right">In Transit</th>
                    <th className="px-4 py-2.5 text-right">Cost Value</th>
                    <th className="px-4 py-2.5 text-right">Retail Value</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-800">
                  {valRows.map((r) => (
                    <tr key={`${r.locationCode}-${r.sku}`}>
                      <td className="px-4 py-2.5 font-mono">{r.locationCode}</td>
                      <td className="px-4 py-2.5 font-mono text-amber-300">{r.sku}</td>
                      <td className="px-4 py-2.5">{r.productName}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{r.onHandQty}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{r.inTransitQty}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{formatPkr(r.totalCostPaisa)}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{formatPkr(r.totalRetailPaisa)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}

            {report === 'returns_refunds' && (
              <table className="w-full text-left text-xs">
                <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                  <tr>
                    <th className="px-4 py-2.5">Return #</th>
                    <th className="px-4 py-2.5">Invoice #</th>
                    <th className="px-4 py-2.5">Type</th>
                    <th className="px-4 py-2.5">Reason</th>
                    <th className="px-4 py-2.5 text-right">Refund</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-800">
                  {returnRows.map((r) => (
                    <tr key={r.returnNo}>
                      <td className="px-4 py-2.5 font-mono text-amber-300">{r.returnNo}</td>
                      <td className="px-4 py-2.5 font-mono">{r.originalInvoiceNo}</td>
                      <td className="px-4 py-2.5">{r.returnType}</td>
                      <td className="px-4 py-2.5">{r.reason}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{formatPkr(r.refundTotalPaisa)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}

            {report === 'transfer_history' && (
              <table className="w-full text-left text-xs">
                <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                  <tr>
                    <th className="px-4 py-2.5">Transfer #</th>
                    <th className="px-4 py-2.5">Route</th>
                    <th className="px-4 py-2.5">Status</th>
                    <th className="px-4 py-2.5 text-right">Req / Disp / Recv</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-800">
                  {transferRows.map((r) => (
                    <tr key={r.transferNo}>
                      <td className="px-4 py-2.5 font-mono text-amber-300">{r.transferNo}</td>
                      <td className="px-4 py-2.5 font-mono">{r.fromCode} → {r.toCode}</td>
                      <td className="px-4 py-2.5">{r.status}</td>
                      <td className="px-4 py-2.5 text-right font-mono">
                        {r.totalRequested} / {r.totalDispatched} / {r.totalReceived}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}

            {report === 'stock_movement' && (
              <table className="w-full text-left text-xs">
                <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                  <tr>
                    <th className="px-4 py-2.5">Time</th>
                    <th className="px-4 py-2.5">Loc</th>
                    <th className="px-4 py-2.5">SKU</th>
                    <th className="px-4 py-2.5">Type</th>
                    <th className="px-4 py-2.5 text-right">Delta</th>
                    <th className="px-4 py-2.5">Ref</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-800">
                  {movementRows.map((r, i) => (
                    <tr key={`${r.createdAt}-${i}`}>
                      <td className="px-4 py-2.5 font-mono text-stone-400">{r.createdAt}</td>
                      <td className="px-4 py-2.5 font-mono">{r.locationCode}</td>
                      <td className="px-4 py-2.5 font-mono text-amber-300">{r.sku}</td>
                      <td className="px-4 py-2.5">{r.movementType}</td>
                      <td className="px-4 py-2.5 text-right font-mono">{r.qtyDelta}</td>
                      <td className="px-4 py-2.5 font-mono">{r.referenceNo}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </>
        )}
      </div>
    </div>
  );
};
