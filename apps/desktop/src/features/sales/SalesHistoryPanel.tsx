import React, { useCallback, useEffect, useState } from 'react';
import { Receipt, Search } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import { ReceiptPreviewModal } from '../../components/ReceiptPreviewModal';
import type { SessionDto } from '../../types/phase1';
import type { ReceiptDto, SaleSummaryDto } from '../../types/phase3';
import { formatDateTime } from '../../utils/format';
import { formatPkr } from '../../utils/money';

interface Props {
  session: SessionDto;
}

export const SalesHistoryPanel: React.FC<Props> = ({ session }) => {
  const [sales, setSales] = useState<SaleSummaryDto[]>([]);
  const [total, setTotal] = useState(0);
  const [search, setSearch] = useState('');
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [receipt, setReceipt] = useState<ReceiptDto | null>(null);

  const loadSales = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const page = await api.listSales(session.sessionToken, {
        search: search.trim() || undefined,
        limit: 100,
        offset: 0,
      });
      setSales(page.items);
      setTotal(page.total);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [search, session.sessionToken]);

  useEffect(() => {
    void loadSales();
  }, [loadSales]);

  const openReceipt = async (saleId: string) => {
    setError(null);
    try {
      const rec = await api.getReceipt(session.sessionToken, saleId);
      setReceipt(rec);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-bold text-stone-100">Sales &amp; Invoices ({total})</h2>
          <p className="text-xs text-stone-400">
            Completed invoices at {session.locationCode}. Completed sales are immutable and can be reprinted with duplicate tracking.
          </p>
        </div>

        <div className="relative w-72">
          <Search className="w-3.5 h-3.5 text-stone-400 absolute left-3 top-2.5" />
          <input
            type="text"
            placeholder="Search invoice #, customer, phone..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-lg bg-stone-900 border border-stone-700 pl-8 pr-3 py-2 text-xs text-stone-100"
          />
        </div>
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-2.5 text-sm text-red-200">
          {error}
        </div>
      )}

      <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
        {loading ? (
          <div className="p-6 text-sm text-stone-400">Loading sales...</div>
        ) : sales.length === 0 ? (
          <div className="p-8 text-center text-sm text-stone-400">No sales recorded yet.</div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
              <tr>
                <th className="px-4 py-3">Invoice #</th>
                <th className="px-4 py-3">Date (PKT)</th>
                <th className="px-4 py-3">Cashier</th>
                <th className="px-4 py-3">Customer</th>
                <th className="px-4 py-3">Methods</th>
                <th className="px-4 py-3 text-right">Items</th>
                <th className="px-4 py-3 text-right">Total</th>
                <th className="px-4 py-3 text-right">Receipt</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-stone-800">
              {sales.map((s) => (
                <tr key={s.id} className="hover:bg-stone-800/40">
                  <td className="px-4 py-2.5 font-mono text-amber-300 font-semibold">
                    {s.invoiceNo}
                  </td>
                  <td className="px-4 py-2.5 text-stone-300">{formatDateTime(s.soldAt)}</td>
                  <td className="px-4 py-2.5 text-stone-200">{s.cashierName}</td>
                  <td className="px-4 py-2.5 text-stone-300">{s.customerName ?? 'Walk-in'}</td>
                  <td className="px-4 py-2.5 text-stone-400">{s.paymentMethods.join(', ')}</td>
                  <td className="px-4 py-2.5 text-right font-mono">{s.itemCount}</td>
                  <td className="px-4 py-2.5 text-right font-mono font-bold text-stone-100">
                    {formatPkr(s.totalPaisa)}
                  </td>
                  <td className="px-4 py-2.5 text-right">
                    <button
                      type="button"
                      onClick={() => void openReceipt(s.id)}
                      className="inline-flex items-center gap-1 rounded border border-stone-700 px-2.5 py-1 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
                    >
                      <Receipt className="w-3.5 h-3.5" />
                      {s.printCount > 0 ? `Reprint (${s.printCount})` : 'Receipt'}
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {receipt && (
        <ReceiptPreviewModal
          sessionToken={session.sessionToken}
          receipt={receipt}
          onClose={() => setReceipt(null)}
          onPrinted={() => void loadSales()}
        />
      )}
    </div>
  );
};
