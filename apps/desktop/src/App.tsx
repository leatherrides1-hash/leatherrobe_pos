import React, { useCallback, useEffect, useState } from 'react';
import {
  ArrowLeftRight,
  Banknote,
  BarChart3,
  Building2,
  Cloud,
  Factory,
  FileSpreadsheet,
  FileText,
  HardDriveDownload,
  Landmark,
  LayoutDashboard,
  Lock,
  LogOut,
  Package,
  Printer,
  Receipt,
  ReceiptText,
  RotateCcw,
  Shield,
  ShoppingCart,
  Tag,
  UserCheck,
  Users,
} from 'lucide-react';
import { api, ApiError } from './api/client';
import { LoginScreen } from './features/auth/LoginScreen';
import { SetupWizard } from './features/auth/SetupWizard';
import { CashPanel } from './features/cash/CashPanel';
import { BackupPanel } from './features/backups/BackupPanel';
import { CatalogPanel } from './features/catalog/CatalogPanel';
import { CustomersPanel } from './features/customers/CustomersPanel';
import { AdminDashboardPanel } from './features/dashboard/AdminDashboardPanel';
import { BankDigitalPanel } from './features/digital/BankDigitalPanel';
import { EmployeesPanel } from './features/employees/EmployeesPanel';
import { ExpensesPanel } from './features/expenses/ExpensesPanel';
import { InventoryPanel } from './features/inventory/InventoryPanel';
import { LocationsPanel } from './features/locations/LocationsPanel';
import { PosPanel } from './features/pos/PosPanel';
import { FactoryProductionPanel } from './features/production/FactoryProductionPanel';
import { ReportsPanel } from './features/reports/ReportsPanel';
import { ReturnsPanel } from './features/returns/ReturnsPanel';
import { SalesHistoryPanel } from './features/sales/SalesHistoryPanel';
import { AuditLogsPanel } from './features/security/AuditLogsPanel';
import { RolesPanel } from './features/security/RolesPanel';
import { SecurityOverview } from './features/security/SecurityOverview';
import { UsersPanel } from './features/security/UsersPanel';
import { SettingsPanel } from './features/settings/SettingsPanel';
import { SyncPanel } from './features/sync/SyncPanel';
import { TransfersPanel } from './features/transfers/TransfersPanel';
import type { BootstrapStatusDto, LocationDto, SessionDto } from './types/phase1';

type TabKey =
  | 'overview'
  | 'dashboard'
  | 'pos'
  | 'returns'
  | 'cash'
  | 'sales'
  | 'production'
  | 'catalog'
  | 'inventory'
  | 'transfers'
  | 'customers'
  | 'expenses'
  | 'digital'
  | 'employees'
  | 'reports'
  | 'backups'
  | 'sync'
  | 'locations'
  | 'users'
  | 'roles'
  | 'audit'
  | 'settings';

const SESSION_STORAGE_KEY = 'leatherrobe_session_token';

export const App: React.FC = () => {
  const [bootstrap, setBootstrap] = useState<BootstrapStatusDto | null>(null);
  const [session, setSession] = useState<SessionDto | null>(null);
  const [locations, setLocations] = useState<LocationDto[]>([]);
  const [lowStockCount, setLowStockCount] = useState<number>(0);
  const [activeTab, setActiveTab] = useState<TabKey>('overview');
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const refreshLowStock = useCallback(async (activeSession: SessionDto | null) => {
    if (!activeSession || !activeSession.permissions.includes('inventory.view')) {
      setLowStockCount(0);
      return;
    }
    try {
      const count = await api.countLowStock(activeSession.sessionToken, activeSession.locationId);
      setLowStockCount(count);
    } catch {
      setLowStockCount(0);
    }
  }, []);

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
          void refreshLowStock(activeSession);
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
  }, [refreshLowStock]);

  useEffect(() => {
    void loadInitialState();
  }, [loadInitialState]);

  // Automatic background sync every 45s when signed in with sync permission & central server configured
  useEffect(() => {
    if (!session || !session.permissions.includes('sync.manage')) return;
    const runBgSync = () => {
      void api.runSyncNow(session.sessionToken).catch(() => {
        // Offline or server not configured yet; retry on next interval
      });
    };
    const timer = window.setInterval(runBgSync, 45_000);
    return () => window.clearInterval(timer);
  }, [session]);

  const handleAuthenticated = async (newSession: SessionDto) => {
    window.sessionStorage.setItem(SESSION_STORAGE_KEY, newSession.sessionToken);
    setSession(newSession);
    setActiveTab('overview');
    const refreshedBoot = await api.getBootstrapStatus();
    setBootstrap(refreshedBoot);
    setLocations(refreshedBoot.locations);
    void refreshLowStock(newSession);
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

  const navItems: {
    key: TabKey;
    label: string;
    icon: React.ReactNode;
    badge?: number;
    visible: boolean;
  }[] = [
    {
      key: 'overview',
      label: 'Overview',
      icon: <LayoutDashboard className="w-4 h-4" />,
      visible: true,
    },
    {
      key: 'dashboard',
      label: 'Admin Dashboard',
      icon: <BarChart3 className="w-4 h-4" />,
      visible: session.permissions.includes('reports.view'),
    },
    {
      key: 'pos',
      label: 'POS Register',
      icon: <ShoppingCart className="w-4 h-4" />,
      visible: session.permissions.includes('pos.checkout'),
    },
    {
      key: 'returns',
      label: 'Returns & Exchanges',
      icon: <RotateCcw className="w-4 h-4" />,
      visible: session.permissions.includes('pos.return'),
    },
    {
      key: 'cash',
      label: 'Cash & Shifts',
      icon: <Banknote className="w-4 h-4" />,
      visible: session.permissions.includes('cash.manage'),
    },
    {
      key: 'sales',
      label: 'Sales & Invoices',
      icon: <Receipt className="w-4 h-4" />,
      visible:
        session.permissions.includes('sales.view') ||
        session.permissions.includes('pos.checkout'),
    },
    {
      key: 'production',
      label: 'Factory Production',
      icon: <Factory className="w-4 h-4" />,
      visible:
        session.permissions.includes('production.manage') ||
        session.permissions.includes('inventory.view'),
    },
    {
      key: 'catalog',
      label: 'Products & SKUs',
      icon: <Tag className="w-4 h-4" />,
      visible: session.permissions.includes('catalog.view'),
    },
    {
      key: 'inventory',
      label: 'Inventory & Stock',
      icon: <Package className="w-4 h-4" />,
      badge: lowStockCount > 0 ? lowStockCount : undefined,
      visible: session.permissions.includes('inventory.view'),
    },
    {
      key: 'transfers',
      label: 'Stock Transfers',
      icon: <ArrowLeftRight className="w-4 h-4" />,
      visible: session.permissions.includes('transfers.view'),
    },
    {
      key: 'customers',
      label: 'Customers',
      icon: <Users className="w-4 h-4" />,
      visible: session.permissions.includes('customers.manage'),
    },
    {
      key: 'expenses',
      label: 'Expenses',
      icon: <ReceiptText className="w-4 h-4" />,
      visible: session.permissions.includes('expenses.manage'),
    },
    {
      key: 'digital',
      label: 'Bank & Digital',
      icon: <Landmark className="w-4 h-4" />,
      visible:
        session.permissions.includes('expenses.manage') ||
        session.permissions.includes('reports.view'),
    },
    {
      key: 'employees',
      label: 'Employees',
      icon: <UserCheck className="w-4 h-4" />,
      visible: session.permissions.includes('employees.manage'),
    },
    {
      key: 'reports',
      label: 'Reports',
      icon: <FileSpreadsheet className="w-4 h-4" />,
      visible: session.permissions.includes('reports.view'),
    },
    {
      key: 'backups',
      label: 'Backup & Restore',
      icon: <HardDriveDownload className="w-4 h-4" />,
      visible: session.permissions.includes('backup.manage'),
    },
    {
      key: 'sync',
      label: 'Offline Sync',
      icon: <Cloud className="w-4 h-4" />,
      visible: session.permissions.includes('sync.manage'),
    },
    {
      key: 'locations',
      label: 'Locations',
      icon: <Building2 className="w-4 h-4" />,
      visible: session.permissions.includes('locations.view'),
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
    {
      key: 'settings',
      label: 'Receipt Settings',
      icon: <Printer className="w-4 h-4" />,
      visible: session.permissions.includes('settings.manage'),
    },
  ];

  return (
    <div className="min-h-screen bg-stone-950 text-stone-100 flex">
      <aside className="w-64 bg-stone-900 border-r border-stone-800 flex flex-col justify-between p-4 shrink-0 print:hidden">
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
                  className={`w-full flex items-center justify-between gap-2.5 rounded-lg px-3 py-2 text-xs font-semibold transition cursor-pointer ${
                    activeTab === item.key
                      ? 'bg-amber-600 text-stone-950'
                      : 'text-stone-300 hover:bg-stone-800'
                  }`}
                >
                  <span className="flex items-center gap-2.5">
                    {item.icon}
                    {item.label}
                  </span>
                  {item.badge !== undefined && (
                    <span
                      title="Low-stock alerts at this location"
                      className={`rounded-full px-1.5 py-0.5 text-[10px] font-bold ${
                        activeTab === item.key
                          ? 'bg-stone-950 text-amber-400'
                          : 'bg-amber-600/25 text-amber-300 border border-amber-500/40'
                      }`}
                    >
                      {item.badge}
                    </span>
                  )}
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
        {activeTab === 'dashboard' && <AdminDashboardPanel session={session} />}
        {activeTab === 'pos' && (
          <PosPanel
            session={session}
            onSaleCompleted={() => void refreshLowStock(session)}
          />
        )}
        {activeTab === 'returns' && <ReturnsPanel session={session} />}
        {activeTab === 'cash' && <CashPanel session={session} />}
        {activeTab === 'sales' && <SalesHistoryPanel session={session} />}
        {activeTab === 'production' && <FactoryProductionPanel session={session} />}
        {activeTab === 'catalog' && <CatalogPanel session={session} />}
        {activeTab === 'inventory' && <InventoryPanel session={session} />}
        {activeTab === 'transfers' && <TransfersPanel session={session} />}
        {activeTab === 'customers' && <CustomersPanel session={session} />}
        {activeTab === 'expenses' && <ExpensesPanel session={session} />}
        {activeTab === 'digital' && <BankDigitalPanel session={session} />}
        {activeTab === 'employees' && <EmployeesPanel session={session} />}
        {activeTab === 'reports' && <ReportsPanel session={session} />}
        {activeTab === 'backups' && <BackupPanel session={session} />}
        {activeTab === 'sync' && <SyncPanel session={session} />}
        {activeTab === 'locations' && (
          <LocationsPanel
            session={session}
            onLocationsChanged={() => {
              void api.getBootstrapStatus().then((b) => setLocations(b.locations));
            }}
          />
        )}
        {activeTab === 'users' && <UsersPanel session={session} />}
        {activeTab === 'roles' && <RolesPanel session={session} />}
        {activeTab === 'audit' && <AuditLogsPanel session={session} />}
        {activeTab === 'settings' && <SettingsPanel session={session} />}
      </main>
    </div>
  );
};

export default App;
