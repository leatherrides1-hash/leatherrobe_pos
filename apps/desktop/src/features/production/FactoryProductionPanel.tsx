import React, { useCallback, useEffect, useState } from 'react';
import { Factory, Plus, Trash2 } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import { VariantSearchPicker } from '../../components/VariantSearchPicker';
import type { SessionDto } from '../../types/phase1';
import type { VariantSearchResultDto } from '../../types/phase2';
import type { EmployeeDto, ProductionBatchSummaryDto } from '../../types/phase4';
import { formatDateTime } from '../../utils/format';
import { formatPkr, paisaToInput, parsePkrToPaisa } from '../../utils/money';

interface Props {
  session: SessionDto;
}

export const FactoryProductionPanel: React.FC<Props> = ({ session }) => {
  const canManage = session.permissions.includes('production.manage');
  const canViewCost = session.permissions.includes('catalog.view_cost');
  const isFactory = session.locationType === 'FACTORY';

  const [batches, setBatches] = useState<ProductionBatchSummaryDto[]>([]);
  const [workers, setWorkers] = useState<EmployeeDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);

  // Batch builder
  const [workerId, setWorkerId] = useState('');
  const [notes, setNotes] = useState('');
  const [lines, setLines] = useState<
    { variant: VariantSearchResultDto; qty: number; costStr: string }[]
  >([]);
  const [submitting, setSubmitting] = useState(false);

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [page, emps] = await Promise.all([
        api.listProductionBatches(session.sessionToken, 50, 0),
        api.listEmployees(session.sessionToken, { includeInactive: false }).catch(() => []),
      ]);
      setBatches(page.items);
      setWorkers(emps);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [session.sessionToken]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const addVariant = (variant: VariantSearchResultDto) => {
    setLines((prev) =>
      prev.some((l) => l.variant.variantId === variant.variantId)
        ? prev
        : [
            ...prev,
            {
              variant,
              qty: 1,
              costStr:
                variant.costPricePaisa !== null ? paisaToInput(variant.costPricePaisa) : '',
            },
          ],
    );
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setSuccess(null);
    const items = [];
    for (const line of lines) {
      let costPaisa: number | undefined;
      if (canViewCost && line.costStr.trim()) {
        const parsed = parsePkrToPaisa(line.costStr);
        if (parsed === null) {
          setError(`Invalid unit cost for SKU ${line.variant.sku}.`);
          return;
        }
        costPaisa = parsed;
      }
      items.push({
        variantId: line.variant.variantId,
        qty: line.qty,
        unitCostPaisa: costPaisa,
      });
    }

    setSubmitting(true);
    try {
      const created = await api.recordProduction(session.sessionToken, {
        workerEmployeeId: workerId || undefined,
        notes,
        items,
      });
      setSuccess(
        `Recorded production batch ${created.summary.batchNo} (${created.summary.totalUnits} units added to ${session.locationCode}).`,
      );
      setLines([]);
      setNotes('');
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-lg font-bold text-stone-100 flex items-center gap-2">
          <Factory className="w-5 h-5 text-amber-400" />
          Factory Production Intake
        </h2>
        <p className="text-xs text-stone-400">
          Record finished leather products made by in-house workers directly into Factory stock.
        </p>
      </div>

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

      {canManage && (
        <div className="bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-4">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-bold text-stone-100 flex items-center gap-1.5">
              <Plus className="w-4 h-4 text-amber-400" />
              Record Finished Production Batch
            </h3>
            {!isFactory && (
              <span className="text-xs text-amber-400">
                Sign in to a FACTORY location (e.g. FAC-01) to record production intake.
              </span>
            )}
          </div>

          {isFactory && (
            <form onSubmit={handleSubmit} className="space-y-4">
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    Master / Worker (optional)
                  </label>
                  <select
                    value={workerId}
                    onChange={(e) => setWorkerId(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  >
                    <option value="">— General Factory Batch —</option>
                    {workers.map((w) => (
                      <option key={w.id} value={w.id}>
                        [{w.employeeCode}] {w.fullName} ({w.designation})
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    Batch Notes
                  </label>
                  <input
                    type="text"
                    placeholder="e.g. Lambskin batch #14, stitching complete"
                    value={notes}
                    onChange={(e) => setNotes(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  />
                </div>
              </div>

              <VariantSearchPicker
                sessionToken={session.sessionToken}
                locationId={session.locationId}
                placeholder="Add produced SKU by code, name, size, or colour..."
                onSelect={addVariant}
              />

              {lines.length > 0 && (
                <table className="w-full text-left text-xs border border-stone-800 rounded-lg overflow-hidden">
                  <thead className="bg-stone-950 text-stone-400 uppercase">
                    <tr>
                      <th className="px-3 py-2">SKU</th>
                      <th className="px-3 py-2">Product</th>
                      <th className="px-3 py-2 text-right">Qty Made</th>
                      {canViewCost && <th className="px-3 py-2 text-right">Unit Cost (PKR)</th>}
                      <th className="px-3 py-2"></th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-stone-800">
                    {lines.map((l, idx) => (
                      <tr key={l.variant.variantId}>
                        <td className="px-3 py-2 font-mono text-amber-300">{l.variant.sku}</td>
                        <td className="px-3 py-2 text-stone-100">{l.variant.productName}</td>
                        <td className="px-3 py-2 text-right">
                          <input
                            type="number"
                            min={1}
                            value={l.qty}
                            onChange={(e) => {
                              const qty = Math.max(1, Number.parseInt(e.target.value, 10) || 1);
                              setLines((prev) =>
                                prev.map((row, i) => (i === idx ? { ...row, qty } : row)),
                              );
                            }}
                            className="w-20 rounded bg-stone-950 border border-stone-700 px-2 py-1 text-right font-mono text-stone-100"
                          />
                        </td>
                        {canViewCost && (
                          <td className="px-3 py-2 text-right">
                            <input
                              type="text"
                              value={l.costStr}
                              onChange={(e) =>
                                setLines((prev) =>
                                  prev.map((row, i) =>
                                    i === idx ? { ...row, costStr: e.target.value } : row,
                                  ),
                                )
                              }
                              className="w-24 rounded bg-stone-950 border border-stone-700 px-2 py-1 text-right font-mono text-stone-100"
                            />
                          </td>
                        )}
                        <td className="px-3 py-2 text-right">
                          <button
                            type="button"
                            onClick={() => setLines((prev) => prev.filter((_, i) => i !== idx))}
                            className="text-red-400 cursor-pointer"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}

              <div className="flex justify-end">
                <button
                  type="submit"
                  disabled={submitting || lines.length === 0}
                  className="rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-5 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
                >
                  {submitting ? 'Recording...' : 'Add Production to Factory Stock'}
                </button>
              </div>
            </form>
          )}
        </div>
      )}

      {/* Batch history */}
      <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
        <div className="px-4 py-3 border-b border-stone-800 text-xs font-bold uppercase text-stone-400">
          Production Batches ({batches.length})
        </div>
        {loading ? (
          <div className="p-6 text-sm text-stone-400">Loading production batches...</div>
        ) : batches.length === 0 ? (
          <div className="p-8 text-center text-sm text-stone-400">No production batches recorded yet.</div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
              <tr>
                <th className="px-4 py-2.5">Batch #</th>
                <th className="px-4 py-2.5">Date (PKT)</th>
                <th className="px-4 py-2.5">Worker</th>
                <th className="px-4 py-2.5 text-right">SKUs / Units</th>
                {canViewCost && <th className="px-4 py-2.5 text-right">Total Cost</th>}
                <th className="px-4 py-2.5">Notes</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-stone-800">
              {batches.map((b) => (
                <tr key={b.id} className="hover:bg-stone-800/40">
                  <td className="px-4 py-2.5 font-mono text-amber-300 font-semibold">{b.batchNo}</td>
                  <td className="px-4 py-2.5 text-stone-300">{formatDateTime(b.producedAt)}</td>
                  <td className="px-4 py-2.5 text-stone-200">{b.workerName ?? '—'}</td>
                  <td className="px-4 py-2.5 text-right font-mono">
                    {b.itemCount} / {b.totalUnits}
                  </td>
                  {canViewCost && (
                    <td className="px-4 py-2.5 text-right font-mono">
                      {b.totalCostPaisa !== null ? formatPkr(b.totalCostPaisa) : '—'}
                    </td>
                  )}
                  <td className="px-4 py-2.5 text-stone-400">{b.notes || '—'}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
};
