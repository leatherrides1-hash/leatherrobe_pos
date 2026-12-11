import React, { useState } from 'react';
import { ShieldAlert, X } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { ManagerApprovalDto } from '../../types/phase1';

interface Props {
  sessionToken: string;
  actionType: string;
  targetEntity: string;
  targetId: string;
  title: string;
  description: string;
  onApproved: (approval: ManagerApprovalDto) => void;
  onCancel: () => void;
}

export const ManagerApprovalModal: React.FC<Props> = ({
  sessionToken,
  actionType,
  targetEntity,
  targetId,
  title,
  description,
  onApproved,
  onCancel,
}) => {
  const [managerUsername, setManagerUsername] = useState('');
  const [managerSecret, setManagerSecret] = useState('');
  const [reason, setReason] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setSubmitting(true);
    try {
      const approval = await api.verifyManagerApproval(sessionToken, {
        managerUsername,
        managerSecret,
        actionType,
        targetEntity,
        targetId,
        reason,
      });
      onApproved(approval);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
      <div className="w-full max-w-md bg-stone-900 border border-amber-500/40 rounded-xl shadow-2xl p-6">
        <div className="flex items-start justify-between mb-4">
          <div className="flex items-center gap-2.5">
            <ShieldAlert className="w-5 h-5 text-amber-400 shrink-0" />
            <div>
              <h3 className="text-base font-bold text-stone-100">{title}</h3>
              <p className="text-xs text-stone-400">{description}</p>
            </div>
          </div>
          <button
            type="button"
            onClick={onCancel}
            className="text-stone-400 hover:text-stone-200 p-1 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {error && (
          <div className="mb-3 rounded-lg border border-red-500/40 bg-red-950/50 px-3 py-2 text-xs text-red-200">
            {error}
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-3">
          <div>
            <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
              Manager Username
            </label>
            <input
              type="text"
              required
              autoFocus
              value={managerUsername}
              onChange={(e) => setManagerUsername(e.target.value)}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
            />
          </div>
          <div>
            <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
              Manager Password or 4–6 Digit PIN
            </label>
            <input
              type="password"
              required
              value={managerSecret}
              onChange={(e) => setManagerSecret(e.target.value)}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
            />
          </div>
          <div>
            <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
              Reason
            </label>
            <input
              type="text"
              required
              minLength={3}
              placeholder="Explain why approval is needed"
              value={reason}
              onChange={(e) => setReason(e.target.value)}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
            />
          </div>
          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={onCancel}
              className="rounded-lg border border-stone-700 px-4 py-2 text-xs font-semibold text-stone-300 hover:bg-stone-800 cursor-pointer"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={submitting}
              className="rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-4 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
            >
              {submitting ? 'Verifying...' : 'Authorize & Log'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
