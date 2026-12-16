import React, { useCallback, useEffect, useState } from 'react';
import { Banknote, Lock, PlusCircle, RefreshCw } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import { ManagerApprovalModal } from '../auth/ManagerApprovalModal';
import type { SessionDto } from '../../types/phase1';
import type { CashSessionDto, CashSessionSummaryDto } from '../../types/phase3';
import { formatDateTime } from '../../utils/format';
import { formatPkr, parsePkrToPaisa } from '../../utils/money';

interface Props {
  session: SessionDto;
}

export const CashPanel: React.FC<Props> = ({ session }) => {
  const needsMgrApproval = !session.permissions.includes('auth.manager_approve');

  const [active, setActive] = useState<CashSessionDto | null>(null);
  const [summary, setSummary] = useState<CashSessionSummaryDto | null>(null);
  const [history, setHistory] = useState<CashSessionDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);

  // Open shift
  const [floatStr, setFloatStr] = useState('0');

  // Drawer movement
  const [moveType, setMoveType] = useState<'PAID_IN' | 'PAID_OUT' | 'SAFE_DROP'>('PAID_OUT');
  const [moveAmtStr, setMoveAmtStr] = useState('');
  const [moveReason, setMoveReason] = useState('');

  // Close shift
  const [countedStr, setCountedStr] = useState('');
  const [closeNote, setCloseNote] = useState('');
  const [approvalOpen, setApprovalOpen] = useState(false);

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [act, hist] = await Promise.all([
        api.getActiveCashSession(session.sessionToken),
        api.listCashSessions(session.sessionToken, { limit: 30, offset: 0 }),
      ]);
      setActive(act);
      setHistory(hist.items);
      if (act) {
        const sum = await api.getCashSessionSummary(session.sessionToken, act.id);
        setSummary(sum);
      } else {
        setSummary(null);
      }
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [session.sessionToken]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const handleOpen = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    const floatPaisa = parsePkrToPaisa(floatStr);
    if (floatPaisa === null) {
      setError('Enter a valid opening float in PKR.');
      return;
    }
    try {
      await api.openCashSession(session.sessionToken, { openingFloatPaisa: floatPaisa });
      setSuccess('Cash shift opened.');
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  const handleMovement = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setSuccess(null);
    const amt = parsePkrToPaisa(moveAmtStr);
    if (amt === null || amt <= 0) {
      setError('Enter a valid amount > 0.');
      return;
    }
    try {
      const updated = await api.addDrawerMovement(session.sessionToken, {
        movementType: moveType,
        amountPaisa: amt,
        reason: moveReason,
      });
      setSummary(updated);
      setMoveAmtStr('');
      setMoveReason('');
      setSuccess('Cash drawer movement recorded.');
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  const executeClose = async (managerApprovalId?: string) => {
    if (!active) return;
    const counted = parsePkrToPaisa(countedStr);
    if (counted === null) {
      setError('Enter counted cash in PKR.');
      return;
    }
    setError(null);
    try {
      await api.closeCashSession(session.sessionToken, {
        sessionId: active.id,
        countedCashPaisa: counted,
        note: closeNote,
        managerApprovalId,
      });
      setCountedStr('');
      setCloseNote('');
      setSuccess('Cash shift closed and reconciled.');
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  const handleCloseSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!summary) return;
    const counted = parsePkrToPaisa(countedStr);
    if (counted === null) {
      setError('Enter counted cash in PKR.');
      return;
    }
    const variance = counted - summary.expectedCashPaisa;
    if (variance !== 0 && needsMgrApproval) {
      setApprovalOpen(true);
    } else {
      void executeClose();
    }
  };

  if (loading) {
    return <div className="text-sm text-stone-400">Loading cash management...</div>;
  }

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-bold text-stone-100">Cash Register &amp; Shift Closing</h2>
          <p className="text-xs text-stone-400">
            Manage opening float, paid-in/paid-out/safe drops, and end-of-shift cash reconciliation at {session.locationCode}.
          </p>
        </div>
        <button
          type="button"
          onClick={() => void loadData()}
          className="inline-flex items-center gap-1.5 rounded-lg border border-stone-700 bg-stone-900 px-3 py-1.5 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
        >
          <RefreshCw className="w-3.5 h-3.5" /> Refresh
        </button>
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

      {!active || !summary ? (
        <form
          onSubmit={handleOpen}
          className="max-w-md bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-3"
        >
          <h3 className="text-sm font-bold text-stone-100 flex items-center gap-2">
            <Banknote className="w-4 h-4 text-amber-400" />
            Open New Shift
          </h3>
          <div>
            <label className="block text-xs text-stone-400 mb-1">Opening Float (PKR)</label>
            <input
              type="text"
              required
              value={floatStr}
              onChange={(e) => setFloatStr(e.target.value)}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm font-mono text-stone-100"
            />
          </div>
          <button
            type="submit"
            className="rounded-lg bg-amber-600 hover:bg-amber-500 px-4 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
          >
            Open Shift
          </button>
        </form>
      ) : (
        <div className="space-y-5">
          <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
            <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
              <div className="text-xs text-stone-400 uppercase">Open Shift</div>
              <div className="text-base font-bold font-mono text-amber-300 mt-1">
                {summary.session.sessionNo}
              </div>
              <div className="text-[11px] text-stone-400 mt-0.5">{summary.session.cashierName}</div>
            </div>
            <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
              <div className="text-xs text-stone-400 uppercase">Sales ({summary.saleCount})</div>
              <div className="text-base font-bold font-mono text-stone-100 mt-1">
                {formatPkr(summary.netSalesPaisa)}
              </div>
              <div className="text-[11px] text-stone-400 mt-0.5">
                Cash: {formatPkr(summary.cashSalesPaisa)}
              </div>
            </div>
            <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
              <div className="text-xs text-stone-400 uppercase">Drawer Adjustments</div>
              <div className="text-xs text-stone-300 mt-1">
                Float: {formatPkr(summary.session.openingFloatPaisa)}
              </div>
              <div className="text-[11px] text-stone-400">
                +{formatPkr(summary.paidInPaisa)} / -{formatPkr(summary.paidOutPaisa + summary.safeDropPaisa)}
              </div>
            </div>
            <div className="bg-stone-900 border border-amber-500/40 rounded-xl p-4">
              <div className="text-xs text-amber-400 uppercase font-semibold">Expected Drawer Cash</div>
              <div className="text-xl font-bold font-mono text-amber-300 mt-1">
                {formatPkr(summary.expectedCashPaisa)}
              </div>
            </div>
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
            {/* Drawer movement form */}
            <form
              onSubmit={handleMovement}
              className="bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-3"
            >
              <h3 className="text-sm font-bold text-stone-100 flex items-center gap-2">
                <PlusCircle className="w-4 h-4 text-amber-400" />
                Record Cash Drawer Movement
              </h3>
              <div className="grid grid-cols-2 gap-3">
                <select
                  value={moveType}
                  onChange={(e) =>
                    setMoveType(e.target.value as 'PAID_IN' | 'PAID_OUT' | 'SAFE_DROP')
                  }
                  className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-xs text-stone-100"
                >
                  <option value="PAID_OUT">Paid Out (Petty Expense)</option>
                  <option value="SAFE_DROP">Safe Drop</option>
                  <option value="PAID_IN">Paid In (Add Cash)</option>
                </select>
                <input
                  type="text"
                  required
                  placeholder="Amount (PKR)"
                  value={moveAmtStr}
                  onChange={(e) => setMoveAmtStr(e.target.value)}
                  className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-xs font-mono text-stone-100"
                />
              </div>
              <input
                type="text"
                required
                minLength={3}
                placeholder="Reason (required, min 3 chars)"
                value={moveReason}
                onChange={(e) => setMoveReason(e.target.value)}
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-xs text-stone-100"
              />
              <button
                type="submit"
                className="rounded-lg bg-stone-800 hover:bg-stone-700 border border-stone-600 px-4 py-2 text-xs font-semibold text-stone-100 cursor-pointer"
              >
                Record Movement
              </button>

              {summary.movements.length > 0 && (
                <div className="pt-3 border-t border-stone-800 space-y-1.5 max-h-40 overflow-y-auto text-xs">
                  {summary.movements.map((m) => (
                    <div key={m.id} className="flex justify-between text-stone-300">
                      <span>
                        <span className="font-mono text-amber-300 mr-2">{m.movementType}</span>
                        {m.reason}
                      </span>
                      <span className="font-mono">{formatPkr(m.amountPaisa)}</span>
                    </div>
                  ))}
                </div>
              )}
            </form>

            {/* Close shift form */}
            <form
              onSubmit={handleCloseSubmit}
              className="bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-3"
            >
              <h3 className="text-sm font-bold text-stone-100 flex items-center gap-2">
                <Lock className="w-4 h-4 text-amber-400" />
                Close Shift &amp; Reconcile
              </h3>
              <div>
                <label className="block text-xs text-stone-400 mb-1">
                  Counted Cash in Drawer (PKR)
                </label>
                <input
                  type="text"
                  required
                  placeholder="Enter actual counted PKR"
                  value={countedStr}
                  onChange={(e) => setCountedStr(e.target.value)}
                  className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm font-mono text-stone-100"
                />
              </div>
              <div>
                <label className="block text-xs text-stone-400 mb-1">
                  Closing Note (required if cash variance ≠ 0)
                </label>
                <input
                  type="text"
                  placeholder="Closing remarks / variance explanation"
                  value={closeNote}
                  onChange={(e) => setCloseNote(e.target.value)}
                  className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-xs text-stone-100"
                />
              </div>
              <button
                type="submit"
                className="rounded-lg bg-amber-600 hover:bg-amber-500 px-4 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
              >
                Close Shift
              </button>
            </form>
          </div>
        </div>
      )}

      {/* Past sessions */}
      <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
        <div className="px-4 py-3 border-b border-stone-800 text-xs font-bold uppercase text-stone-400">
          Shift History ({history.length})
        </div>
        <table className="w-full text-left text-xs">
          <thead className="bg-stone-950/70 text-stone-400 uppercase border-b border-stone-800">
            <tr>
              <th className="px-4 py-2.5">Shift #</th>
              <th className="px-4 py-2.5">Cashier</th>
              <th className="px-4 py-2.5">Status</th>
              <th className="px-4 py-2.5">Opened</th>
              <th className="px-4 py-2.5 text-right">Expected</th>
              <th className="px-4 py-2.5 text-right">Counted</th>
              <th className="px-4 py-2.5 text-right">Variance</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-stone-800">
            {history.map((s) => (
              <tr key={s.id} className="hover:bg-stone-800/40">
                <td className="px-4 py-2.5 font-mono text-amber-300">{s.sessionNo}</td>
                <td className="px-4 py-2.5 text-stone-200">{s.cashierName}</td>
                <td className="px-4 py-2.5">{s.status}</td>
                <td className="px-4 py-2.5 text-stone-400">{formatDateTime(s.openedAt)}</td>
                <td className="px-4 py-2.5 text-right font-mono">
                  {s.expectedCashPaisa !== null ? formatPkr(s.expectedCashPaisa) : '—'}
                </td>
                <td className="px-4 py-2.5 text-right font-mono">
                  {s.countedCashPaisa !== null ? formatPkr(s.countedCashPaisa) : '—'}
                </td>
                <td
                  className={`px-4 py-2.5 text-right font-mono ${
                    s.variancePaisa === 0
                      ? 'text-emerald-400'
                      : s.variancePaisa !== null
                        ? 'text-amber-400'
                        : 'text-stone-500'
                  }`}
                >
                  {s.variancePaisa !== null ? formatPkr(s.variancePaisa) : '—'}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      {approvalOpen && active && (
        <ManagerApprovalModal
          sessionToken={session.sessionToken}
          actionType="CASH_VARIANCE"
          targetEntity="cash_session"
          targetId={active.id}
          title="Manager Approval Required for Cash Variance"
          description="Counted drawer cash differs from expected cash. Authorize closing this shift."
          onApproved={(appr) => {
            setApprovalOpen(false);
            void executeClose(appr.approvalId);
          }}
          onCancel={() => setApprovalOpen(false)}
        />
      )}
    </div>
  );
};
