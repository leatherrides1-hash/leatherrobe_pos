import React, { useCallback, useEffect, useState } from 'react';
import { Printer, Save } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { SessionDto } from '../../types/phase1';
import type { ReceiptSettingsDto } from '../../types/phase3';

interface Props {
  session: SessionDto;
}

export const SettingsPanel: React.FC<Props> = ({ session }) => {
  const canManage = session.permissions.includes('settings.manage');
  const [form, setForm] = useState<ReceiptSettingsDto>({
    storeName: '',
    address: '',
    phone: '',
    footer: '',
    paperWidthMm: 80,
    autoPrint: false,
  });
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);

  const loadSettings = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const s = await api.getReceiptSettings(session.sessionToken);
      setForm(s);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [session.sessionToken]);

  useEffect(() => {
    void loadSettings();
  }, [loadSettings]);

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setError(null);
    setSuccess(null);
    try {
      const updated = await api.saveReceiptSettings(session.sessionToken, form);
      setForm(updated);
      setSuccess(`Saved receipt settings for ${session.locationCode}.`);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  if (loading) {
    return <div className="text-sm text-stone-400">Loading receipt settings...</div>;
  }

  return (
    <div className="max-w-xl space-y-5">
      <div>
        <h2 className="text-lg font-bold text-stone-100 flex items-center gap-2">
          <Printer className="w-5 h-5 text-amber-400" />
          Receipt &amp; Thermal Printer Settings ({session.locationCode})
        </h2>
        <p className="text-xs text-stone-400">
          Configure thermal paper width (80mm or 58mm) and receipt header/footer for this branch.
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

      <form
        onSubmit={handleSave}
        className="bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-4"
      >
        <div>
          <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
            Store / Branch Display Name
          </label>
          <input
            type="text"
            required
            disabled={!canManage}
            value={form.storeName}
            onChange={(e) => setForm((f) => ({ ...f, storeName: e.target.value }))}
            className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
          />
        </div>
        <div>
          <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
            Branch Address
          </label>
          <input
            type="text"
            disabled={!canManage}
            value={form.address}
            onChange={(e) => setForm((f) => ({ ...f, address: e.target.value }))}
            className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
          />
        </div>
        <div className="grid grid-cols-2 gap-3">
          <div>
            <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
              Phone
            </label>
            <input
              type="text"
              disabled={!canManage}
              value={form.phone}
              onChange={(e) => setForm((f) => ({ ...f, phone: e.target.value }))}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
            />
          </div>
          <div>
            <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
              Thermal Paper Width
            </label>
            <select
              disabled={!canManage}
              value={form.paperWidthMm}
              onChange={(e) =>
                setForm((f) => ({ ...f, paperWidthMm: Number(e.target.value) }))
              }
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
            >
              <option value={80}>80 mm (Standard Thermal)</option>
              <option value={58}>58 mm (Compact Thermal)</option>
            </select>
          </div>
        </div>
        <div>
          <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
            Receipt Footer Message
          </label>
          <input
            type="text"
            disabled={!canManage}
            value={form.footer}
            onChange={(e) => setForm((f) => ({ ...f, footer: e.target.value }))}
            className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
          />
        </div>
        <label className="flex items-center gap-2 text-xs text-stone-200 cursor-pointer">
          <input
            type="checkbox"
            disabled={!canManage}
            checked={form.autoPrint}
            onChange={(e) => setForm((f) => ({ ...f, autoPrint: e.target.checked }))}
          />
          Prompt print automatically after sale completion
        </label>

        {canManage && (
          <button
            type="submit"
            disabled={saving}
            className="inline-flex items-center gap-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-4 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
          >
            <Save className="w-3.5 h-3.5" />
            {saving ? 'Saving...' : 'Save Settings'}
          </button>
        )}
      </form>
    </div>
  );
};
