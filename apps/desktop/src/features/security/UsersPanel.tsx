import React, { useCallback, useEffect, useState } from 'react';
import { Plus, UserCheck, UserX, Edit3 } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { LocationDto, RoleDto, SessionDto, UserDto } from '../../types/phase1';

interface Props {
  session: SessionDto;
}

export const UsersPanel: React.FC<Props> = ({ session }) => {
  const canManage = session.permissions.includes('users.manage');
  const [users, setUsers] = useState<UserDto[]>([]);
  const [roles, setRoles] = useState<RoleDto[]>([]);
  const [locations, setLocations] = useState<LocationDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [modalMode, setModalMode] = useState<'create' | 'edit' | null>(null);
  const [editingUser, setEditingUser] = useState<UserDto | null>(null);

  // Form state
  const [username, setUsername] = useState('');
  const [fullName, setFullName] = useState('');
  const [password, setPassword] = useState('');
  const [pin, setPin] = useState('');
  const [roleId, setRoleId] = useState('');
  const [defaultLocationId, setDefaultLocationId] = useState('');
  const [locationIds, setLocationIds] = useState<string[]>([]);
  const [isActive, setIsActive] = useState(true);
  const [saving, setSaving] = useState(false);

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [uList, rList, lList] = await Promise.all([
        api.listUsers(session.sessionToken),
        api.listRoles(session.sessionToken),
        api.listLocations(session.sessionToken),
      ]);
      setUsers(uList);
      setRoles(rList);
      setLocations(lList);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [session.sessionToken]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const openCreate = () => {
    const defaultRole = roles.find((r) => r.name === 'CASHIER')?.id ?? roles[0]?.id ?? '';
    const defaultLoc = locations[0]?.id ?? '';
    setEditingUser(null);
    setUsername('');
    setFullName('');
    setPassword('');
    setPin('');
    setRoleId(defaultRole);
    setDefaultLocationId(defaultLoc);
    setLocationIds(defaultLoc ? [defaultLoc] : []);
    setIsActive(true);
    setError(null);
    setModalMode('create');
  };

  const openEdit = (user: UserDto) => {
    setEditingUser(user);
    setUsername(user.username);
    setFullName(user.fullName);
    setPassword('');
    setPin('');
    setRoleId(user.roleId);
    setDefaultLocationId(user.defaultLocationId);
    setLocationIds(user.locationIds);
    setIsActive(user.isActive);
    setError(null);
    setModalMode('edit');
  };

  const toggleLocation = (locId: string) => {
    setLocationIds((prev) =>
      prev.includes(locId) ? prev.filter((id) => id !== locId) : [...prev, locId],
    );
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      if (modalMode === 'create') {
        await api.createUser(session.sessionToken, {
          username,
          fullName,
          password,
          pin: pin.trim() || undefined,
          roleId,
          defaultLocationId,
          locationIds,
        });
      } else if (modalMode === 'edit' && editingUser) {
        await api.updateUser(session.sessionToken, {
          userId: editingUser.id,
          fullName,
          roleId,
          defaultLocationId,
          locationIds,
          isActive,
          resetPassword: password.trim() || undefined,
          resetPin: pin.trim() || undefined,
        });
      }
      setModalMode(null);
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-bold text-stone-100">User Accounts &amp; Branch Access</h2>
          <p className="text-xs text-stone-400">
            Manage staff credentials, roles, manager PINs, and allowed factory/outlet locations.
          </p>
        </div>
        {canManage && (
          <button
            type="button"
            onClick={openCreate}
            className="inline-flex items-center gap-2 rounded-lg bg-amber-600 hover:bg-amber-500 px-3.5 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
          >
            <Plus className="w-4 h-4" />
            New User
          </button>
        )}
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-2.5 text-sm text-red-200">
          {error}
        </div>
      )}

      <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
        {loading ? (
          <div className="p-6 text-sm text-stone-400">Loading users...</div>
        ) : (
          <table className="w-full text-left text-sm">
            <thead className="bg-stone-950/70 text-xs uppercase text-stone-400 border-b border-stone-800">
              <tr>
                <th className="px-4 py-3">Username</th>
                <th className="px-4 py-3">Full Name</th>
                <th className="px-4 py-3">Role</th>
                <th className="px-4 py-3">Default Branch</th>
                <th className="px-4 py-3">PIN</th>
                <th className="px-4 py-3">Status</th>
                {canManage && <th className="px-4 py-3 text-right">Actions</th>}
              </tr>
            </thead>
            <tbody className="divide-y divide-stone-800">
              {users.map((u) => (
                <tr key={u.id} className="hover:bg-stone-800/40">
                  <td className="px-4 py-3 font-mono text-amber-300">{u.username}</td>
                  <td className="px-4 py-3 text-stone-100">{u.fullName}</td>
                  <td className="px-4 py-3">
                    <span className="rounded-md bg-stone-800 border border-stone-700 px-2 py-0.5 text-xs font-medium text-stone-200">
                      {u.roleName}
                    </span>
                  </td>
                  <td className="px-4 py-3 text-stone-300">{u.defaultLocationName}</td>
                  <td className="px-4 py-3 text-xs text-stone-400">
                    {u.hasPin ? 'Configured' : '—'}
                  </td>
                  <td className="px-4 py-3">
                    {u.isActive ? (
                      <span className="inline-flex items-center gap-1 text-xs text-emerald-400">
                        <UserCheck className="w-3.5 h-3.5" /> Active
                      </span>
                    ) : (
                      <span className="inline-flex items-center gap-1 text-xs text-red-400">
                        <UserX className="w-3.5 h-3.5" /> Inactive
                      </span>
                    )}
                  </td>
                  {canManage && (
                    <td className="px-4 py-3 text-right">
                      <button
                        type="button"
                        onClick={() => openEdit(u)}
                        className="inline-flex items-center gap-1 rounded border border-stone-700 px-2.5 py-1 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
                      >
                        <Edit3 className="w-3.5 h-3.5" /> Edit
                      </button>
                    </td>
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {modalMode && (
        <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
          <div className="w-full max-w-lg bg-stone-900 border border-stone-700 rounded-xl p-6 shadow-2xl">
            <h3 className="text-base font-bold text-stone-100 mb-4">
              {modalMode === 'create' ? 'Create Staff User' : `Edit User: ${username}`}
            </h3>
            <form onSubmit={handleSave} className="space-y-3.5">
              {modalMode === 'create' && (
                <div>
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    Username
                  </label>
                  <input
                    type="text"
                    required
                    minLength={3}
                    value={username}
                    onChange={(e) => setUsername(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
                  />
                </div>
              )}

              <div>
                <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                  Full Name
                </label>
                <input
                  type="text"
                  required
                  minLength={2}
                  value={fullName}
                  onChange={(e) => setFullName(e.target.value)}
                  className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    Role
                  </label>
                  <select
                    value={roleId}
                    onChange={(e) => setRoleId(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
                  >
                    {roles.map((r) => (
                      <option key={r.id} value={r.id}>
                        {r.name}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    Default Location
                  </label>
                  <select
                    value={defaultLocationId}
                    onChange={(e) => setDefaultLocationId(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
                  >
                    {locations.map((l) => (
                      <option key={l.id} value={l.id}>
                        {l.name}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              <div>
                <label className="block text-xs font-semibold uppercase text-stone-400 mb-1.5">
                  Allowed Locations
                </label>
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                  {locations.map((l) => (
                    <label
                      key={l.id}
                      className="flex items-center gap-2 rounded-lg bg-stone-950 border border-stone-800 px-3 py-2 text-xs text-stone-200 cursor-pointer"
                    >
                      <input
                        type="checkbox"
                        checked={locationIds.includes(l.id) || defaultLocationId === l.id}
                        disabled={defaultLocationId === l.id}
                        onChange={() => toggleLocation(l.id)}
                      />
                      <span>
                        [{l.code}] {l.name}
                      </span>
                    </label>
                  ))}
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    {modalMode === 'create' ? 'Password (min 8)' : 'Reset Password (optional)'}
                  </label>
                  <input
                    type="password"
                    required={modalMode === 'create'}
                    minLength={8}
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    {modalMode === 'create' ? 'Override PIN (4-6 digits)' : 'Reset PIN (optional)'}
                  </label>
                  <input
                    type="password"
                    inputMode="numeric"
                    pattern="[0-9]{4,6}"
                    value={pin}
                    onChange={(e) => setPin(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
                  />
                </div>
              </div>

              {modalMode === 'edit' && (
                <label className="flex items-center gap-2 text-xs text-stone-200 cursor-pointer pt-1">
                  <input
                    type="checkbox"
                    checked={isActive}
                    onChange={(e) => setIsActive(e.target.checked)}
                  />
                  Account Active (unchecking immediately revokes active sessions)
                </label>
              )}

              <div className="flex justify-end gap-2 pt-3 border-t border-stone-800">
                <button
                  type="button"
                  onClick={() => setModalMode(null)}
                  className="rounded-lg border border-stone-700 px-4 py-2 text-xs font-semibold text-stone-300 hover:bg-stone-800 cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={saving}
                  className="rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-4 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
                >
                  {saving ? 'Saving...' : 'Save User'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
