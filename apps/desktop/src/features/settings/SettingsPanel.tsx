import React, { useCallback, useEffect, useState } from 'react';
import { Printer, Save, Sliders } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { SessionDto } from '../../types/phase1';
import type { ReceiptSettingsDto } from '../../types/phase3';
import type { SystemSettingsDto } from '../../types/phase5';

interface Props {
  session: SessionDto;
}

export const SettingsPanel: React.FC<Props> = ({ session }) => {
  const canManage = session.permissions.includes('settings.manage');
  const [receiptForm, setReceiptForm] = useState<ReceiptSettingsDto>({
    storeName: '',
    address: '',
    phone: '',
    footer: '',
    paperWidthMm: 80,
    autoPrint: false,
  });
  const [systemForm, setSystemForm] = useState<SystemSettingsDto>({
    businessName: 'LeatherRobeInds',
    centralServerUrl: 'http://127.0.0.1:4000',
    syncIntervalSeconds: 60,
    defaultLowStockThreshold: 3,
    backupDirectory: '',
  });
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);

  const loadSettings = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [rec, sys] = await Promise.all([
        api.getReceiptSettings(session.sessionToken),
        api.getSystemSettings(session.sessionToken),
      ]);
      setReceiptForm(rec);
      setSystemForm(sys);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [session.sessionToken]);

  useEffect(() => {
    void loadSettings();
  }, [loadSettings]);

  const handleSaveReceipt = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setError(null);
    setSuccess(null);
    try {
      const updated = await api.saveReceiptSettings(session.sessionToken, receiptForm);
      setReceiptForm(updated);
      setSuccess(`Saved receipt settings for ${session.locationCode}.`);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleSaveSystem = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setError(null);
    setSuccess(null);
    try {
      const updated = await api.saveSystemSettings(session.sessionToken, systemForm);
      setSystemForm(updated);
      setSuccess('Saved global system & sync settings.');
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  if (loading) {
    return <div className="text-sm text-stone-400">Loading settings...</div>;
  }

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-lg font-bold text-stone-100">System &amp; Receipt Settings</h2>
        <p className="text-xs text-stone-400">
          Configure branch thermal printer settings and global business / central server parameters.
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

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        <form
          onSubmit={handleSaveReceipt}
          className="bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-4"
        >
          <div className="text-sm font-bold text-stone-100 flex items-center gap-2">
            <Printer className="w-4 h-4 text-amber-400" />
            Receipt &amp; Thermal Printer ({session.locationCode})
          </div>
          <div>
            <label className="block text-xs text-stone-400 mb-1">Store / Branch Display Name</label>
            <input
              type="text"
              required
              disabled={!canManage}
              value={receiptForm.storeName}
              onChange={(e) => setReceiptForm((f) => ({ ...f, storeName: e.target.value }))}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
            />
          </div>
          <div>
            <label className="block text-xs text-stone-400 mb-1">Branch Address</label>
            <input
              type="text"
              disabled={!canManage}
              value={receiptForm.address}
              onChange={(e) => setReceiptForm((f) => ({ ...f, address: e.target.value }))}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
            />
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs text-stone-400 mb-1">Phone</label>
              <input
                type="text"
                disabled={!canManage}
                value={receiptForm.phone}
                onChange={(e) => setReceiptForm((f) => ({ ...f, phone: e.target.value }))}
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
              />
            </div>
            <div>
              <label className="block text-xs text-stone-400 mb-1">Thermal Paper Width</label>
              <select
                disabled={!canManage}
                value={receiptForm.paperWidthMm}
                onChange={(e) =>
                  setReceiptForm((f) => ({ ...f, paperWidthMm: Number(e.target.value) }))
                }
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
              >
                <option value={80}>80 mm (Standard Thermal)</option>
                <option value={58}>58 mm (Compact Thermal)</option>
              </select>
            </div>
          </div>
          <div>
            <label className="block text-xs text-stone-400 mb-1">Receipt Footer</label>
            <input
              type="text"
              disabled={!canManage}
              value={receiptForm.footer}
              onChange={(e) => setReceiptForm((f) => ({ ...f, footer: e.target.value }))}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
            />
          </div>
          <label className="flex items-center gap-2 text-xs text-stone-200 cursor-pointer">
            <input
              type="checkbox"
              disabled={!canManage}
              checked={receiptForm.autoPrint}
              onChange={(e) => setReceiptForm((f) => ({ ...f, autoPrint: e.target.checked }))}
            />
            Prompt print automatically after sale completion
          </label>
          {canManage && (
            <button
              type="submit"
              disabled={saving}
              className="inline-flex items-center gap-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-4 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
            >
              <Save className="w-3.5 h-3.5" /> Save Receipt Settings
            </button>
          )}
        </form>

        <form
          onSubmit={handleSaveSystem}
          className="bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-4"
        >
          <div className="text-sm font-bold text-stone-100 flex items-center gap-2">
            <Sliders className="w-4 h-4 text-amber-400" />
            Global System &amp; Central Server
          </div>
          <div>
            <label className="block text-xs text-stone-400 mb-1">Business Name</label>
            <input
              type="text"
              required
              disabled={!canManage}
              value={systemForm.businessName}
              onChange={(e) => setSystemForm((f) => ({ ...f, businessName: e.target.value }))}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
            />
          </div>
          <div>
            <label className="block text-xs text-stone-400 mb-1">Central Server URL</label>
            <input
              type="text"
              disabled={!canManage}
              value={systemForm.centralServerUrl}
              onChange={(e) => setSystemForm((f) => ({ ...f, centralServerUrl: e.target.value }))}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm font-mono text-stone-100"
            />
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs text-stone-400 mb-1">Sync Interval (sec)</label>
              <input
                type="number"
                min={10}
                max={3600}
                disabled={!canManage}
                value={systemForm.syncIntervalSeconds}
                onChange={(e) =>
                  setSystemForm((f) => ({
                    ...f,
                    syncIntervalSeconds: Number(e.target.value) || 60,
                  }))
                }
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm font-mono text-stone-100"
              />
            </div>
            <div>
              <label className="block text-xs text-stone-400 mb-1">Default Low Stock Alert</label>
              <input
                type="number"
                min={0}
                max={1000}
                disabled={!canManage}
                value={systemForm.defaultLowStockThreshold}
                onChange={(e) =>
                  setSystemForm((f) => ({
                    ...f,
                    defaultLowStockThreshold: Number(e.target.value) || 0,
                  }))
                }
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm font-mono text-stone-100"
              />
            </div>
          </div>
          <div>
            <label className="block text-xs text-stone-400 mb-1">Default Backup Directory</label>
            <input
              type="text"
              disabled={!canManage}
              placeholder="(Default app data backups folder)"
              value={systemForm.backupDirectory}
              onChange={(e) => setSystemForm((f) => ({ ...f, backupDirectory: e.target.value }))}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm font-mono text-stone-100"
            />
          </div>
          {canManage && (
            <button
              type="submit"
              disabled={saving}
              className="inline-flex items-center gap-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-4 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
            >
              <Save className="w-3.5 h-3.5" /> Save System Settings
            </button>
          )}
        </form>
      </div>
    </div>
  );
};
