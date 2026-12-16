import React, { useCallback, useEffect, useState } from 'react';
import { AlertTriangle, ArrowLeftRight, BarChart3, Banknote, RefreshCw, TrendingUp } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { LocationDto, SessionDto } from '../../types/phase1';
import type { AdminDashboardDto } from '../../types/phase5';
import { formatPkr } from '../../utils/money';

interface Props {
  session: SessionDto;
}

export const AdminDashboardPanel: React.FC<Props> = ({ session }) => {
  const [locations, setLocations] = useState<LocationDto[]>([]);
  const [locationId, setLocationId] = useState('');
  const [data, setData] = useState<AdminDashboardDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [locs, dash] = await Promise.all([
        api.listLocations(session.sessionToken),
        api.getAdminDashboard(session.sessionToken, locationId || undefined),
      ]);
      setLocations(locs);
      setData(dash);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [locationId, session.sessionToken]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-bold text-stone-100 flex items-center gap-2">
            <BarChart3 className="w-5 h-5 text-amber-400" />
            Admin Dashboard
          </h2>
          <p className="text-xs text-stone-400">
            Live offline-ready KPIs across sales, gross profit, expenses, cash drawer, and stock alerts.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <select
            value={locationId}
            onChange={(e) => setLocationId(e.target.value)}
            className="rounded-lg bg-stone-900 border border-stone-700 px-3 py-1.5 text-xs text-stone-100"
          >
            <option value="">All Locations</option>
            {locations.map((l) => (
              <option key={l.id} value={l.id}>
                [{l.code}] {l.name}
              </option>
            ))}
          </select>
          <button
            type="button"
            onClick={() => void loadData()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-stone-700 bg-stone-900 px-3 py-1.5 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" /> Refresh
          </button>
        </div>
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-2.5 text-sm text-red-200">
          {error}
        </div>
      )}

      {loading || !data ? (
        <div className="text-sm text-stone-400">Loading dashboard metrics...</div>
      ) : (
        <>
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
            <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
              <div className="text-xs text-stone-400 uppercase">Today&apos;s Sales</div>
              <div className="text-xl font-bold font-mono text-amber-300 mt-1">
                {formatPkr(data.todaySalesPaisa)}
              </div>
              <div className="text-[11px] text-stone-400 mt-1">{data.todayInvoices} invoices</div>
            </div>

            <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
              <div className="text-xs text-stone-400 uppercase">Month-to-Date Sales</div>
              <div className="text-xl font-bold font-mono text-stone-100 mt-1">
                {formatPkr(data.monthSalesPaisa)}
              </div>
              <div className="text-[11px] text-stone-400 mt-1">
                Returns: {formatPkr(data.monthReturnsPaisa)} · Expenses: {formatPkr(data.monthExpensesPaisa)}
              </div>
            </div>

            {data.monthGrossProfitPaisa !== null && (
              <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
                <div className="text-xs text-stone-400 uppercase flex items-center gap-1">
                  <TrendingUp className="w-3.5 h-3.5 text-emerald-400" /> Month Gross Profit
                </div>
                <div className="text-xl font-bold font-mono text-emerald-400 mt-1">
                  {formatPkr(data.monthGrossProfitPaisa)}
                </div>
                <div className="text-[11px] text-stone-400 mt-1">Net revenue minus net COGS</div>
              </div>
            )}

            <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
              <div className="text-xs text-stone-400 uppercase flex items-center gap-1">
                <Banknote className="w-3.5 h-3.5 text-amber-400" /> Open Drawer Cash
              </div>
              <div className="text-xl font-bold font-mono text-stone-100 mt-1">
                {data.openShiftExpectedCashPaisa !== null
                  ? formatPkr(data.openShiftExpectedCashPaisa)
                  : 'Shift Closed'}
              </div>
              <div className="text-[11px] text-stone-400 mt-1 flex items-center gap-3">
                <span className="inline-flex items-center gap-1 text-amber-400">
                  <AlertTriangle className="w-3 h-3" /> {data.lowStockCount} low stock
                </span>
                <span className="inline-flex items-center gap-1 text-sky-400">
                  <ArrowLeftRight className="w-3 h-3" /> {data.openTransfersCount} open transfers
                </span>
              </div>
            </div>
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
            <div className="bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-3">
              <h3 className="text-sm font-bold text-stone-100">Last 7 Days Sales</h3>
              {data.last7Days.length === 0 ? (
                <div className="text-xs text-stone-500">No sales in the last 7 days.</div>
              ) : (
                <div className="space-y-2">
                  {data.last7Days.map((d) => {
                    const max = Math.max(...data.last7Days.map((x) => x.netSalesPaisa), 1);
                    const pct = Math.max(4, Math.round((d.netSalesPaisa * 100) / max));
                    return (
                      <div key={d.date} className="text-xs space-y-1">
                        <div className="flex justify-between text-stone-300">
                          <span className="font-mono">{d.date}</span>
                          <span className="font-mono">
                            {formatPkr(d.netSalesPaisa)} ({d.invoiceCount})
                          </span>
                        </div>
                        <div className="h-2 rounded bg-stone-950 overflow-hidden">
                          <div
                            className="h-full bg-amber-600 rounded"
                            style={{ width: `${pct}%` }}
                          />
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>

            <div className="bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-3">
              <h3 className="text-sm font-bold text-stone-100">Top Selling SKUs (This Month)</h3>
              {data.topSkus.length === 0 ? (
                <div className="text-xs text-stone-500">No SKU sales recorded this month yet.</div>
              ) : (
                <table className="w-full text-left text-xs">
                  <thead className="text-stone-400 uppercase border-b border-stone-800">
                    <tr>
                      <th className="py-2">SKU</th>
                      <th className="py-2">Product</th>
                      <th className="py-2 text-right">Units</th>
                      <th className="py-2 text-right">Revenue</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-stone-800">
                    {data.topSkus.map((s) => (
                      <tr key={s.sku}>
                        <td className="py-2 font-mono text-amber-300">{s.sku}</td>
                        <td className="py-2 text-stone-200">{s.productName}</td>
                        <td className="py-2 text-right font-mono">{s.unitsSold}</td>
                        <td className="py-2 text-right font-mono">{formatPkr(s.netSalesPaisa)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
          </div>
        </>
      )}
    </div>
  );
};
