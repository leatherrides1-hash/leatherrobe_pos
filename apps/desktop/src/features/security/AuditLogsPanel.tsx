import React, { useCallback, useEffect, useState } from 'react';
import { RefreshCw, Search, ShieldCheck } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { AuditLogItem, SessionDto } from '../../types/phase1';

interface Props {
  session: SessionDto;
}

export const AuditLogsPanel: React.FC<Props> = ({ session }) => {
  const [items, setItems] = useState<AuditLogItem[]>([]);
  const [total, setTotal] = useState(0);
  const [search, setSearch] = useState('');
  const [offset, setOffset] = useState(0);
  const [selected, setSelected] = useState<AuditLogItem | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const limit = 25;

  const loadLogs = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const page = await api.listAuditLogs(session.sessionToken, {
        search: search.trim() || undefined,
        limit,
        offset,
      });
      setItems(page.items);
      setTotal(page.total);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [offset, search, session.sessionToken]);

  useEffect(() => {
    void loadLogs();
  }, [loadLogs]);

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-bold text-stone-100">Immutable Audit Log</h2>
          <p className="text-xs text-stone-400">
            Append-only security &amp; operational history ({total} entries). Protected by SQLite triggers.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <div className="relative">
            <Search className="w-3.5 h-3.5 text-stone-400 absolute left-3 top-2.5" />
            <input
              type="text"
              placeholder="Search user, action, entity..."
              value={search}
              onChange={(e) => {
                setOffset(0);
                setSearch(e.target.value);
              }}
              className="rounded-lg bg-stone-900 border border-stone-700 pl-8 pr-3 py-1.5 text-xs text-stone-100 focus:border-amber-500 focus:outline-none w-60"
            />
          </div>
          <button
            type="button"
            onClick={() => void loadLogs()}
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

      <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
        {loading ? (
          <div className="p-6 text-sm text-stone-400">Loading audit logs...</div>
        ) : items.length === 0 ? (
          <div className="p-6 text-sm text-stone-400">No audit entries match this filter.</div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
              <tr>
                <th className="px-3.5 py-2.5">Timestamp (UTC)</th>
                <th className="px-3.5 py-2.5">Actor</th>
                <th className="px-3.5 py-2.5">Location</th>
                <th className="px-3.5 py-2.5">Action</th>
                <th className="px-3.5 py-2.5">Entity</th>
                <th className="px-3.5 py-2.5">Approval</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-stone-800">
              {items.map((item) => (
                <tr
                  key={item.id}
                  onClick={() => setSelected(item)}
                  className="hover:bg-stone-800/50 cursor-pointer"
                >
                  <td className="px-3.5 py-2.5 font-mono text-stone-300">{item.createdAt}</td>
                  <td className="px-3.5 py-2.5 text-stone-200">
                    {item.actorUsername ?? 'system'}
                  </td>
                  <td className="px-3.5 py-2.5 text-stone-400">{item.locationName ?? 'Global'}</td>
                  <td className="px-3.5 py-2.5">
                    <span className="rounded bg-stone-800 border border-stone-700 px-2 py-0.5 font-mono text-amber-300">
                      {item.action}
                    </span>
                  </td>
                  <td className="px-3.5 py-2.5 text-stone-300">
                    {item.entityType} <span className="text-stone-500">#{item.entityId.slice(0, 8)}</span>
                  </td>
                  <td className="px-3.5 py-2.5">
                    {item.approvedByUsername ? (
                      <span className="inline-flex items-center gap-1 text-emerald-400">
                        <ShieldCheck className="w-3.5 h-3.5" /> {item.approvedByUsername}
                      </span>
                    ) : (
                      '—'
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      <div className="flex items-center justify-between text-xs text-stone-400">
        <span>
          Showing {items.length === 0 ? 0 : offset + 1}–{offset + items.length} of {total}
        </span>
        <div className="flex gap-2">
          <button
            type="button"
            disabled={offset === 0}
            onClick={() => setOffset((o) => Math.max(0, o - limit))}
            className="rounded border border-stone-700 px-3 py-1 disabled:opacity-40 hover:bg-stone-800 cursor-pointer"
          >
            Previous
          </button>
          <button
            type="button"
            disabled={offset + limit >= total}
            onClick={() => setOffset((o) => o + limit)}
            className="rounded border border-stone-700 px-3 py-1 disabled:opacity-40 hover:bg-stone-800 cursor-pointer"
          >
            Next
          </button>
        </div>
      </div>

      {selected && (
        <div className="bg-stone-900 border border-stone-700 rounded-xl p-4 space-y-3 text-xs">
          <div className="flex items-center justify-between">
            <span className="font-bold text-stone-100">
              Audit Detail: {selected.action} ({selected.id})
            </span>
            <button
              type="button"
              onClick={() => setSelected(null)}
              className="text-stone-400 hover:text-stone-200 cursor-pointer"
            >
              Close
            </button>
          </div>
          {selected.approvalReason && (
            <div className="text-emerald-300">
              Approved by {selected.approvedByUsername}: {selected.approvalReason}
            </div>
          )}
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <div>
              <div className="text-stone-400 font-semibold mb-1">Before Snapshot</div>
              <pre className="rounded bg-stone-950 border border-stone-800 p-2.5 overflow-x-auto text-[11px] text-stone-300">
                {selected.beforeJson ? JSON.stringify(JSON.parse(selected.beforeJson), null, 2) : 'null'}
              </pre>
            </div>
            <div>
              <div className="text-stone-400 font-semibold mb-1">After Snapshot</div>
              <pre className="rounded bg-stone-950 border border-stone-800 p-2.5 overflow-x-auto text-[11px] text-stone-300">
                {selected.afterJson ? JSON.stringify(JSON.parse(selected.afterJson), null, 2) : 'null'}
              </pre>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
