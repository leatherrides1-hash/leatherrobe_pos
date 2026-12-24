import React, { useCallback, useEffect, useState } from 'react';
import { AlertTriangle, CheckCircle2, Cloud, RefreshCw } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { SessionDto } from '../../types/phase1';
import type { SyncConflictDto, SyncOutboxItemDto, SyncStatusDto } from '../../types/phase6';
import { formatDateTime } from '../../utils/format';

interface Props {
  session: SessionDto;
}

export const SyncPanel: React.FC<Props> = ({ session }) => {
  const [status, setStatus] = useState<SyncStatusDto | null>(null);
  const [outbox, setOutbox] = useState<SyncOutboxItemDto[]>([]);
  const [conflicts, setConflicts] = useState<SyncConflictDto[]>([]);
  const [statusFilter, setStatusFilter] = useState('');
  const [sharedSecret, setSharedSecret] = useState('');
  const [syncing, setSyncing] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [st, ob, cf] = await Promise.all([
        api.getSyncStatus(session.sessionToken),
        api.listSyncOutbox(session.sessionToken, statusFilter || undefined),
        api.listSyncConflicts(session.sessionToken),
      ]);
      setStatus(st);
      setOutbox(ob);
      setConflicts(cf);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [session.sessionToken, statusFilter]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const handleSyncNow = async () => {
    setSyncing(true);
    setError(null);
    setMessage(null);
    try {
      const res = await api.runSyncNow(
        session.sessionToken,
        sharedSecret.trim() || undefined,
        true,
      );
      setMessage(res.message);
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
      await loadData();
    } finally {
      setSyncing(false);
    }
  };

  const handleResolve = async (
    id: string,
    resolution: 'RESOLVED_SERVER' | 'RESOLVED_CLIENT',
  ) => {
    setError(null);
    try {
      await api.resolveSyncConflict(session.sessionToken, id, resolution);
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-bold text-stone-100 flex items-center gap-2">
            <Cloud className="w-5 h-5 text-amber-400" />
            Offline Synchronization Status
          </h2>
          <p className="text-xs text-stone-400">
            Local outbox queue, automatic retry backoff, and central PostgreSQL conflict resolution.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <input
            type="password"
            placeholder="Sync Secret (if set)"
            value={sharedSecret}
            onChange={(e) => setSharedSecret(e.target.value)}
            className="rounded-lg bg-stone-900 border border-stone-700 px-3 py-1.5 text-xs text-stone-100 w-40"
          />
          <button
            type="button"
            disabled={syncing}
            onClick={() => void handleSyncNow()}
            className="inline-flex items-center gap-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-3.5 py-1.5 text-xs font-semibold text-stone-950 cursor-pointer"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${syncing ? 'animate-spin' : ''}`} />
            {syncing ? 'Syncing...' : 'Sync Now'}
          </button>
        </div>
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-2.5 text-sm text-red-200">
          {error}
        </div>
      )}
      {message && (
        <div className="rounded-lg border border-emerald-500/40 bg-emerald-950/50 px-4 py-2.5 text-sm text-emerald-200 flex items-center gap-2">
          <CheckCircle2 className="w-4 h-4" />
          {message}
        </div>
      )}

      {status && (
        <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
          <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
            <div className="text-xs text-stone-400 uppercase">Pending Outbox</div>
            <div className="text-xl font-bold font-mono text-amber-300 mt-1">
              {status.pendingCount}
            </div>
            <div className="text-[11px] text-stone-400 mt-0.5">
              Failed (retrying): {status.failedCount}
            </div>
          </div>
          <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
            <div className="text-xs text-stone-400 uppercase">Synced Events</div>
            <div className="text-xl font-bold font-mono text-emerald-400 mt-1">
              {status.syncedCount}
            </div>
            <div className="text-[11px] text-stone-400 mt-0.5">
              Server Seq: #{status.lastServerSeq}
            </div>
          </div>
          <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
            <div className="text-xs text-stone-400 uppercase">Open Conflicts</div>
            <div className="text-xl font-bold font-mono text-stone-100 mt-1">
              {status.openConflictsCount}
            </div>
          </div>
          <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
            <div className="text-xs text-stone-400 uppercase">Last Sync</div>
            <div className="text-xs font-mono text-stone-200 mt-1.5">
              {status.lastSyncAt ? formatDateTime(status.lastSyncAt) : 'Not synced yet'}
            </div>
            <div className="text-[11px] text-stone-400 truncate mt-0.5">
              {status.centralServerUrl}
            </div>
          </div>
        </div>
      )}

      {conflicts.some((c) => c.status === 'OPEN') && (
        <div className="bg-stone-900 border border-amber-500/40 rounded-xl p-4 space-y-3">
          <div className="text-sm font-bold text-amber-300 flex items-center gap-2">
            <AlertTriangle className="w-4 h-4" />
            Sync Conflicts Requiring Review
          </div>
          {conflicts
            .filter((c) => c.status === 'OPEN')
            .map((c) => (
              <div
                key={c.id}
                className="bg-stone-950 border border-stone-800 rounded-lg p-3 space-y-2 text-xs"
              >
                <div className="flex justify-between">
                  <span className="font-mono text-amber-300">
                    {c.entityType} #{c.entityId}
                  </span>
                  <div className="space-x-2">
                    <button
                      type="button"
                      onClick={() => void handleResolve(c.id, 'RESOLVED_SERVER')}
                      className="rounded bg-stone-800 hover:bg-stone-700 px-2.5 py-1 text-stone-200 cursor-pointer"
                    >
                      Keep Server
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleResolve(c.id, 'RESOLVED_CLIENT')}
                      className="rounded bg-amber-600 hover:bg-amber-500 px-2.5 py-1 font-semibold text-stone-950 cursor-pointer"
                    >
                      Keep Local
                    </button>
                  </div>
                </div>
              </div>
            ))}
        </div>
      )}

      <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
        <div className="px-4 py-3 border-b border-stone-800 flex items-center justify-between">
          <span className="text-xs font-bold uppercase text-stone-400">
            Outbox Queue ({outbox.length})
          </span>
          <select
            value={statusFilter}
            onChange={(e) => setStatusFilter(e.target.value)}
            className="rounded bg-stone-950 border border-stone-700 px-2.5 py-1 text-xs text-stone-100"
          >
            <option value="">All Statuses</option>
            <option value="PENDING">PENDING</option>
            <option value="FAILED">FAILED</option>
            <option value="SYNCED">SYNCED</option>
          </select>
        </div>
        {loading ? (
          <div className="p-6 text-sm text-stone-400">Loading outbox...</div>
        ) : outbox.length === 0 ? (
          <div className="p-8 text-center text-sm text-stone-400">Outbox is empty.</div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
              <tr>
                <th className="px-4 py-2.5">Seq</th>
                <th className="px-4 py-2.5">Entity</th>
                <th className="px-4 py-2.5">Op</th>
                <th className="px-4 py-2.5">Status</th>
                <th className="px-4 py-2.5 text-right">Retries</th>
                <th className="px-4 py-2.5">Created</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-stone-800">
              {outbox.map((o) => (
                <tr key={o.seq} className="hover:bg-stone-800/40">
                  <td className="px-4 py-2 font-mono text-stone-400">#{o.seq}</td>
                  <td className="px-4 py-2 font-mono text-amber-300">
                    {o.entityType} · {o.entityId.slice(0, 8)}
                  </td>
                  <td className="px-4 py-2">{o.operation}</td>
                  <td className="px-4 py-2">
                    <span
                      className={`rounded px-2 py-0.5 text-[11px] font-semibold ${
                        o.status === 'SYNCED'
                          ? 'bg-emerald-950/70 text-emerald-300'
                          : o.status === 'FAILED'
                            ? 'bg-red-950/70 text-red-300'
                            : 'bg-amber-950/70 text-amber-300'
                      }`}
                    >
                      {o.status}
                    </span>
                  </td>
                  <td className="px-4 py-2 text-right font-mono">{o.retryCount}</td>
                  <td className="px-4 py-2 text-stone-400">{formatDateTime(o.createdAt)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
};
