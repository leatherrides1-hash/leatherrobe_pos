import React, { useState } from 'react';
import { ShieldCheck, Factory, Store } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { BootstrapStatusDto, SessionDto } from '../../types/phase1';

interface Props {
  bootstrap: BootstrapStatusDto;
  onInitialized: (session: SessionDto) => void;
}

export const SetupWizard: React.FC<Props> = ({ bootstrap, onInitialized }) => {
  const defaultFactory =
    bootstrap.locations.find((l) => l.locationType === 'FACTORY')?.name ??
    'LeatherRobeInds Factory';
  const defaultOutlet =
    bootstrap.locations.find((l) => l.locationType === 'OUTLET')?.name ??
    'LeatherRobeInds Flagship Outlet';

  const [factoryName, setFactoryName] = useState(defaultFactory);
  const [outletName, setOutletName] = useState(defaultOutlet);
  const [username, setUsername] = useState('');
  const [fullName, setFullName] = useState('');
  const [password, setPassword] = useState('');
  const [confirmPassword, setConfirmPassword] = useState('');
  const [pin, setPin] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    if (password !== confirmPassword) {
      setError('Passwords do not match.');
      return;
    }
    setSubmitting(true);
    try {
      const session = await api.initializeAdmin({
        username,
        fullName,
        password,
        pin: pin.trim() || undefined,
        factoryName,
        outletName,
      });
      onInitialized(session);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="min-h-screen bg-stone-950 flex items-center justify-center p-6">
      <div className="w-full max-w-2xl bg-stone-900 border border-stone-800 rounded-2xl shadow-2xl p-8">
        <div className="flex items-center gap-3 mb-6">
          <div className="w-11 h-11 rounded-xl bg-amber-600/20 border border-amber-500/40 flex items-center justify-center text-amber-400">
            <ShieldCheck className="w-6 h-6" />
          </div>
          <div>
            <h1 className="text-xl font-bold text-stone-100">
              LeatherRobeInds POS — Initial System Setup
            </h1>
            <p className="text-sm text-stone-400">
              Create your primary Administrator account and configure initial branches.
            </p>
          </div>
        </div>

        {error && (
          <div className="mb-5 rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-3 text-sm text-red-200">
            {error}
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-5">
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div>
              <label className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-stone-400 mb-1.5">
                <Factory className="w-3.5 h-3.5 text-amber-400" />
                Factory Name
              </label>
              <input
                type="text"
                required
                value={factoryName}
                onChange={(e) => setFactoryName(e.target.value)}
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-stone-400 mb-1.5">
                <Store className="w-3.5 h-3.5 text-amber-400" />
                Retail Outlet Name
              </label>
              <input
                type="text"
                required
                value={outletName}
                onChange={(e) => setOutletName(e.target.value)}
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
              />
            </div>
          </div>

          <div className="border-t border-stone-800 pt-4 grid grid-cols-1 md:grid-cols-2 gap-4">
            <div>
              <label className="block text-xs font-semibold uppercase tracking-wider text-stone-400 mb-1.5">
                Admin Username
              </label>
              <input
                type="text"
                required
                minLength={3}
                autoFocus
                placeholder="e.g. owner"
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-xs font-semibold uppercase tracking-wider text-stone-400 mb-1.5">
                Full Name
              </label>
              <input
                type="text"
                required
                minLength={2}
                placeholder="e.g. Tariq Mahmood"
                value={fullName}
                onChange={(e) => setFullName(e.target.value)}
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-xs font-semibold uppercase tracking-wider text-stone-400 mb-1.5">
                Password (min 8 chars)
              </label>
              <input
                type="password"
                required
                minLength={8}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-xs font-semibold uppercase tracking-wider text-stone-400 mb-1.5">
                Confirm Password
              </label>
              <input
                type="password"
                required
                minLength={8}
                value={confirmPassword}
                onChange={(e) => setConfirmPassword(e.target.value)}
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
              />
            </div>
            <div className="md:col-span-2">
              <label className="block text-xs font-semibold uppercase tracking-wider text-stone-400 mb-1.5">
                Manager Override PIN (optional, 4–6 digits for fast POS approvals)
              </label>
              <input
                type="password"
                inputMode="numeric"
                pattern="[0-9]{4,6}"
                placeholder="e.g. 4829"
                value={pin}
                onChange={(e) => setPin(e.target.value)}
                className="w-full max-w-xs rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
              />
            </div>
          </div>

          <div className="flex items-center justify-between pt-3 border-t border-stone-800">
            <span className="text-xs text-stone-500 font-mono">
              Device ID: {bootstrap.deviceId.slice(0, 12)}...
            </span>
            <button
              type="submit"
              disabled={submitting}
              className="rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-5 py-2.5 text-sm font-semibold text-stone-950 transition cursor-pointer"
            >
              {submitting ? 'Initializing...' : 'Complete Initial Setup'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
