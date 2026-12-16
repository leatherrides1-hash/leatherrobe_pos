import React, { useCallback, useEffect, useState } from 'react';
import { ArrowRight, CheckCircle2, Eye, Plus, Search, Trash2, Truck, XCircle } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import { VariantSearchPicker } from '../../components/VariantSearchPicker';
import { ManagerApprovalModal } from '../auth/ManagerApprovalModal';
import type { LocationDto, SessionDto } from '../../types/phase1';
import type { TransferDetailDto, TransferSummaryDto, VariantSearchResultDto } from '../../types/phase2';

interface Props {
  session: SessionDto;
}

const STATUS_BADGE: Record<TransferSummaryDto['status'], string> = {
  DRAFT: 'bg-stone-800 text-stone-200 border-stone-700',
  APPROVED: 'bg-sky-950/70 text-sky-300 border-sky-700/50',
  DISPATCHED: 'bg-amber-950/70 text-amber-300 border-amber-700/50',
  RECEIVED: 'bg-emerald-950/70 text-emerald-300 border-emerald-700/50',
  CANCELLED: 'bg-red-950/70 text-red-300 border-red-700/50',
};

export const TransfersPanel: React.FC<Props> = ({ session }) => {
  const canCreate = session.permissions.includes('transfers.create');
  const canApprove = session.permissions.includes('transfers.approve');
  const canDispatch = session.permissions.includes('transfers.dispatch');
  const canReceive = session.permissions.includes('transfers.receive');
  const needsMgrApproval = !session.permissions.includes('auth.manager_approve');

  const [locations, setLocations] = useState<LocationDto[]>([]);
  const [transfers, setTransfers] = useState<TransferSummaryDto[]>([]);
  const [statusFilter, setStatusFilter] = useState('');
  const [incomingOnly, setIncomingOnly] = useState(false);
  const [search, setSearch] = useState('');
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Create modal
  const [createOpen, setCreateOpen] = useState(false);
  const [fromLocId, setFromLocId] = useState('');
  const [toLocId, setToLocId] = useState('');
  const [draftNotes, setDraftNotes] = useState('');
  const [draftLines, setDraftLines] = useState<{ variant: VariantSearchResultDto; qty: number }[]>([]);
  const [creating, setCreating] = useState(false);

  // Detail / action modal
  const [detail, setDetail] = useState<TransferDetailDto | null>(null);
  const [actionNotes, setActionNotes] = useState('');
  const [deliveryComment, setDeliveryComment] = useState('');
  const [dispatchQtyMap, setDispatchQtyMap] = useState<Record<string, number>>({});
  const [receiveMap, setReceiveMap] = useState<Record<string, { qty: number; note: string }>>({});
  const [busyAction, setBusyAction] = useState(false);
  const [shortageApprovalOpen, setShortageApprovalOpen] = useState(false);

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [locs, page] = await Promise.all([
        api.listLocations(session.sessionToken),
        api.listTransfers(session.sessionToken, {
          status: statusFilter || undefined,
          search: search.trim() || undefined,
          limit: 100,
          offset: 0,
        }),
      ]);
      setLocations(locs);
      setTransfers(page.items);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [search, session.sessionToken, statusFilter]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const openCreate = () => {
    const activeLocs = locations.filter((l) => l.isActive);
    const fac = activeLocs.find((l) => l.locationType === 'FACTORY')?.id ?? activeLocs[0]?.id ?? '';
    const out =
      activeLocs.find((l) => l.id !== fac && l.locationType === 'OUTLET')?.id ??
      activeLocs.find((l) => l.id !== fac)?.id ??
      '';
    setFromLocId(fac);
    setToLocId(out);
    setDraftNotes('');
    setDraftLines([]);
    setError(null);
    setCreateOpen(true);
  };

  const openDetail = async (id: string) => {
    setError(null);
    try {
      const d = await api.getTransfer(session.sessionToken, id);
      setDetail(d);
      setActionNotes('');
      setDeliveryComment(d.summary.deliveryComment || '');
      const dMap: Record<string, number> = {};
      const rMap: Record<string, { qty: number; note: string }> = {};
      for (const item of d.items) {
        dMap[item.id] = item.requestedQty;
        rMap[item.id] = { qty: item.dispatchedQty, note: '' };
      }
      setDispatchQtyMap(dMap);
      setReceiveMap(rMap);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setCreating(true);
    setError(null);
    try {
      const created = await api.createTransfer(session.sessionToken, {
        fromLocationId: fromLocId,
        toLocationId: toLocId,
        notes: draftNotes,
        items: draftLines.map((l) => ({ variantId: l.variant.variantId, qty: l.qty })),
      });
      setCreateOpen(false);
      await loadData();
      await openDetail(created.summary.id);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setCreating(false);
    }
  };

  const handleApprove = async () => {
    if (!detail) return;
    setBusyAction(true);
    setError(null);
    try {
      const updated = await api.approveTransfer(session.sessionToken, {
        transferId: detail.summary.id,
        notes: actionNotes,
      });
      setDetail(updated);
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setBusyAction(false);
    }
  };

  const handleDispatch = async () => {
    if (!detail) return;
    setBusyAction(true);
    setError(null);
    try {
      const updated = await api.dispatchTransfer(session.sessionToken, {
        transferId: detail.summary.id,
        notes: actionNotes,
        items: detail.items.map((item) => ({
          itemId: item.id,
          dispatchedQty: dispatchQtyMap[item.id] ?? 0,
        })),
      });
      setDetail(updated);
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setBusyAction(false);
    }
  };

  const submitReceive = async (managerApprovalId?: string) => {
    if (!detail) return;
    setBusyAction(true);
    setError(null);
    try {
      const updated = await api.receiveTransfer(session.sessionToken, {
        transferId: detail.summary.id,
        notes: actionNotes,
        deliveryComment: deliveryComment.trim() || undefined,
        items: detail.items
          .filter((i) => i.dispatchedQty > 0)
          .map((i) => ({
            itemId: i.id,
            receivedQty: receiveMap[i.id]?.qty ?? 0,
            discrepancyNote: receiveMap[i.id]?.note ?? '',
          })),
        managerApprovalId,
      });
      setDetail(updated);
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setBusyAction(false);
    }
  };

  const handleReceiveClick = () => {
    if (!detail) return;
    const hasShortage = detail.items.some(
      (i) => i.dispatchedQty > 0 && (receiveMap[i.id]?.qty ?? 0) < i.dispatchedQty,
    );
    if (hasShortage && needsMgrApproval) {
      setShortageApprovalOpen(true);
    } else {
      void submitReceive();
    }
  };

  const handleCancel = async () => {
    if (!detail) return;
    const reason = actionNotes.trim() || 'Cancelled by operator';
    setBusyAction(true);
    setError(null);
    try {
      const updated = await api.cancelTransfer(session.sessionToken, {
        transferId: detail.summary.id,
        reason,
      });
      setDetail(updated);
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setBusyAction(false);
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-bold text-stone-100">Stock Transfers &amp; Receiving</h2>
          <p className="text-xs text-stone-400">
            Draft → Approve → Dispatch (stock in transit) → Receive confirmation across Factory, Warehouses, and Outlets.
          </p>
        </div>
        {canCreate && (
          <button
            type="button"
            onClick={openCreate}
            className="inline-flex items-center gap-2 rounded-lg bg-amber-600 hover:bg-amber-500 px-3.5 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
          >
            <Plus className="w-4 h-4" />
            New Transfer
          </button>
        )}
      </div>

      <div className="flex flex-wrap items-center gap-2">
        {['', 'DRAFT', 'APPROVED', 'DISPATCHED', 'RECEIVED', 'CANCELLED'].map((st) => (
          <button
            key={st || 'ALL'}
            type="button"
            onClick={() => setStatusFilter(st)}
            className={`rounded-lg px-3 py-1.5 text-xs font-semibold cursor-pointer ${
              statusFilter === st
                ? 'bg-amber-600 text-stone-950'
                : 'bg-stone-900 border border-stone-800 text-stone-300 hover:bg-stone-800'
            }`}
          >
            {st || 'All'}
          </button>
        ))}

        <button
          type="button"
          onClick={() => setIncomingOnly((v) => !v)}
          className={`rounded-lg px-3 py-1.5 text-xs font-semibold border cursor-pointer ${
            incomingOnly
              ? 'bg-emerald-600/20 border-emerald-500 text-emerald-300'
              : 'bg-stone-900 border-stone-800 text-stone-300 hover:bg-stone-800'
          }`}
        >
          Incoming to {session.locationCode}
        </button>

        <div className="relative flex-1 min-w-[200px] max-w-xs ml-auto">
          <Search className="w-3.5 h-3.5 text-stone-400 absolute left-3 top-2.5" />
          <input
            type="text"
            placeholder="Search transfer # or notes..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-lg bg-stone-900 border border-stone-700 pl-8 pr-3 py-1.5 text-xs text-stone-100"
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
          <div className="p-6 text-sm text-stone-400">Loading transfers...</div>
        ) : transfers.length === 0 ? (
          <div className="p-8 text-center text-sm text-stone-400">
            No stock transfers found.
          </div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
              <tr>
                <th className="px-4 py-3">Transfer #</th>
                <th className="px-4 py-3">Route</th>
                <th className="px-4 py-3">Status</th>
                <th className="px-4 py-3 text-right">Req / Disp / Recv</th>
                <th className="px-4 py-3">Created By</th>
                <th className="px-4 py-3 text-right">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-stone-800">
              {transfers
                .filter((t) => !incomingOnly || t.toLocationId === session.locationId)
                .map((t) => (
                <tr key={t.id} className="hover:bg-stone-800/40">
                  <td className="px-4 py-3 font-mono text-amber-300 font-semibold">
                    {t.transferNo}
                  </td>
                  <td className="px-4 py-3 text-stone-200">
                    <span className="font-mono">{t.fromLocationCode}</span>
                    <ArrowRight className="w-3.5 h-3.5 inline mx-1.5 text-stone-500" />
                    <span className="font-mono">{t.toLocationCode}</span>
                  </td>
                  <td className="px-4 py-3">
                    <span
                      className={`rounded border px-2 py-0.5 text-[11px] font-semibold ${STATUS_BADGE[t.status]}`}
                    >
                      {t.status}
                    </span>
                  </td>
                  <td className="px-4 py-3 text-right font-mono text-stone-300">
                    {t.totalRequested} / {t.totalDispatched} / {t.totalReceived}
                  </td>
                  <td className="px-4 py-3 text-stone-400">{t.createdByName}</td>
                  <td className="px-4 py-3 text-right">
                    <button
                      type="button"
                      onClick={() => void openDetail(t.id)}
                      className="inline-flex items-center gap-1 rounded border border-stone-700 px-2.5 py-1 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
                    >
                      <Eye className="w-3.5 h-3.5" /> Open
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {/* Create Transfer Modal */}
      {createOpen && (
        <div className="fixed inset-0 z-50 bg-black/80 flex items-center justify-center p-4 overflow-y-auto">
          <div className="w-full max-w-3xl bg-stone-900 border border-stone-700 rounded-xl p-6 shadow-2xl space-y-4">
            <h3 className="text-base font-bold text-stone-100">Create Stock Transfer Draft</h3>
            <form onSubmit={handleCreate} className="space-y-4">
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    From Location (Source)
                  </label>
                  <select
                    value={fromLocId}
                    onChange={(e) => setFromLocId(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  >
                    {locations
                      .filter((l) => l.isActive)
                      .map((l) => (
                        <option key={l.id} value={l.id}>
                          [{l.code}] {l.name}
                        </option>
                      ))}
                  </select>
                </div>
                <div>
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    To Location (Destination)
                  </label>
                  <select
                    value={toLocId}
                    onChange={(e) => setToLocId(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  >
                    {locations
                      .filter((l) => l.isActive)
                      .map((l) => (
                        <option key={l.id} value={l.id}>
                          [{l.code}] {l.name}
                        </option>
                      ))}
                  </select>
                </div>
              </div>

              <div>
                <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                  Notes
                </label>
                <input
                  type="text"
                  placeholder="Optional transfer notes"
                  value={draftNotes}
                  onChange={(e) => setDraftNotes(e.target.value)}
                  className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                />
              </div>

              <div>
                <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                  Add SKUs (showing source stock)
                </label>
                <VariantSearchPicker
                  sessionToken={session.sessionToken}
                  locationId={fromLocId}
                  onSelect={(v) =>
                    setDraftLines((prev) =>
                      prev.some((l) => l.variant.variantId === v.variantId)
                        ? prev
                        : [...prev, { variant: v, qty: 1 }],
                    )
                  }
                />
              </div>

              {draftLines.length > 0 && (
                <table className="w-full text-left text-xs border border-stone-800 rounded-lg overflow-hidden">
                  <thead className="bg-stone-950 text-stone-400 uppercase">
                    <tr>
                      <th className="px-3 py-2">SKU</th>
                      <th className="px-3 py-2">Product</th>
                      <th className="px-3 py-2 text-right">Source On Hand</th>
                      <th className="px-3 py-2 text-right">Qty</th>
                      <th className="px-3 py-2"></th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-stone-800">
                    {draftLines.map((line, idx) => (
                      <tr key={line.variant.variantId}>
                        <td className="px-3 py-2 font-mono text-amber-300">{line.variant.sku}</td>
                        <td className="px-3 py-2 text-stone-100">{line.variant.productName}</td>
                        <td className="px-3 py-2 text-right font-mono text-stone-300">
                          {line.variant.onHandQty}
                        </td>
                        <td className="px-3 py-2 text-right">
                          <input
                            type="number"
                            min={1}
                            value={line.qty}
                            onChange={(e) => {
                              const qty = Math.max(1, Number.parseInt(e.target.value, 10) || 1);
                              setDraftLines((prev) =>
                                prev.map((l, i) => (i === idx ? { ...l, qty } : l)),
                              );
                            }}
                            className="w-20 rounded bg-stone-950 border border-stone-700 px-2 py-1 text-right font-mono text-stone-100"
                          />
                        </td>
                        <td className="px-3 py-2 text-right">
                          <button
                            type="button"
                            onClick={() =>
                              setDraftLines((prev) => prev.filter((_, i) => i !== idx))
                            }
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

              <div className="flex justify-end gap-2 pt-3 border-t border-stone-800">
                <button
                  type="button"
                  onClick={() => setCreateOpen(false)}
                  className="rounded-lg border border-stone-700 px-4 py-2 text-xs font-semibold text-stone-300 hover:bg-stone-800 cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={creating || draftLines.length === 0}
                  className="rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-5 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
                >
                  {creating ? 'Creating...' : 'Create Draft'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Detail / Workflow Modal */}
      {detail && (
        <div className="fixed inset-0 z-50 bg-black/80 flex items-center justify-center p-4 overflow-y-auto">
          <div className="w-full max-w-4xl bg-stone-900 border border-stone-700 rounded-xl p-6 shadow-2xl space-y-4 my-6">
            <div className="flex flex-wrap items-center justify-between gap-3 pb-3 border-b border-stone-800">
              <div>
                <div className="flex items-center gap-2.5">
                  <span className="font-mono text-base font-bold text-amber-300">
                    {detail.summary.transferNo}
                  </span>
                  <span
                    className={`rounded border px-2 py-0.5 text-[11px] font-semibold ${STATUS_BADGE[detail.summary.status]}`}
                  >
                    {detail.summary.status}
                  </span>
                </div>
                <div className="text-xs text-stone-400 mt-1">
                  {detail.summary.fromLocationName} ({detail.summary.fromLocationCode}) →{' '}
                  {detail.summary.toLocationName} ({detail.summary.toLocationCode})
                </div>
                {detail.summary.deliveryComment && (
                  <div className="mt-2 rounded bg-amber-950/50 border border-amber-700/50 px-2.5 py-1.5 text-xs text-amber-200">
                    Delivery Comment: {detail.summary.deliveryComment}
                  </div>
                )}
              </div>
              <button
                type="button"
                onClick={() => setDetail(null)}
                className="rounded border border-stone-700 px-3 py-1.5 text-xs text-stone-300 hover:bg-stone-800 cursor-pointer"
              >
                Close
              </button>
            </div>

            <table className="w-full text-left text-xs border border-stone-800 rounded-lg overflow-hidden">
              <thead className="bg-stone-950 text-stone-400 uppercase">
                <tr>
                  <th className="px-3 py-2">SKU</th>
                  <th className="px-3 py-2">Product</th>
                  <th className="px-3 py-2 text-right">Src Stock</th>
                  <th className="px-3 py-2 text-right">Requested</th>
                  <th className="px-3 py-2 text-right">Dispatched</th>
                  <th className="px-3 py-2 text-right">Received</th>
                  {detail.summary.status === 'DISPATCHED' && <th className="px-3 py-2">Discrepancy Note</th>}
                </tr>
              </thead>
              <tbody className="divide-y divide-stone-800">
                {detail.items.map((item) => (
                  <tr key={item.id}>
                    <td className="px-3 py-2 font-mono text-amber-300">{item.sku}</td>
                    <td className="px-3 py-2 text-stone-100">
                      {item.productName}{' '}
                      <span className="text-stone-400">
                        {[item.size, item.colour].filter(Boolean).join('/')}
                      </span>
                    </td>
                    <td className="px-3 py-2 text-right font-mono text-stone-400">
                      {item.sourceOnHand}
                    </td>
                    <td className="px-3 py-2 text-right font-mono text-stone-200">
                      {item.requestedQty}
                    </td>
                    <td className="px-3 py-2 text-right font-mono">
                      {detail.summary.status === 'APPROVED' &&
                      canDispatch &&
                      session.locationId === detail.summary.fromLocationId ? (
                        <input
                          type="number"
                          min={0}
                          max={item.requestedQty}
                          value={dispatchQtyMap[item.id] ?? item.requestedQty}
                          onChange={(e) =>
                            setDispatchQtyMap((prev) => ({
                              ...prev,
                              [item.id]: Math.max(0, Number.parseInt(e.target.value, 10) || 0),
                            }))
                          }
                          className="w-20 rounded bg-stone-950 border border-stone-700 px-2 py-1 text-right text-stone-100"
                        />
                      ) : (
                        item.dispatchedQty
                      )}
                    </td>
                    <td className="px-3 py-2 text-right font-mono">
                      {detail.summary.status === 'DISPATCHED' &&
                      item.dispatchedQty > 0 &&
                      canReceive &&
                      session.locationId === detail.summary.toLocationId ? (
                        <div className="inline-flex items-center gap-1.5">
                          <button
                            type="button"
                            onClick={() =>
                              setReceiveMap((prev) => ({
                                ...prev,
                                [item.id]: {
                                  qty: item.dispatchedQty,
                                  note: prev[item.id]?.note ?? '',
                                },
                              }))
                            }
                            className={`rounded px-2 py-0.5 text-[10px] font-semibold border cursor-pointer ${
                              (receiveMap[item.id]?.qty ?? item.dispatchedQty) === item.dispatchedQty
                                ? 'bg-emerald-600/20 border-emerald-500 text-emerald-300'
                                : 'border-stone-700 text-stone-400'
                            }`}
                          >
                            Available
                          </button>
                          <button
                            type="button"
                            onClick={() =>
                              setReceiveMap((prev) => ({
                                ...prev,
                                [item.id]: {
                                  qty: 0,
                                  note: prev[item.id]?.note || 'Not available in delivery',
                                },
                              }))
                            }
                            className={`rounded px-2 py-0.5 text-[10px] font-semibold border cursor-pointer ${
                              (receiveMap[item.id]?.qty ?? item.dispatchedQty) === 0
                                ? 'bg-red-600/20 border-red-500 text-red-300'
                                : 'border-stone-700 text-stone-400'
                            }`}
                          >
                            Not Avail
                          </button>
                          <input
                            type="number"
                            min={0}
                            max={item.dispatchedQty}
                            value={receiveMap[item.id]?.qty ?? item.dispatchedQty}
                            onChange={(e) =>
                              setReceiveMap((prev) => ({
                                ...prev,
                                [item.id]: {
                                  qty: Math.max(0, Number.parseInt(e.target.value, 10) || 0),
                                  note: prev[item.id]?.note ?? '',
                                },
                              }))
                            }
                            className="w-16 rounded bg-stone-950 border border-stone-700 px-2 py-1 text-right text-stone-100"
                          />
                        </div>
                      ) : (
                        item.receivedQty
                      )}
                    </td>
                    {detail.summary.status === 'DISPATCHED' && (
                      <td className="px-3 py-2">
                        {item.dispatchedQty > 0 &&
                        (receiveMap[item.id]?.qty ?? item.dispatchedQty) < item.dispatchedQty ? (
                          <input
                            type="text"
                            required
                            placeholder="Explain shortage..."
                            value={receiveMap[item.id]?.note ?? ''}
                            onChange={(e) =>
                              setReceiveMap((prev) => ({
                                ...prev,
                                [item.id]: {
                                  qty: prev[item.id]?.qty ?? 0,
                                  note: e.target.value,
                                },
                              }))
                            }
                            className="w-full rounded bg-stone-950 border border-amber-500/60 px-2 py-1 text-stone-100"
                          />
                        ) : (
                          <span className="text-stone-500">—</span>
                        )}
                      </td>
                    )}
                  </tr>
                ))}
              </tbody>
            </table>

            {/* Action bar */}
            {!['RECEIVED', 'CANCELLED'].includes(detail.summary.status) && (
              <div className="bg-stone-950 border border-stone-800 rounded-lg p-3.5 space-y-3">
                <input
                  type="text"
                  placeholder="Action note or cancellation reason..."
                  value={actionNotes}
                  onChange={(e) => setActionNotes(e.target.value)}
                  className="w-full rounded-lg bg-stone-900 border border-stone-700 px-3 py-1.5 text-xs text-stone-100"
                />
                {detail.summary.status === 'DISPATCHED' &&
                  canReceive &&
                  session.locationId === detail.summary.toLocationId && (
                    <textarea
                      rows={2}
                      placeholder="Delivery verification comment (optional, or explain missing/unavailable items)..."
                      value={deliveryComment}
                      onChange={(e) => setDeliveryComment(e.target.value)}
                      className="w-full rounded-lg bg-stone-900 border border-stone-700 px-3 py-1.5 text-xs text-stone-100"
                    />
                  )}
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="text-[11px] text-stone-400">
                    {detail.summary.status === 'APPROVED' &&
                      session.locationId !== detail.summary.fromLocationId &&
                      `Sign in to ${detail.summary.fromLocationCode} to dispatch this transfer.`}
                    {detail.summary.status === 'DISPATCHED' &&
                      session.locationId !== detail.summary.toLocationId &&
                      `Sign in to ${detail.summary.toLocationCode} to confirm receipt.`}
                  </div>
                  <div className="flex gap-2">
                    {(canApprove ||
                      (detail.summary.status === 'DRAFT' &&
                        detail.createdBy === session.userId &&
                        canCreate)) &&
                      ['DRAFT', 'APPROVED'].includes(detail.summary.status) && (
                        <button
                          type="button"
                          disabled={busyAction}
                          onClick={() => void handleCancel()}
                          className="inline-flex items-center gap-1 rounded-lg border border-red-700/60 px-3 py-1.5 text-xs font-semibold text-red-300 hover:bg-red-950/60 cursor-pointer"
                        >
                          <XCircle className="w-3.5 h-3.5" /> Cancel
                        </button>
                      )}
                    {detail.summary.status === 'DRAFT' && canApprove && (
                      <button
                        type="button"
                        disabled={busyAction}
                        onClick={() => void handleApprove()}
                        className="inline-flex items-center gap-1 rounded-lg bg-sky-600 hover:bg-sky-500 px-4 py-1.5 text-xs font-semibold text-stone-950 cursor-pointer"
                      >
                        <CheckCircle2 className="w-3.5 h-3.5" /> Approve
                      </button>
                    )}
                    {detail.summary.status === 'APPROVED' &&
                      canDispatch &&
                      session.locationId === detail.summary.fromLocationId && (
                        <button
                          type="button"
                          disabled={busyAction}
                          onClick={() => void handleDispatch()}
                          className="inline-flex items-center gap-1 rounded-lg bg-amber-600 hover:bg-amber-500 px-4 py-1.5 text-xs font-semibold text-stone-950 cursor-pointer"
                        >
                          <Truck className="w-3.5 h-3.5" /> Dispatch from {detail.summary.fromLocationCode}
                        </button>
                      )}
                    {detail.summary.status === 'DISPATCHED' &&
                      canReceive &&
                      session.locationId === detail.summary.toLocationId && (
                        <button
                          type="button"
                          disabled={busyAction}
                          onClick={handleReceiveClick}
                          className="inline-flex items-center gap-1 rounded-lg bg-emerald-600 hover:bg-emerald-500 px-4 py-1.5 text-xs font-semibold text-stone-950 cursor-pointer"
                        >
                          <CheckCircle2 className="w-3.5 h-3.5" /> Confirm Receipt at {detail.summary.toLocationCode}
                        </button>
                      )}
                  </div>
                </div>
              </div>
            )}

            {/* Lifecycle timeline */}
            <div>
              <div className="text-xs font-bold uppercase text-stone-400 mb-2">
                Transfer History
              </div>
              <div className="space-y-1.5 max-h-36 overflow-y-auto text-xs">
                {detail.events.map((ev) => (
                  <div
                    key={ev.id}
                    className="flex items-center justify-between rounded bg-stone-950 border border-stone-800 px-3 py-1.5"
                  >
                    <span>
                      <span className="font-mono text-amber-300 mr-2">{ev.eventType}</span>
                      <span className="text-stone-200">{ev.actorName}</span>
                      <span className="text-stone-500 ml-1.5">({ev.locationCode})</span>
                      {ev.notes && <span className="text-stone-400 ml-2">— {ev.notes}</span>}
                    </span>
                    <span className="font-mono text-stone-500">{ev.createdAt}</span>
                  </div>
                ))}
              </div>
            </div>
          </div>
        </div>
      )}

      {shortageApprovalOpen && detail && (
        <ManagerApprovalModal
          sessionToken={session.sessionToken}
          actionType="TRANSFER_SHORTAGE"
          targetEntity="stock_transfer"
          targetId={detail.summary.id}
          title="Manager Approval Required for Transfer Shortage"
          description="Received quantity is less than dispatched quantity. Authorize write-off of missing units."
          onApproved={(appr) => {
            setShortageApprovalOpen(false);
            void submitReceive(appr.approvalId);
          }}
          onCancel={() => setShortageApprovalOpen(false)}
        />
      )}
    </div>
  );
};
