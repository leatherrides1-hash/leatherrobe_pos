import React, { useState } from 'react';
import { KeyRound, MapPin, Shield } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { BootstrapStatusDto, SessionDto } from '../../types/phase1';

interface Props {
  bootstrap: BootstrapStatusDto;
  onLoggedIn: (session: SessionDto) => void;
}

export const LoginScreen: React.FC<Props> = ({ bootstrap, onLoggedIn }) => {
  const defaultLoc =
    bootstrap.locations.find((l) => l.locationType === 'OUTLET')?.id ??
    bootstrap.locations[0]?.id ??
    '';

  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [locationId, setLocationId] = useState(defaultLoc);
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setSubmitting(true);
    try {
      const session = await api.login({ username, password, locationId });
      onLoggedIn(session);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="min-h-screen bg-stone-950 flex items-center justify-center p-6">
      <div className="w-full max-w-md bg-stone-900 border border-stone-800 rounded-2xl shadow-2xl p-8">
        <div className="flex items-center gap-3 mb-6">
          <div className="w-11 h-11 rounded-xl bg-amber-600/20 border border-amber-500/40 flex items-center justify-center text-amber-400">
            <Shield className="w-6 h-6" />
          </div>
          <div>
            <h1 className="text-xl font-bold text-stone-100">LeatherRobeInds POS</h1>
            <p className="text-xs text-stone-400">Offline-First Retail &amp; Factory Console</p>
          </div>
        </div>

        {error && (
          <div className="mb-4 rounded-lg border border-red-500/40 bg-red-950/50 px-3.5 py-2.5 text-sm text-red-200">
            {error}
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-4">
          <div>
            <label className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-stone-400 mb-1.5">
              <MapPin className="w-3.5 h-3.5 text-amber-400" />
              Active Location
            </label>
            <select
              value={locationId}
              onChange={(e) => setLocationId(e.target.value)}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
            >
              {bootstrap.locations.map((loc) => (
                <option key={loc.id} value={loc.id}>
                  [{loc.locationType}] {loc.name} ({loc.code})
                </option>
              ))}
            </select>
          </div>

          <div>
            <label className="block text-xs font-semibold uppercase tracking-wider text-stone-400 mb-1.5">
              Username
            </label>
            <input
              type="text"
              required
              autoFocus
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
            />
          </div>

          <div>
            <label className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-stone-400 mb-1.5">
              <KeyRound className="w-3.5 h-3.5 text-amber-400" />
              Password
            </label>
            <input
              type="password"
              required
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
            />
          </div>

          <button
            type="submit"
            disabled={submitting}
            className="w-full rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 py-2.5 text-sm font-semibold text-stone-950 transition cursor-pointer"
          >
            {submitting ? 'Signing in...' : 'Sign In Offline'}
          </button>
        </form>

        <div className="mt-6 pt-4 border-t border-stone-800 flex items-center justify-between text-xs text-stone-500">
          <span className="inline-flex items-center gap-1.5">
            <span className="w-2 h-2 rounded-full bg-emerald-500" />
            Local SQLite Ready
          </span>
          <span>v{bootstrap.appVersion}</span>
        </div>
      </div>
    </div>
  );
};
