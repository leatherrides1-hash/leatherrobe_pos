import React, { useState } from 'react';
import { CheckCircle2, Key, MapPin, ShieldCheck } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { LocationDto, ManagerApprovalDto, SessionDto } from '../../types/phase1';
import { formatBpsPercent, formatPkr } from '../../utils/money';
import { ManagerApprovalModal } from '../auth/ManagerApprovalModal';

interface Props {
  session: SessionDto;
  locations: LocationDto[];
}

export const SecurityOverview: React.FC<Props> = ({ session, locations }) => {
  const [currentPassword, setCurrentPassword] = useState('');
  const [newPassword, setNewPassword] = useState('');
  const [pwdMsg, setPwdMsg] = useState<string | null>(null);
  const [pwdErr, setPwdErr] = useState<string | null>(null);
  const [showApprovalModal, setShowApprovalModal] = useState(false);
  const [lastApproval, setLastApproval] = useState<ManagerApprovalDto | null>(null);

  const handlePasswordChange = async (e: React.FormEvent) => {
    e.preventDefault();
    setPwdMsg(null);
    setPwdErr(null);
    try {
      await api.changeOwnPassword(session.sessionToken, {
        currentPassword,
        newPassword,
      });
      setCurrentPassword('');
      setNewPassword('');
      setPwdMsg('Password updated and recorded in audit logs.');
    } catch (err) {
      setPwdErr(err instanceof ApiError ? err.message : String(err));
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-lg font-bold text-stone-100">
          Phase 1 Workspace — Core Platform, Security &amp; Audit
        </h2>
        <p className="text-xs text-stone-400">
          Offline SQLite (WAL), Argon2id authentication, backend RBAC, PKR paisa ledger helpers ({formatPkr(10000)}), and immutable audit logs.
        </p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
          <div className="text-xs text-stone-400 uppercase font-semibold">Signed-In User</div>
          <div className="text-base font-bold text-stone-100 mt-1">{session.fullName}</div>
          <div className="text-xs text-amber-400 font-mono mt-0.5">
            @{session.username} · {session.roleName}
          </div>
          <div className="text-xs text-stone-400 mt-2">
            Max POS Discount: {formatBpsPercent(session.maxDiscountBps)}
          </div>
        </div>

        <div className="bg-stone-900 border border-stone-800 rounded-xl p-4">
          <div className="text-xs text-stone-400 uppercase font-semibold">Active Branch</div>
          <div className="text-base font-bold text-stone-100 mt-1 flex items-center gap-1.5">
            <MapPin className="w-4 h-4 text-amber-400" />
            {session.locationName}
          </div>
          <div className="text-xs text-stone-400 mt-1">
            Type: {session.locationType} · Code: {session.locationCode}
          </div>
          <div className="text-xs text-emerald-400 mt-2">
            {locations.length} active locations configured
          </div>
        </div>

        <div className="bg-stone-900 border border-stone-800 rounded-xl p-4 flex flex-col justify-between">
          <div>
            <div className="text-xs text-stone-400 uppercase font-semibold">
              Manager Override Engine
            </div>
            <p className="text-xs text-stone-300 mt-1">
              Verify manager password or 4–6 digit PIN against backend RBAC &amp; audit trail.
            </p>
          </div>
          <div className="mt-3">
            <button
              type="button"
              onClick={() => setShowApprovalModal(true)}
              className="inline-flex items-center gap-1.5 rounded-lg bg-amber-600/20 border border-amber-500/40 hover:bg-amber-600/30 px-3 py-1.5 text-xs font-semibold text-amber-300 cursor-pointer"
            >
              <ShieldCheck className="w-4 h-4" />
              Verify Manager Override
            </button>
            {lastApproval && (
              <div className="mt-2 flex items-center gap-1 text-[11px] text-emerald-400">
                <CheckCircle2 className="w-3.5 h-3.5" />
                Approved #{lastApproval.approvalId.slice(0, 8)}
              </div>
            )}
          </div>
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <div className="bg-stone-900 border border-stone-800 rounded-xl p-5">
          <h3 className="text-sm font-bold text-stone-100 flex items-center gap-2 mb-3">
            <Key className="w-4 h-4 text-amber-400" />
            Change My Password
          </h3>
          {pwdErr && (
            <div className="mb-3 rounded bg-red-950/50 border border-red-500/40 px-3 py-2 text-xs text-red-200">
              {pwdErr}
            </div>
          )}
          {pwdMsg && (
            <div className="mb-3 rounded bg-emerald-950/50 border border-emerald-500/40 px-3 py-2 text-xs text-emerald-200">
              {pwdMsg}
            </div>
          )}
          <form onSubmit={handlePasswordChange} className="space-y-3">
            <div>
              <label className="block text-xs text-stone-400 mb-1">Current Password</label>
              <input
                type="password"
                required
                value={currentPassword}
                onChange={(e) => setCurrentPassword(e.target.value)}
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-xs text-stone-400 mb-1">New Password (min 8 chars)</label>
              <input
                type="password"
                required
                minLength={8}
                value={newPassword}
                onChange={(e) => setNewPassword(e.target.value)}
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
              />
            </div>
            <button
              type="submit"
              className="rounded-lg bg-stone-800 hover:bg-stone-700 border border-stone-600 px-4 py-2 text-xs font-semibold text-stone-100 cursor-pointer"
            >
              Update Password
            </button>
          </form>
        </div>

        <div className="bg-stone-900 border border-stone-800 rounded-xl p-5">
          <h3 className="text-sm font-bold text-stone-100 mb-3">
            Active Role Permissions ({session.permissions.length})
          </h3>
          <div className="flex flex-wrap gap-1.5 max-h-52 overflow-y-auto">
            {session.permissions.map((perm) => (
              <span
                key={perm}
                className="rounded bg-stone-950 border border-stone-800 px-2 py-1 font-mono text-[11px] text-stone-300"
              >
                {perm}
              </span>
            ))}
          </div>
        </div>
      </div>

      {showApprovalModal && (
        <ManagerApprovalModal
          sessionToken={session.sessionToken}
          actionType="SECURITY_VERIFICATION"
          targetEntity="session"
          targetId={session.userId}
          title="Manager Approval Verification"
          description="Enter a manager username and password or PIN. This action is logged to audit_logs."
          onApproved={(approval) => {
            setLastApproval(approval);
            setShowApprovalModal(false);
          }}
          onCancel={() => setShowApprovalModal(false)}
        />
      )}
    </div>
  );
};
