import React, { useCallback, useEffect, useState } from 'react';
import { Check, Lock, Save } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { PermissionDto, RoleDto, SessionDto } from '../../types/phase1';
import { formatBpsPercent } from '../../utils/money';

interface Props {
  session: SessionDto;
}

export const RolesPanel: React.FC<Props> = ({ session }) => {
  const canManage = session.permissions.includes('roles.manage');
  const [roles, setRoles] = useState<RoleDto[]>([]);
  const [permissions, setPermissions] = useState<PermissionDto[]>([]);
  const [selectedRoleId, setSelectedRoleId] = useState<string>('');
  const [draftDiscountBps, setDraftDiscountBps] = useState<number>(0);
  const [draftCodes, setDraftCodes] = useState<string[]>([]);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [successMsg, setSuccessMsg] = useState<string | null>(null);

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [rList, pList] = await Promise.all([
        api.listRoles(session.sessionToken),
        api.listPermissions(session.sessionToken),
      ]);
      setRoles(rList);
      setPermissions(pList);
      if (rList.length > 0 && !selectedRoleId) {
        const first = rList[0];
        setSelectedRoleId(first.id);
        setDraftDiscountBps(first.maxDiscountBps);
        setDraftCodes(first.permissionCodes);
      }
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [selectedRoleId, session.sessionToken]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const selectRole = (role: RoleDto) => {
    setSelectedRoleId(role.id);
    setDraftDiscountBps(role.maxDiscountBps);
    setDraftCodes(role.permissionCodes);
    setError(null);
    setSuccessMsg(null);
  };

  const toggleCode = (code: string) => {
    if (!canManage) return;
    setSuccessMsg(null);
    setDraftCodes((prev) =>
      prev.includes(code) ? prev.filter((c) => c !== code) : [...prev, code],
    );
  };

  const handleSave = async () => {
    if (!selectedRoleId) return;
    setSaving(true);
    setError(null);
    setSuccessMsg(null);
    try {
      const updated = await api.updateRolePermissions(session.sessionToken, {
        roleId: selectedRoleId,
        maxDiscountBps: draftDiscountBps,
        permissionCodes: draftCodes,
      });
      setRoles((prev) => prev.map((r) => (r.id === updated.id ? updated : r)));
      setDraftDiscountBps(updated.maxDiscountBps);
      setDraftCodes(updated.permissionCodes);
      setSuccessMsg(`Updated permissions for ${updated.name}.`);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const selectedRole = roles.find((r) => r.id === selectedRoleId);

  // Group permissions by module
  const grouped = permissions.reduce<Record<string, PermissionDto[]>>((acc, perm) => {
    if (!acc[perm.module]) acc[perm.module] = [];
    acc[perm.module].push(perm);
    return acc;
  }, {});

  if (loading) {
    return <div className="text-sm text-stone-400">Loading roles and permissions...</div>;
  }

  return (
    <div className="space-y-5">
      <div>
        <h2 className="text-lg font-bold text-stone-100">Roles &amp; Backend Permissions</h2>
        <p className="text-xs text-stone-400">
          Permissions and discount caps are enforced directly inside the Rust backend.
        </p>
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-2.5 text-sm text-red-200">
          {error}
        </div>
      )}
      {successMsg && (
        <div className="rounded-lg border border-emerald-500/40 bg-emerald-950/50 px-4 py-2.5 text-sm text-emerald-200">
          {successMsg}
        </div>
      )}

      <div className="grid grid-cols-1 lg:grid-cols-4 gap-5">
        <div className="space-y-2">
          {roles.map((r) => (
            <button
              key={r.id}
              type="button"
              onClick={() => selectRole(r)}
              className={`w-full text-left rounded-xl border p-3.5 transition cursor-pointer ${
                r.id === selectedRoleId
                  ? 'bg-amber-600/15 border-amber-500/60 text-stone-100'
                  : 'bg-stone-900 border-stone-800 text-stone-300 hover:bg-stone-800/60'
              }`}
            >
              <div className="flex items-center justify-between">
                <span className="font-semibold text-sm">{r.name}</span>
                <span className="text-xs text-amber-400">
                  Max Disc {formatBpsPercent(r.maxDiscountBps)}
                </span>
              </div>
              <p className="text-xs text-stone-400 mt-1">{r.description}</p>
            </button>
          ))}
        </div>

        {selectedRole && (
          <div className="lg:col-span-3 bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-5">
            <div className="flex flex-wrap items-center justify-between gap-4 pb-4 border-b border-stone-800">
              <div>
                <h3 className="text-base font-bold text-stone-100 flex items-center gap-2">
                  <Lock className="w-4 h-4 text-amber-400" />
                  {selectedRole.name} ({draftCodes.length} permissions)
                </h3>
                <p className="text-xs text-stone-400 mt-0.5">{selectedRole.description}</p>
              </div>

              <div className="flex items-center gap-3">
                <label className="text-xs text-stone-400">
                  Max Discount (%):
                  <input
                    type="number"
                    min={0}
                    max={100}
                    step={1}
                    disabled={!canManage}
                    value={Math.round(draftDiscountBps / 100)}
                    onChange={(e) =>
                      setDraftDiscountBps(
                        Math.min(100, Math.max(0, Number(e.target.value) || 0)) * 100,
                      )
                    }
                    className="ml-2 w-20 rounded bg-stone-950 border border-stone-700 px-2 py-1 text-xs text-stone-100"
                  />
                </label>

                {canManage && (
                  <button
                    type="button"
                    disabled={saving}
                    onClick={handleSave}
                    className="inline-flex items-center gap-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-3.5 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
                  >
                    <Save className="w-3.5 h-3.5" />
                    {saving ? 'Saving...' : 'Save Role'}
                  </button>
                )}
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              {Object.entries(grouped).map(([module, perms]) => (
                <div
                  key={module}
                  className="rounded-lg bg-stone-950/70 border border-stone-800 p-3.5 space-y-2"
                >
                  <div className="text-xs font-bold uppercase tracking-wider text-amber-400">
                    {module}
                  </div>
                  <div className="space-y-1.5">
                    {perms.map((p) => {
                      const checked = draftCodes.includes(p.code);
                      return (
                        <button
                          key={p.id}
                          type="button"
                          disabled={!canManage}
                          onClick={() => toggleCode(p.code)}
                          className={`w-full flex items-start gap-2.5 rounded-md p-2 text-left transition ${
                            canManage ? 'hover:bg-stone-800/70 cursor-pointer' : 'cursor-default'
                          }`}
                        >
                          <span
                            className={`mt-0.5 w-4 h-4 rounded border flex items-center justify-center shrink-0 ${
                              checked
                                ? 'bg-amber-600 border-amber-500 text-stone-950'
                                : 'border-stone-600 bg-stone-900'
                            }`}
                          >
                            {checked && <Check className="w-3 h-3 stroke-[3]" />}
                          </span>
                          <span>
                            <span className="block font-mono text-xs text-stone-200">{p.code}</span>
                            <span className="block text-[11px] text-stone-400">{p.description}</span>
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
