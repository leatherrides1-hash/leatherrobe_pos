import React, { useCallback, useEffect, useState } from 'react';
import { Building2, Edit3, Factory, Plus, Store, Warehouse } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { LocationDto, SessionDto } from '../../types/phase1';

interface Props {
  session: SessionDto;
  onLocationsChanged: () => void;
}

export const LocationsPanel: React.FC<Props> = ({ session, onLocationsChanged }) => {
  const canManage = session.permissions.includes('locations.manage');
  const [locations, setLocations] = useState<LocationDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [modalMode, setModalMode] = useState<'create' | 'edit' | null>(null);
  const [editing, setEditing] = useState<LocationDto | null>(null);

  const [code, setCode] = useState('');
  const [name, setName] = useState('');
  const [locationType, setLocationType] = useState<'FACTORY' | 'WAREHOUSE' | 'OUTLET'>('WAREHOUSE');
  const [invoicePrefix, setInvoicePrefix] = useState('');
  const [address, setAddress] = useState('');
  const [phone, setPhone] = useState('');
  const [isActive, setIsActive] = useState(true);
  const [saving, setSaving] = useState(false);

  const loadLocations = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const list = await api.listLocations(session.sessionToken);
      setLocations(list);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [session.sessionToken]);

  useEffect(() => {
    void loadLocations();
  }, [loadLocations]);

  const openCreate = () => {
    setEditing(null);
    setCode('');
    setName('');
    setLocationType('WAREHOUSE');
    setInvoicePrefix('');
    setAddress('');
    setPhone('');
    setIsActive(true);
    setError(null);
    setModalMode('create');
  };

  const openEdit = (loc: LocationDto) => {
    setEditing(loc);
    setCode(loc.code);
    setName(loc.name);
    setLocationType(loc.locationType);
    setInvoicePrefix(loc.invoicePrefix);
    setAddress(loc.address);
    setPhone(loc.phone);
    setIsActive(loc.isActive);
    setError(null);
    setModalMode('edit');
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await api.saveLocation(session.sessionToken, {
        locationId: editing?.id,
        code: editing ? undefined : code,
        name,
        locationType: editing ? undefined : locationType,
        invoicePrefix: editing ? undefined : invoicePrefix,
        address,
        phone,
        isActive,
      });
      setModalMode(null);
      await loadLocations();
      onLocationsChanged();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const typeIcon = (t: LocationDto['locationType']) => {
    if (t === 'FACTORY') return <Factory className="w-4 h-4 text-amber-400" />;
    if (t === 'WAREHOUSE') return <Warehouse className="w-4 h-4 text-sky-400" />;
    return <Store className="w-4 h-4 text-emerald-400" />;
  };

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-bold text-stone-100">Factories, Warehouses &amp; Outlets</h2>
          <p className="text-xs text-stone-400">
            Add new warehouses or retail outlets at any time with separate stock balances and branch document prefixes.
          </p>
        </div>
        {canManage && (
          <button
            type="button"
            onClick={openCreate}
            className="inline-flex items-center gap-2 rounded-lg bg-amber-600 hover:bg-amber-500 px-3.5 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
          >
            <Plus className="w-4 h-4" />
            Add Location
          </button>
        )}
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-2.5 text-sm text-red-200">
          {error}
        </div>
      )}

      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {loading ? (
          <div className="text-sm text-stone-400">Loading locations...</div>
        ) : (
          locations.map((loc) => (
            <div
              key={loc.id}
              className="bg-stone-900 border border-stone-800 rounded-xl p-4 flex flex-col justify-between gap-3"
            >
              <div>
                <div className="flex items-center justify-between">
                  <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-stone-300">
                    {typeIcon(loc.locationType)}
                    {loc.locationType}
                  </span>
                  <span
                    className={`rounded px-2 py-0.5 text-[11px] font-semibold ${
                      loc.isActive
                        ? 'bg-emerald-950/70 text-emerald-300 border border-emerald-700/40'
                        : 'bg-red-950/70 text-red-300 border border-red-700/40'
                    }`}
                  >
                    {loc.isActive ? 'Active' : 'Inactive'}
                  </span>
                </div>
                <div className="text-base font-bold text-stone-100 mt-2">{loc.name}</div>
                <div className="text-xs font-mono text-amber-400 mt-0.5">
                  Code: {loc.code} · Prefix: {loc.invoicePrefix}
                </div>
                {loc.address && <div className="text-xs text-stone-400 mt-2">{loc.address}</div>}
                {loc.phone && <div className="text-xs text-stone-400">{loc.phone}</div>}
              </div>

              {canManage && (
                <div className="pt-2 border-t border-stone-800 flex justify-end">
                  <button
                    type="button"
                    onClick={() => openEdit(loc)}
                    className="inline-flex items-center gap-1 rounded border border-stone-700 px-2.5 py-1 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
                  >
                    <Edit3 className="w-3.5 h-3.5" /> Edit
                  </button>
                </div>
              )}
            </div>
          ))
        )}
      </div>

      {modalMode && (
        <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
          <div className="w-full max-w-lg bg-stone-900 border border-stone-700 rounded-xl p-6 shadow-2xl">
            <h3 className="text-base font-bold text-stone-100 flex items-center gap-2 mb-4">
              <Building2 className="w-4 h-4 text-amber-400" />
              {modalMode === 'create' ? 'Add New Location' : `Edit Location: ${editing?.code}`}
            </h3>
            <form onSubmit={handleSave} className="space-y-3.5">
              {modalMode === 'create' && (
                <div className="grid grid-cols-3 gap-3">
                  <div>
                    <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                      Code
                    </label>
                    <input
                      type="text"
                      required
                      placeholder="WH-01"
                      value={code}
                      onChange={(e) => setCode(e.target.value.toUpperCase())}
                      className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 font-mono"
                    />
                  </div>
                  <div>
                    <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                      Type
                    </label>
                    <select
                      value={locationType}
                      onChange={(e) =>
                        setLocationType(e.target.value as 'FACTORY' | 'WAREHOUSE' | 'OUTLET')
                      }
                      className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                    >
                      <option value="OUTLET">OUTLET</option>
                      <option value="WAREHOUSE">WAREHOUSE</option>
                      <option value="FACTORY">FACTORY</option>
                    </select>
                  </div>
                  <div>
                    <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                      Doc Prefix
                    </label>
                    <input
                      type="text"
                      required
                      placeholder="WH1"
                      value={invoicePrefix}
                      onChange={(e) => setInvoicePrefix(e.target.value.toUpperCase())}
                      className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 font-mono"
                    />
                  </div>
                </div>
              )}

              <div>
                <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                  Location Name
                </label>
                <input
                  type="text"
                  required
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                />
              </div>

              <div>
                <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                  Address
                </label>
                <input
                  type="text"
                  value={address}
                  onChange={(e) => setAddress(e.target.value)}
                  className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                />
              </div>

              <div>
                <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                  Phone
                </label>
                <input
                  type="text"
                  value={phone}
                  onChange={(e) => setPhone(e.target.value)}
                  className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                />
              </div>

              {modalMode === 'edit' && (
                <label className="flex items-center gap-2 text-xs text-stone-200 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={isActive}
                    onChange={(e) => setIsActive(e.target.checked)}
                  />
                  Location Active (requires zero stock and no open transfers to deactivate)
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
                  {saving ? 'Saving...' : 'Save Location'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
