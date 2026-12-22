import React, { useCallback, useEffect, useState } from 'react';
import { AlertTriangle, Building2, CheckCircle2, ClipboardCheck, History, Package, PlusCircle, Search, Trash2 } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import { VariantSearchPicker } from '../../components/VariantSearchPicker';
import { ManagerApprovalModal } from '../auth/ManagerApprovalModal';
import type { LocationDto, SessionDto } from '../../types/phase1';
import type {
  CrossBranchSkuDto,
  LedgerVerificationDto,
  MovementDto,
  StockLevelDto,
  StockLevelPage,
  VariantSearchResultDto,
} from '../../types/phase2';
import { formatPkr } from '../../utils/money';

interface Props {
  session: SessionDto;
}

type SubTab = 'levels' | 'cross' | 'adjust' | 'movements';

const REASONS = [
  { code: 'OPENING_STOCK', label: 'Opening Stock' },
  { code: 'COUNT_VARIANCE', label: 'Count Variance' },
  { code: 'DAMAGE', label: 'Damage' },
  { code: 'SHRINKAGE', label: 'Shrinkage / Loss' },
  { code: 'SAMPLE', label: 'Sample / Display' },
  { code: 'FOUND', label: 'Found Stock' },
  { code: 'OTHER', label: 'Other' },
];

export const InventoryPanel: React.FC<Props> = ({ session }) => {
  const canAdjust = session.permissions.includes('inventory.adjust');
  const needsApproval = !session.permissions.includes('auth.manager_approve');

  const [subTab, setSubTab] = useState<SubTab>('levels');
  const [locations, setLocations] = useState<LocationDto[]>([]);
  const [locationId, setLocationId] = useState<string>(session.locationId);
  const [search, setSearch] = useState('');
  const [lowStockOnly, setLowStockOnly] = useState(false);
  const [includeZero, setIncludeZero] = useState(false);

  const [stockPage, setStockPage] = useState<StockLevelPage | null>(null);
  const [crossRows, setCrossRows] = useState<CrossBranchSkuDto[]>([]);
  const [crossSource, setCrossSource] = useState<'HUB_POSTGRES' | 'LOCAL_OFFLINE'>('LOCAL_OFFLINE');
  const [onlyOutOfStockHere, setOnlyOutOfStockHere] = useState(true);
  const [movements, setMovements] = useState<MovementDto[]>([]);
  const [movementTotal, setMovementTotal] = useState(0);
  const [verification, setVerification] = useState<LedgerVerificationDto | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);

  // Adjustment builder
  const [reasonCode, setReasonCode] = useState('OPENING_STOCK');
  const [adjNotes, setAdjNotes] = useState('');
  const [adjLines, setAdjLines] = useState<
    { variant: VariantSearchResultDto; qtyDelta: number }[]
  >([]);
  const [submittingAdj, setSubmittingAdj] = useState(false);
  const [approvalModalOpen, setApprovalModalOpen] = useState(false);

  const loadLocations = useCallback(async () => {
    try {
      const list = await api.listLocations(session.sessionToken);
      setLocations(list);
    } catch {
      // Handled by main fetch
    }
  }, [session.sessionToken]);

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      if (subTab === 'levels') {
        const page = await api.listStockLevels(session.sessionToken, {
          locationId: locationId || undefined,
          search: search.trim() || undefined,
          lowStockOnly,
          includeZero,
          limit: 150,
          offset: 0,
        });
        setStockPage(page);
      } else if (subTab === 'cross') {
        const res = await api.getHubStockAvailability(session.sessionToken, {
          search: search.trim() || undefined,
          onlyOutOfStockHere,
          limit: 100,
        });
        setCrossRows(res.items);
        setCrossSource(res.source);
      } else if (subTab === 'movements') {
        const page = await api.listMovements(session.sessionToken, {
          locationId: locationId || undefined,
          search: search.trim() || undefined,
          limit: 100,
          offset: 0,
        });
        setMovements(page.items);
        setMovementTotal(page.total);
      }
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [includeZero, locationId, lowStockOnly, onlyOutOfStockHere, search, session.sessionToken, subTab]);

  useEffect(() => {
    void loadLocations();
  }, [loadLocations]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const handleVerifyLedger = async () => {
    setError(null);
    try {
      const res = await api.verifyInventoryLedger(session.sessionToken);
      setVerification(res);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  const addAdjVariant = (variant: VariantSearchResultDto) => {
    setAdjLines((prev) => {
      if (prev.some((l) => l.variant.variantId === variant.variantId)) {
        return prev;
      }
      return [...prev, { variant, qtyDelta: 1 }];
    });
  };

  const submitAdjustment = async (managerApprovalId?: string) => {
    setSubmittingAdj(true);
    setError(null);
    setSuccess(null);
    try {
      const res = await api.createAdjustment(session.sessionToken, {
        reasonCode,
        notes: adjNotes,
        items: adjLines.map((l) => ({ variantId: l.variant.variantId, qtyDelta: l.qtyDelta })),
        managerApprovalId,
      });
      setSuccess(`Saved adjustment ${res.adjustmentNo} (${res.itemCount} SKU lines).`);
      setAdjLines([]);
      setAdjNotes('');
      setSubTab('levels');
      setLocationId(session.locationId);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSubmittingAdj(false);
    }
  };

  const handleAdjFormSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (needsApproval) {
      setApprovalModalOpen(true);
    } else {
      void submitAdjustment();
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-bold text-stone-100">Location Inventory &amp; Stock Ledger</h2>
          <p className="text-xs text-stone-400">
            Separate balances per factory, warehouse, and outlet, backed by an immutable movement ledger.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => void handleVerifyLedger()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-stone-700 bg-stone-900 hover:bg-stone-800 px-3 py-1.5 text-xs font-semibold text-stone-200 cursor-pointer"
          >
            <ClipboardCheck className="w-3.5 h-3.5 text-emerald-400" />
            Verify Ledger Integrity
          </button>
        </div>
      </div>

      {/* Sub-navigation */}
      <div className="flex flex-wrap gap-2 border-b border-stone-800 pb-3">
        <button
          type="button"
          onClick={() => setSubTab('levels')}
          className={`inline-flex items-center gap-1.5 rounded-lg px-3.5 py-2 text-xs font-semibold cursor-pointer ${
            subTab === 'levels'
              ? 'bg-amber-600 text-stone-950'
              : 'bg-stone-900 border border-stone-800 text-stone-300 hover:bg-stone-800'
          }`}
        >
          <Package className="w-3.5 h-3.5" /> Stock Levels
        </button>
        <button
          type="button"
          onClick={() => setSubTab('cross')}
          className={`inline-flex items-center gap-1.5 rounded-lg px-3.5 py-2 text-xs font-semibold cursor-pointer ${
            subTab === 'cross'
              ? 'bg-amber-600 text-stone-950'
              : 'bg-stone-900 border border-stone-800 text-stone-300 hover:bg-stone-800'
          }`}
        >
          <Building2 className="w-3.5 h-3.5" /> Cross-Branch Stock
        </button>
        {canAdjust && (
          <button
            type="button"
            onClick={() => {
              setError(null);
              setSuccess(null);
              setSubTab('adjust');
            }}
            className={`inline-flex items-center gap-1.5 rounded-lg px-3.5 py-2 text-xs font-semibold cursor-pointer ${
              subTab === 'adjust'
                ? 'bg-amber-600 text-stone-950'
                : 'bg-stone-900 border border-stone-800 text-stone-300 hover:bg-stone-800'
            }`}
          >
            <PlusCircle className="w-3.5 h-3.5" /> Stock Adjustment ({session.locationCode})
          </button>
        )}
        <button
          type="button"
          onClick={() => setSubTab('movements')}
          className={`inline-flex items-center gap-1.5 rounded-lg px-3.5 py-2 text-xs font-semibold cursor-pointer ${
            subTab === 'movements'
              ? 'bg-amber-600 text-stone-950'
              : 'bg-stone-900 border border-stone-800 text-stone-300 hover:bg-stone-800'
          }`}
        >
          <History className="w-3.5 h-3.5" /> Movement Ledger
        </button>
      </div>

      {verification && (
        <div
          className={`rounded-lg border px-4 py-2.5 text-xs flex items-center justify-between ${
            verification.mismatches.length === 0
              ? 'border-emerald-500/40 bg-emerald-950/40 text-emerald-200'
              : 'border-red-500/40 bg-red-950/50 text-red-200'
          }`}
        >
          <span className="inline-flex items-center gap-2">
            <CheckCircle2 className="w-4 h-4" />
            Ledger verified: {verification.movementCount} movements across {verification.balanceRows}{' '}
            balance rows — {verification.mismatches.length} mismatches.
          </span>
          <button
            type="button"
            onClick={() => setVerification(null)}
            className="underline cursor-pointer"
          >
            Dismiss
          </button>
        </div>
      )}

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

      {subTab !== 'adjust' && (
        <div className="flex flex-wrap items-center gap-3">
          {subTab !== 'cross' && (
            <select
              value={locationId}
              onChange={(e) => setLocationId(e.target.value)}
              className="rounded-lg bg-stone-900 border border-stone-700 px-3 py-2 text-xs text-stone-100"
            >
              <option value="">All Locations</option>
              {locations.map((l) => (
                <option key={l.id} value={l.id}>
                  [{l.code}] {l.name}
                </option>
              ))}
            </select>
          )}

          <div className="relative flex-1 min-w-[220px] max-w-sm">
            <Search className="w-3.5 h-3.5 text-stone-400 absolute left-3 top-2.5" />
            <input
              type="text"
              placeholder="Filter SKU, product, size, colour..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="w-full rounded-lg bg-stone-900 border border-stone-700 pl-8 pr-3 py-2 text-xs text-stone-100"
            />
          </div>

          {subTab === 'cross' && (
            <div className="flex flex-wrap items-center gap-3">
              <label className="flex items-center gap-1.5 text-xs text-amber-300 cursor-pointer">
                <input
                  type="checkbox"
                  checked={onlyOutOfStockHere}
                  onChange={(e) => setOnlyOutOfStockHere(e.target.checked)}
                />
                Only out-of-stock at {session.locationCode}
              </label>
              <span
                className={`rounded px-2 py-0.5 text-[11px] font-semibold border ${
                  crossSource === 'HUB_POSTGRES'
                    ? 'bg-emerald-950/60 border-emerald-700/60 text-emerald-300'
                    : 'bg-stone-900 border-stone-700 text-stone-300'
                }`}
              >
                {crossSource === 'HUB_POSTGRES'
                  ? 'LIVE HUB (PostgreSQL)'
                  : 'LOCAL (Offline)'}
              </span>
              <button
                type="button"
                onClick={() => void loadData()}
                className="rounded border border-stone-700 px-2.5 py-1 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
              >
                Refresh
              </button>
            </div>
          )}
          {subTab === 'levels' && (
            <>
              <label className="flex items-center gap-1.5 text-xs text-stone-300 cursor-pointer">
                <input
                  type="checkbox"
                  checked={lowStockOnly}
                  onChange={(e) => setLowStockOnly(e.target.checked)}
                />
                Low-stock alerts only
              </label>
              <label className="flex items-center gap-1.5 text-xs text-stone-400 cursor-pointer">
                <input
                  type="checkbox"
                  checked={includeZero}
                  onChange={(e) => setIncludeZero(e.target.checked)}
                />
                Include zero stock
              </label>
            </>
          )}
        </div>
      )}

      {subTab === 'cross' && (
        <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
          {loading ? (
            <div className="p-6 text-sm text-stone-400">Checking cross-branch availability...</div>
          ) : crossRows.length === 0 ? (
            <div className="p-8 text-center text-sm text-stone-400">
              {onlyOutOfStockHere
                ? `No out-of-stock SKUs at ${session.locationCode} matching your filter.`
                : 'No matching SKUs found.'}
            </div>
          ) : (
            <table className="w-full text-left text-xs">
              <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                <tr>
                  <th className="px-4 py-3">SKU</th>
                  <th className="px-4 py-3">Product</th>
                  <th className="px-4 py-3">Variant</th>
                  <th className="px-4 py-3 text-right">Here ({session.locationCode})</th>
                  <th className="px-4 py-3 text-right">Network Total</th>
                  <th className="px-4 py-3">Availability Across Industry / Warehouses / Outlets</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-stone-800">
                {crossRows.map((row) => (
                  <tr key={row.variantId} className="hover:bg-stone-800/40">
                    <td className="px-4 py-3 font-mono text-amber-300">{row.sku}</td>
                    <td className="px-4 py-3 font-semibold text-stone-100">{row.productName}</td>
                    <td className="px-4 py-3 text-stone-300">
                      {[row.size, row.colour].filter(Boolean).join(' / ') || '—'}
                    </td>
                    <td className="px-4 py-3 text-right font-mono font-bold text-stone-200">
                      <span className={row.currentLocationOnHand <= 0 ? 'text-red-400' : 'text-emerald-300'}>
                        {row.currentLocationOnHand}
                      </span>
                    </td>
                    <td className="px-4 py-3 text-right font-mono text-stone-200">
                      {row.totalNetworkOnHand}
                    </td>
                    <td className="px-4 py-3">
                      <div className="flex flex-wrap gap-1.5">
                        {row.locations.map((cell) => (
                          <span
                            key={cell.locationId}
                            className={`rounded px-2 py-0.5 text-[11px] font-mono border ${
                              cell.onHandQty > 0
                                ? 'bg-emerald-950/60 border-emerald-700/60 text-emerald-300'
                                : 'bg-stone-950 border-stone-800 text-stone-500'
                            }`}
                            title={`${cell.locationName} (${cell.locationType})`}
                          >
                            {cell.locationCode}: {cell.onHandQty}
                            {cell.inTransitQty > 0 ? ` (+${cell.inTransitQty} transit)` : ''}
                          </span>
                        ))}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      )}

      {subTab === 'levels' && stockPage && (
        <>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
            <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
              <div className="text-xs text-stone-400 uppercase">Total On-Hand Units</div>
              <div className="text-xl font-bold text-stone-100 mt-1 font-mono">
                {stockPage.totalOnHand}
              </div>
            </div>
            <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
              <div className="text-xs text-stone-400 uppercase">In-Transit Units</div>
              <div className="text-xl font-bold text-amber-400 mt-1 font-mono">
                {stockPage.totalInTransit}
              </div>
            </div>
            {stockPage.totalValuePaisa !== null && (
              <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
                <div className="text-xs text-stone-400 uppercase">Stock Cost Valuation</div>
                <div className="text-xl font-bold text-emerald-400 mt-1">
                  {formatPkr(stockPage.totalValuePaisa)}
                </div>
              </div>
            )}
          </div>

          <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
            {loading ? (
              <div className="p-6 text-sm text-stone-400">Loading stock levels...</div>
            ) : stockPage.items.length === 0 ? (
              <div className="p-8 text-center text-sm text-stone-400">
                No stock records match this filter. Use <span className="text-amber-400 font-semibold">Stock Adjustment</span> to record opening stock.
              </div>
            ) : (
              <table className="w-full text-left text-xs">
                <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                  <tr>
                    <th className="px-4 py-3">Location</th>
                    <th className="px-4 py-3">SKU</th>
                    <th className="px-4 py-3">Product</th>
                    <th className="px-4 py-3">Size / Colour</th>
                    <th className="px-4 py-3 text-right">On Hand</th>
                    <th className="px-4 py-3 text-right">In Transit</th>
                    <th className="px-4 py-3 text-right">Reorder</th>
                    {stockPage.totalValuePaisa !== null && (
                      <th className="px-4 py-3 text-right">Valuation</th>
                    )}
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-800">
                  {stockPage.items.map((row: StockLevelDto) => (
                    <tr key={`${row.locationId}-${row.variantId}`} className="hover:bg-stone-800/40">
                      <td className="px-4 py-2.5 text-stone-300 font-mono">{row.locationCode}</td>
                      <td className="px-4 py-2.5 font-mono text-amber-300">{row.sku}</td>
                      <td className="px-4 py-2.5 text-stone-100">{row.productName}</td>
                      <td className="px-4 py-2.5 text-stone-400">
                        {[row.size, row.colour].filter(Boolean).join(' / ') || '—'}
                      </td>
                      <td className="px-4 py-2.5 text-right font-mono font-bold text-stone-100">
                        {row.onHandQty}
                        {row.isLowStock && (
                          <span
                            title="At or below reorder level"
                            className="ml-1.5 inline-flex items-center text-amber-400"
                          >
                            <AlertTriangle className="w-3.5 h-3.5" />
                          </span>
                        )}
                      </td>
                      <td className="px-4 py-2.5 text-right font-mono text-amber-300">
                        {row.inTransitQty}
                      </td>
                      <td className="px-4 py-2.5 text-right font-mono text-stone-400">
                        {row.reorderLevel}
                      </td>
                      {stockPage.totalValuePaisa !== null && (
                        <td className="px-4 py-2.5 text-right text-stone-200">
                          {row.stockValuePaisa !== null ? formatPkr(row.stockValuePaisa) : '—'}
                        </td>
                      )}
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        </>
      )}

      {subTab === 'adjust' && canAdjust && (
        <form
          onSubmit={handleAdjFormSubmit}
          className="bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-4"
        >
          <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
            <div>
              <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                Location (Current Session)
              </label>
              <div className="rounded-lg bg-stone-950 border border-stone-800 px-3 py-2 text-sm text-amber-300 font-mono">
                [{session.locationCode}] {session.locationName}
              </div>
            </div>
            <div>
              <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                Reason
              </label>
              <select
                value={reasonCode}
                onChange={(e) => setReasonCode(e.target.value)}
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
              >
                {REASONS.map((r) => (
                  <option key={r.code} value={r.code}>
                    {r.label}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                Notes (required, min 3 chars)
              </label>
              <input
                type="text"
                required
                minLength={3}
                placeholder="e.g. Initial factory leather count"
                value={adjNotes}
                onChange={(e) => setAdjNotes(e.target.value)}
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
              />
            </div>
          </div>

          <div>
            <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
              Add SKU to Adjustment
            </label>
            <VariantSearchPicker
              sessionToken={session.sessionToken}
              locationId={session.locationId}
              onSelect={addAdjVariant}
            />
          </div>

          {adjLines.length > 0 && (
            <table className="w-full text-left text-xs border border-stone-800 rounded-lg overflow-hidden">
              <thead className="bg-stone-950 text-stone-400 uppercase">
                <tr>
                  <th className="px-3 py-2">SKU</th>
                  <th className="px-3 py-2">Product</th>
                  <th className="px-3 py-2 text-right">Current On Hand</th>
                  <th className="px-3 py-2 text-right">Qty Delta (+/-)</th>
                  <th className="px-3 py-2 text-right">New Balance</th>
                  <th className="px-3 py-2"></th>
                </tr>
              </thead>
              <tbody className="divide-y divide-stone-800">
                {adjLines.map((line, idx) => (
                  <tr key={line.variant.variantId}>
                    <td className="px-3 py-2 font-mono text-amber-300">{line.variant.sku}</td>
                    <td className="px-3 py-2 text-stone-100">
                      {line.variant.productName}{' '}
                      <span className="text-stone-400">
                        {[line.variant.size, line.variant.colour].filter(Boolean).join('/')}
                      </span>
                    </td>
                    <td className="px-3 py-2 text-right font-mono text-stone-300">
                      {line.variant.onHandQty}
                    </td>
                    <td className="px-3 py-2 text-right">
                      <input
                        type="number"
                        value={line.qtyDelta}
                        onChange={(e) => {
                          const val = Number.parseInt(e.target.value, 10) || 0;
                          setAdjLines((prev) =>
                            prev.map((l, i) => (i === idx ? { ...l, qtyDelta: val } : l)),
                          );
                        }}
                        className="w-24 rounded bg-stone-950 border border-stone-700 px-2 py-1 text-right font-mono text-stone-100"
                      />
                    </td>
                    <td className="px-3 py-2 text-right font-mono text-stone-200">
                      {line.variant.onHandQty + line.qtyDelta}
                    </td>
                    <td className="px-3 py-2 text-right">
                      <button
                        type="button"
                        onClick={() =>
                          setAdjLines((prev) => prev.filter((_, i) => i !== idx))
                        }
                        className="text-red-400 hover:text-red-300 cursor-pointer"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}

          <div className="flex items-center justify-between pt-2">
            <span className="text-xs text-stone-400">
              {needsApproval
                ? 'Manager approval will be requested on submit.'
                : 'Your role has manager approval authority.'}
            </span>
            <button
              type="submit"
              disabled={submittingAdj || adjLines.length === 0}
              className="rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-5 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
            >
              {submittingAdj ? 'Posting...' : 'Post Stock Adjustment'}
            </button>
          </div>
        </form>
      )}

      {subTab === 'movements' && (
        <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
          {loading ? (
            <div className="p-6 text-sm text-stone-400">Loading movement ledger...</div>
          ) : movements.length === 0 ? (
            <div className="p-6 text-sm text-stone-400">
              No stock movements recorded yet ({movementTotal} total).
            </div>
          ) : (
            <table className="w-full text-left text-xs">
              <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                <tr>
                  <th className="px-3.5 py-2.5">Time (UTC)</th>
                  <th className="px-3.5 py-2.5">Loc</th>
                  <th className="px-3.5 py-2.5">SKU</th>
                  <th className="px-3.5 py-2.5">Type</th>
                  <th className="px-3.5 py-2.5">Bucket</th>
                  <th className="px-3.5 py-2.5 text-right">Delta</th>
                  <th className="px-3.5 py-2.5">Ref</th>
                  <th className="px-3.5 py-2.5">By</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-stone-800">
                {movements.map((m) => (
                  <tr key={m.id} className="hover:bg-stone-800/40">
                    <td className="px-3.5 py-2 font-mono text-stone-400">{m.createdAt}</td>
                    <td className="px-3.5 py-2 font-mono text-stone-300">{m.locationCode}</td>
                    <td className="px-3.5 py-2 font-mono text-amber-300">{m.sku}</td>
                    <td className="px-3.5 py-2 text-stone-200">{m.movementType}</td>
                    <td className="px-3.5 py-2 text-stone-400">{m.bucket}</td>
                    <td
                      className={`px-3.5 py-2 text-right font-mono font-bold ${
                        m.qtyDelta > 0 ? 'text-emerald-400' : 'text-red-400'
                      }`}
                    >
                      {m.qtyDelta > 0 ? `+${m.qtyDelta}` : m.qtyDelta}
                    </td>
                    <td className="px-3.5 py-2 font-mono text-stone-300">{m.referenceNo || '—'}</td>
                    <td className="px-3.5 py-2 text-stone-400">{m.createdByName}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      )}

      {approvalModalOpen && (
        <ManagerApprovalModal
          sessionToken={session.sessionToken}
          actionType="STOCK_ADJUSTMENT"
          targetEntity="stock_adjustment"
          targetId="pending"
          title="Manager Approval Required for Stock Adjustment"
          description="Authorize this stock adjustment. Single-use approval will be recorded in audit_logs."
          onApproved={(appr) => {
            setApprovalModalOpen(false);
            void submitAdjustment(appr.approvalId);
          }}
          onCancel={() => setApprovalModalOpen(false)}
        />
      )}
    </div>
  );
};
