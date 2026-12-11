import React, { useCallback, useEffect, useState } from 'react';
import { FileText, LayoutDashboard, LogOut, Shield, Users, Lock } from 'lucide-react';
import { api, ApiError } from './api/client';
import { LoginScreen } from './features/auth/LoginScreen';
import { SetupWizard } from './features/auth/SetupWizard';
import { AuditLogsPanel } from './features/security/AuditLogsPanel';
import { RolesPanel } from './features/security/RolesPanel';
import { SecurityOverview } from './features/security/SecurityOverview';
import { UsersPanel } from './features/security/UsersPanel';
import type { BootstrapStatusDto, LocationDto, SessionDto } from './types/phase1';

type TabKey = 'overview' | 'users' | 'roles' | 'audit';

const SESSION_STORAGE_KEY = 'leatherrobe_session_token';

export const App: React.FC = () => {
  const [bootstrap, setBootstrap] = useState<BootstrapStatusDto | null>(null);
  const [session, setSession] = useState<SessionDto | null>(null);
  const [locations, setLocations] = useState<LocationDto[]>([]);
  const [activeTab, setActiveTab] = useState<TabKey>('overview');
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadInitialState = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const boot = await api.getBootstrapStatus();
      setBootstrap(boot);
      setLocations(boot.locations);

      const savedToken = window.sessionStorage.getItem(SESSION_STORAGE_KEY);
      if (!boot.needsInitialSetup && savedToken) {
        try {
          const activeSession = await api.getCurrentSession(savedToken);
          setSession(activeSession);
        } catch {
          window.sessionStorage.removeItem(SESSION_STORAGE_KEY);
          setSession(null);
        }
      }
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadInitialState();
  }, [loadInitialState]);

  const handleAuthenticated = async (newSession: SessionDto) => {
    window.sessionStorage.setItem(SESSION_STORAGE_KEY, newSession.sessionToken);
    setSession(newSession);
    setActiveTab('overview');
    const refreshedBoot = await api.getBootstrapStatus();
    setBootstrap(refreshedBoot);
    setLocations(refreshedBoot.locations);
  };

  const handleLogout = async () => {
    if (session) {
      try {
        await api.logout(session.sessionToken);
      } catch {
        // Session may already be expired/revoked
      }
    }
    window.sessionStorage.removeItem(SESSION_STORAGE_KEY);
    setSession(null);
    setActiveTab('overview');
    const refreshedBoot = await api.getBootstrapStatus();
    setBootstrap(refreshedBoot);
  };

  if (loading) {
    return (
      <div className="min-h-screen bg-stone-950 flex items-center justify-center text-sm text-stone-400">
        Starting LeatherRobeInds POS local database...
      </div>
    );
  }

  if (error || !bootstrap) {
    return (
      <div className="min-h-screen bg-stone-950 flex items-center justify-center p-6">
        <div className="max-w-md bg-stone-900 border border-red-500/40 rounded-xl p-6 text-sm text-red-200 space-y-3">
          <div className="font-bold">Startup Error</div>
          <div>{error ?? 'Could not initialize application state.'}</div>
          <button
            type="button"
            onClick={() => void loadInitialState()}
            className="rounded-lg bg-amber-600 px-4 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
          >
            Retry
          </button>
        </div>
      </div>
    );
  }

  if (bootstrap.needsInitialSetup) {
    return <SetupWizard bootstrap={bootstrap} onInitialized={handleAuthenticated} />;
  }

  if (!session) {
    return <LoginScreen bootstrap={bootstrap} onLoggedIn={handleAuthenticated} />;
  }

  const navItems: { key: TabKey; label: string; icon: React.ReactNode; visible: boolean }[] = [
    {
      key: 'overview',
      label: 'Overview',
      icon: <LayoutDashboard className="w-4 h-4" />,
      visible: true,
    },
    {
      key: 'users',
      label: 'Users & Access',
      icon: <Users className="w-4 h-4" />,
      visible: session.permissions.includes('users.view'),
    },
    {
      key: 'roles',
      label: 'Roles & RBAC',
      icon: <Lock className="w-4 h-4" />,
      visible: session.permissions.includes('roles.view'),
    },
    {
      key: 'audit',
      label: 'Audit Logs',
      icon: <FileText className="w-4 h-4" />,
      visible: session.permissions.includes('audit.view'),
    },
  ];

  return (
    <div className="min-h-screen bg-stone-950 text-stone-100 flex">
      <aside className="w-64 bg-stone-900 border-r border-stone-800 flex flex-col justify-between p-4 shrink-0">
        <div className="space-y-6">
          <div className="flex items-center gap-2.5 px-2">
            <div className="w-9 h-9 rounded-lg bg-amber-600/20 border border-amber-500/40 flex items-center justify-center text-amber-400">
              <Shield className="w-5 h-5" />
            </div>
            <div>
              <div className="text-sm font-bold text-stone-100">LeatherRobeInds</div>
              <div className="text-[11px] text-amber-400">{session.locationCode} · {session.locationType}</div>
            </div>
          </div>

          <nav className="space-y-1">
            {navItems
              .filter((item) => item.visible)
              .map((item) => (
                <button
                  key={item.key}
                  type="button"
                  onClick={() => setActiveTab(item.key)}
                  className={`w-full flex items-center gap-2.5 rounded-lg px-3 py-2 text-xs font-semibold transition cursor-pointer ${
                    activeTab === item.key
                      ? 'bg-amber-600 text-stone-950'
                      : 'text-stone-300 hover:bg-stone-800'
                  }`}
                >
                  {item.icon}
                  {item.label}
                </button>
              ))}
          </nav>
        </div>

        <div className="border-t border-stone-800 pt-4 space-y-3">
          <div className="px-2">
            <div className="text-xs font-semibold text-stone-200">{session.fullName}</div>
            <div className="text-[11px] text-stone-400">
              @{session.username} · {session.roleName}
            </div>
          </div>
          <button
            type="button"
            onClick={() => void handleLogout()}
            className="w-full flex items-center justify-center gap-2 rounded-lg border border-stone-700 hover:bg-stone-800 py-2 text-xs font-semibold text-stone-200 cursor-pointer"
          >
            <LogOut className="w-3.5 h-3.5" />
            Sign Out
          </button>
        </div>
      </aside>

      <main className="flex-1 p-6 overflow-y-auto">
        {activeTab === 'overview' && (
          <SecurityOverview session={session} locations={locations} />
        )}
        {activeTab === 'users' && <UsersPanel session={session} />}
        {activeTab === 'roles' && <RolesPanel session={session} />}
        {activeTab === 'audit' && <AuditLogsPanel session={session} />}
      </main>
    </div>
  );
};

export default App;
