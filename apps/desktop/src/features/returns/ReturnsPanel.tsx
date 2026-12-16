import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { RotateCcw, Search, Trash2 } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import { VariantSearchPicker } from '../../components/VariantSearchPicker';
import { ManagerApprovalModal } from '../auth/ManagerApprovalModal';
import type { SessionDto } from '../../types/phase1';
import type { VariantSearchResultDto } from '../../types/phase2';
import { PAYMENT_METHODS, type PaymentMethod } from '../../types/phase3';
import type { ReturnableSaleDto, SalesReturnSummaryDto } from '../../types/phase4';
import { formatDateTime, newRequestId } from '../../utils/format';
import { formatPkr, paisaToInput } from '../../utils/money';

interface Props {
  session: SessionDto;
}

export const ReturnsPanel: React.FC<Props> = ({ session }) => {
  const needsMgrApproval = !session.permissions.includes('auth.manager_approve');

  const [invoiceQuery, setInvoiceQuery] = useState('');
  const [sale, setSale] = useState<ReturnableSaleDto | null>(null);
  const [returnType, setReturnType] = useState<'RETURN' | 'EXCHANGE'>('RETURN');
  const [reason, setReason] = useState('');
  const [qtyMap, setQtyMap] = useState<Record<string, { qty: number; restock: boolean }>>({});
  const [exchangeLines, setExchangeLines] = useState<
    { variant: VariantSearchResultDto; qty: number }[]
  >([]);
  const [method, setMethod] = useState<PaymentMethod>('CASH');
  const [referenceNo, setReferenceNo] = useState('');
  const [requestId, setRequestId] = useState(() => newRequestId());

  const [history, setHistory] = useState<SalesReturnSummaryDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);
  const [approvalOpen, setApprovalOpen] = useState(false);

  const loadHistory = useCallback(async () => {
    setLoading(true);
    try {
      const page = await api.listSalesReturns(session.sessionToken, 50, 0);
      setHistory(page.items);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [session.sessionToken]);

  useEffect(() => {
    void loadHistory();
  }, [loadHistory]);

  const handleLookup = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setSuccess(null);
    try {
      const found = await api.getReturnableSale(session.sessionToken, invoiceQuery);
      setSale(found);
      const init: Record<string, { qty: number; restock: boolean }> = {};
      for (const l of found.lines) {
        init[l.saleItemId] = { qty: 0, restock: true };
      }
      setQtyMap(init);
      setExchangeLines([]);
      setRequestId(newRequestId());
    } catch (err) {
      setSale(null);
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  const totals = useMemo(() => {
    if (!sale) return { returnCredit: 0, exchangeTotal: 0, diff: 0 };
    let returnCredit = 0;
    for (const l of sale.lines) {
      const q = qtyMap[l.saleItemId]?.qty ?? 0;
      if (q <= 0 || l.remainingQty <= 0) continue;
      if (q === l.remainingQty) {
        returnCredit += l.remainingRefundPaisa;
      } else {
        returnCredit += Math.floor((l.remainingRefundPaisa * q) / l.remainingQty);
      }
    }
    let exchangeTotal = 0;
    if (returnType === 'EXCHANGE') {
      for (const ex of exchangeLines) {
        const unit =
          sale.priceTier === 'WHOLESALE'
            ? ex.variant.wholesalePricePaisa
            : ex.variant.retailPricePaisa;
        exchangeTotal += unit * ex.qty;
      }
    }
    return {
      returnCredit,
      exchangeTotal,
      diff: exchangeTotal - returnCredit,
    };
  }, [exchangeLines, qtyMap, returnType, sale]);

  const executeReturn = async (managerApprovalId?: string) => {
    if (!sale) return;
    const selectedItems = sale.lines
      .filter((l) => (qtyMap[l.saleItemId]?.qty ?? 0) > 0)
      .map((l) => ({
        originalSaleItemId: l.saleItemId,
        qty: qtyMap[l.saleItemId].qty,
        restockFlag: qtyMap[l.saleItemId].restock,
      }));
    if (selectedItems.length === 0) {
      setError('Select at least one item quantity to return.');
      return;
    }

    const refunds =
      returnType === 'RETURN'
        ? [
            {
              method,
              amountPaisa: totals.returnCredit,
              referenceNo: method === 'CASH' ? undefined : referenceNo.trim(),
            },
          ]
        : totals.diff < 0
          ? [
              {
                method,
                amountPaisa: -totals.diff,
                referenceNo: method === 'CASH' ? undefined : referenceNo.trim(),
              },
            ]
          : [];

    const exchangePayments =
      returnType === 'EXCHANGE' && totals.diff > 0
        ? [
            {
              method,
              amountPaisa: totals.diff,
              referenceNo: method === 'CASH' ? undefined : referenceNo.trim(),
            },
          ]
        : [];

    setSubmitting(true);
    setError(null);
    try {
      const created = await api.createSalesReturn(session.sessionToken, {
        clientRequestId: requestId,
        originalSaleId: sale.saleId,
        returnType,
        reason,
        items: selectedItems,
        refunds,
        exchangeItems:
          returnType === 'EXCHANGE'
            ? exchangeLines.map((l) => ({ variantId: l.variant.variantId, qty: l.qty }))
            : [],
        exchangePayments,
        managerApprovalId,
      });
      setSuccess(
        `Processed ${created.returnNo} (${created.returnType})` +
          (created.exchangeInvoiceNo ? ` · Exchange Invoice: ${created.exchangeInvoiceNo}` : ''),
      );
      setSale(null);
      setInvoiceQuery('');
      setReason('');
      setReferenceNo('');
      setRequestId(newRequestId());
      await loadHistory();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (needsMgrApproval) {
      setApprovalOpen(true);
    } else {
      void executeReturn();
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-lg font-bold text-stone-100 flex items-center gap-2">
          <RotateCcw className="w-5 h-5 text-amber-400" />
          Sales Returns &amp; Exchanges ({session.locationCode})
        </h2>
        <p className="text-xs text-stone-400">
          Look up a completed invoice to process partial/full returns or item exchanges with manager approval.
        </p>
      </div>

      <form onSubmit={handleLookup} className="flex gap-2 max-w-md">
        <div className="relative flex-1">
          <Search className="w-3.5 h-3.5 text-stone-400 absolute left-3 top-2.5" />
          <input
            type="text"
            required
            placeholder="Enter Invoice # (e.g. INV-OUT1-000001)"
            value={invoiceQuery}
            onChange={(e) => setInvoiceQuery(e.target.value)}
            className="w-full rounded-lg bg-stone-900 border border-stone-700 pl-8 pr-3 py-2 text-xs text-stone-100 font-mono"
          />
        </div>
        <button
          type="submit"
          className="rounded-lg bg-amber-600 hover:bg-amber-500 px-4 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
        >
          Find Invoice
        </button>
      </form>

      {error && (
        <div className="rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-2.5 text-sm text-red-200">
          {error}
        </div>
      )}
      {success && (
        <div className="rounded-lg border border-emerald-500/40 bg-emerald-950/50 px-4 py-2.5 text-sm text-emerald-200">
          {success}
        </div>
      )}

      {sale && (
        <form
          onSubmit={handleSubmit}
          className="bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-4"
        >
          <div className="flex flex-wrap items-center justify-between gap-3 pb-3 border-b border-stone-800">
            <div>
              <div className="text-sm font-bold text-amber-300 font-mono">{sale.invoiceNo}</div>
              <div className="text-xs text-stone-400">
                Sold {formatDateTime(sale.soldAt)} · Cashier: {sale.cashierName} · Total:{' '}
                {formatPkr(sale.totalPaisa)}
              </div>
            </div>
            <div className="inline-flex rounded-lg border border-stone-700 bg-stone-950 p-0.5 text-xs">
              {(['RETURN', 'EXCHANGE'] as const).map((t) => (
                <button
                  key={t}
                  type="button"
                  onClick={() => setReturnType(t)}
                  className={`px-3 py-1 rounded-md font-semibold cursor-pointer ${
                    returnType === t ? 'bg-amber-600 text-stone-950' : 'text-stone-300'
                  }`}
                >
                  {t}
                </button>
              ))}
            </div>
          </div>

          <table className="w-full text-left text-xs border border-stone-800 rounded-lg overflow-hidden">
            <thead className="bg-stone-950 text-stone-400 uppercase">
              <tr>
                <th className="px-3 py-2">SKU</th>
                <th className="px-3 py-2">Product</th>
                <th className="px-3 py-2 text-right">Sold / Rem</th>
                <th className="px-3 py-2 text-right">Return Qty</th>
                <th className="px-3 py-2 text-center">Restock?</th>
                <th className="px-3 py-2 text-right">Credit</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-stone-800">
              {sale.lines.map((l) => {
                const q = qtyMap[l.saleItemId]?.qty ?? 0;
                const restock = qtyMap[l.saleItemId]?.restock ?? true;
                return (
                  <tr key={l.saleItemId}>
                    <td className="px-3 py-2 font-mono text-amber-300">{l.sku}</td>
                    <td className="px-3 py-2 text-stone-100">{l.productName}</td>
                    <td className="px-3 py-2 text-right font-mono">
                      {l.soldQty} / {l.remainingQty}
                    </td>
                    <td className="px-3 py-2 text-right">
                      <input
                        type="number"
                        min={0}
                        max={l.remainingQty}
                        disabled={l.remainingQty === 0}
                        value={q}
                        onChange={(e) => {
                          const next = Math.min(
                            l.remainingQty,
                            Math.max(0, Number.parseInt(e.target.value, 10) || 0),
                          );
                          setQtyMap((prev) => ({
                            ...prev,
                            [l.saleItemId]: { qty: next, restock },
                          }));
                        }}
                        className="w-20 rounded bg-stone-950 border border-stone-700 px-2 py-1 text-right font-mono text-stone-100"
                      />
                    </td>
                    <td className="px-3 py-2 text-center">
                      <input
                        type="checkbox"
                        checked={restock}
                        onChange={(e) =>
                          setQtyMap((prev) => ({
                            ...prev,
                            [l.saleItemId]: { qty: q, restock: e.target.checked },
                          }))
                        }
                      />
                    </td>
                    <td className="px-3 py-2 text-right font-mono">
                      {formatPkr(
                        q === 0 || l.remainingQty === 0
                          ? 0
                          : q === l.remainingQty
                            ? l.remainingRefundPaisa
                            : Math.floor((l.remainingRefundPaisa * q) / l.remainingQty),
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>

          {returnType === 'EXCHANGE' && (
            <div className="space-y-3 border-t border-stone-800 pt-3">
              <div className="text-xs font-bold uppercase text-amber-400">Replacement Items</div>
              <VariantSearchPicker
                sessionToken={session.sessionToken}
                locationId={session.locationId}
                placeholder="Search replacement SKU..."
                onSelect={(v) =>
                  setExchangeLines((prev) =>
                    prev.some((x) => x.variant.variantId === v.variantId)
                      ? prev.map((x) =>
                          x.variant.variantId === v.variantId ? { ...x, qty: x.qty + 1 } : x,
                        )
                      : [...prev, { variant: v, qty: 1 }],
                  )
                }
              />
              {exchangeLines.length > 0 && (
                <div className="space-y-1.5 text-xs">
                  {exchangeLines.map((ex, idx) => (
                    <div
                      key={ex.variant.variantId}
                      className="flex items-center justify-between bg-stone-950 border border-stone-800 rounded px-3 py-2"
                    >
                      <span>
                        <span className="font-mono text-amber-300 mr-2">{ex.variant.sku}</span>
                        {ex.variant.productName} × {ex.qty}
                      </span>
                      <button
                        type="button"
                        onClick={() =>
                          setExchangeLines((prev) => prev.filter((_, i) => i !== idx))
                        }
                        className="text-red-400 cursor-pointer"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}

          <div className="grid grid-cols-1 md:grid-cols-3 gap-3 border-t border-stone-800 pt-3 text-xs">
            <input
              type="text"
              required
              minLength={3}
              placeholder="Return / exchange reason (min 3 chars)"
              value={reason}
              onChange={(e) => setReason(e.target.value)}
              className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-stone-100"
            />
            {(returnType === 'RETURN' || totals.diff !== 0) && (
              <>
                <select
                  value={method}
                  onChange={(e) => setMethod(e.target.value as PaymentMethod)}
                  className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-stone-100"
                >
                  {PAYMENT_METHODS.map((m) => (
                    <option key={m.code} value={m.code}>
                      {m.label}
                    </option>
                  ))}
                </select>
                {method !== 'CASH' && (
                  <input
                    type="text"
                    required
                    placeholder="Reference / Txn #"
                    value={referenceNo}
                    onChange={(e) => setReferenceNo(e.target.value)}
                    className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-stone-100"
                  />
                )}
              </>
            )}
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 pt-2">
            <div className="text-xs text-stone-300">
              Return Credit: <span className="font-mono font-bold">{formatPkr(totals.returnCredit)}</span>
              {returnType === 'EXCHANGE' && (
                <>
                  {' '}
                  · Replacement: <span className="font-mono font-bold">{formatPkr(totals.exchangeTotal)}</span> ·{' '}
                  {totals.diff > 0
                    ? `Customer Pays: ${formatPkr(totals.diff)}`
                    : totals.diff < 0
                      ? `Refund Due: ${formatPkr(-totals.diff)}`
                      : 'Even Exchange (Rs. 0)'}
                </>
              )}
            </div>
            <button
              type="submit"
              disabled={submitting || totals.returnCredit === 0}
              className="rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-40 px-5 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
            >
              {submitting
                ? 'Processing...'
                : returnType === 'RETURN'
                  ? `Issue Refund (${paisaToInput(totals.returnCredit)} PKR)`
                  : 'Complete Exchange'}
            </button>
          </div>
        </form>
      )}

      {/* History */}
      <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
        <div className="px-4 py-3 border-b border-stone-800 text-xs font-bold uppercase text-stone-400">
          Recent Returns &amp; Exchanges ({history.length})
        </div>
        {loading ? (
          <div className="p-6 text-sm text-stone-400">Loading returns...</div>
        ) : history.length === 0 ? (
          <div className="p-8 text-center text-sm text-stone-400">No returns recorded yet.</div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
              <tr>
                <th className="px-4 py-2.5">Return #</th>
                <th className="px-4 py-2.5">Orig Invoice</th>
                <th className="px-4 py-2.5">Type</th>
                <th className="px-4 py-2.5">Reason</th>
                <th className="px-4 py-2.5 text-right">Refund</th>
                <th className="px-4 py-2.5">Date</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-stone-800">
              {history.map((r) => (
                <tr key={r.id} className="hover:bg-stone-800/40">
                  <td className="px-4 py-2.5 font-mono text-amber-300">{r.returnNo}</td>
                  <td className="px-4 py-2.5 font-mono">{r.originalInvoiceNo}</td>
                  <td className="px-4 py-2.5">
                    {r.returnType}
                    {r.exchangeInvoiceNo ? ` → ${r.exchangeInvoiceNo}` : ''}
                  </td>
                  <td className="px-4 py-2.5 text-stone-300">{r.reason}</td>
                  <td className="px-4 py-2.5 text-right font-mono">{formatPkr(r.refundTotalPaisa)}</td>
                  <td className="px-4 py-2.5 text-stone-400">{formatDateTime(r.returnedAt)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {approvalOpen && sale && (
        <ManagerApprovalModal
          sessionToken={session.sessionToken}
          actionType="POS_RETURN"
          targetEntity="sales_return"
          targetId={sale.saleId}
          title="Manager Approval Required for Return / Exchange"
          description="Authorize this sales return or exchange."
          onApproved={(appr) => {
            setApprovalOpen(false);
            void executeReturn(appr.approvalId);
          }}
          onCancel={() => setApprovalOpen(false)}
        />
      )}
    </div>
  );
};
