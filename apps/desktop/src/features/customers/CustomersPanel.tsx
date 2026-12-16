import React, { useCallback, useEffect, useState } from 'react';
import { Edit3, History, Plus, Search, Users } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { SessionDto } from '../../types/phase1';
import type { CustomerDto } from '../../types/phase3';
import type { CustomerHistoryDto } from '../../types/phase4';
import { formatDateTime } from '../../utils/format';
import { formatPkr } from '../../utils/money';

interface Props {
  session: SessionDto;
}

export const CustomersPanel: React.FC<Props> = ({ session }) => {
  const [customers, setCustomers] = useState<CustomerDto[]>([]);
  const [total, setTotal] = useState(0);
  const [search, setSearch] = useState('');
  const [typeFilter, setTypeFilter] = useState('');
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [modalOpen, setModalOpen] = useState(false);
  const [editing, setEditing] = useState<CustomerDto | null>(null);
  const [name, setName] = useState('');
  const [phone, setPhone] = useState('');
  const [email, setEmail] = useState('');
  const [custType, setCustType] = useState<'RETAIL' | 'WHOLESALE'>('RETAIL');
  const [address, setAddress] = useState('');
  const [city, setCity] = useState('');
  const [isActive, setIsActive] = useState(true);

  const [history, setHistory] = useState<CustomerHistoryDto | null>(null);

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const page = await api.listCustomers(session.sessionToken, {
        search: search.trim() || undefined,
        customerType: typeFilter || undefined,
        includeInactive: true,
        limit: 100,
        offset: 0,
      });
      setCustomers(page.items);
      setTotal(page.total);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [search, session.sessionToken, typeFilter]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const openCreate = () => {
    setEditing(null);
    setName('');
    setPhone('');
    setEmail('');
    setCustType('RETAIL');
    setAddress('');
    setCity('');
    setIsActive(true);
    setModalOpen(true);
  };

  const openEdit = (c: CustomerDto) => {
    setEditing(c);
    setName(c.name);
    setPhone(c.phone);
    setEmail(c.email);
    setCustType(c.customerType);
    setAddress(c.address);
    setCity(c.city);
    setIsActive(c.isActive);
    setModalOpen(true);
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      if (editing) {
        await api.updateCustomer(session.sessionToken, {
          customerId: editing.id,
          name,
          phone,
          email,
          customerType: custType,
          address,
          city,
          isActive,
        });
      } else {
        await api.createCustomer(session.sessionToken, {
          name,
          phone,
          email,
          customerType: custType,
          address,
          city,
        });
      }
      setModalOpen(false);
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  const openHistory = async (id: string) => {
    try {
      const h = await api.getCustomerHistory(session.sessionToken, id);
      setHistory(h);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-bold text-stone-100 flex items-center gap-2">
            <Users className="w-5 h-5 text-amber-400" />
            Customer Directory ({total})
          </h2>
          <p className="text-xs text-stone-400">
            Manage retail and wholesale customers and inspect purchase history.
          </p>
        </div>
        <button
          type="button"
          onClick={openCreate}
          className="inline-flex items-center gap-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 px-3.5 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
        >
          <Plus className="w-4 h-4" /> New Customer
        </button>
      </div>

      <div className="flex flex-wrap gap-3">
        <div className="relative flex-1 min-w-[220px] max-w-sm">
          <Search className="w-3.5 h-3.5 text-stone-400 absolute left-3 top-2.5" />
          <input
            type="text"
            placeholder="Search name, phone, code, city..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-lg bg-stone-900 border border-stone-700 pl-8 pr-3 py-2 text-xs text-stone-100"
          />
        </div>
        <select
          value={typeFilter}
          onChange={(e) => setTypeFilter(e.target.value)}
          className="rounded-lg bg-stone-900 border border-stone-700 px-3 py-2 text-xs text-stone-100"
        >
          <option value="">All Types</option>
          <option value="RETAIL">Retail</option>
          <option value="WHOLESALE">Wholesale</option>
        </select>
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-2.5 text-sm text-red-200">
          {error}
        </div>
      )}

      <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
        {loading ? (
          <div className="p-6 text-sm text-stone-400">Loading customers...</div>
        ) : customers.length === 0 ? (
          <div className="p-8 text-center text-sm text-stone-400">No customers found.</div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
              <tr>
                <th className="px-4 py-3">Code</th>
                <th className="px-4 py-3">Name</th>
                <th className="px-4 py-3">Phone</th>
                <th className="px-4 py-3">Type</th>
                <th className="px-4 py-3">City</th>
                <th className="px-4 py-3">Status</th>
                <th className="px-4 py-3 text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-stone-800">
              {customers.map((c) => (
                <tr key={c.id} className="hover:bg-stone-800/40">
                  <td className="px-4 py-2.5 font-mono text-amber-300">{c.code}</td>
                  <td className="px-4 py-2.5 font-semibold text-stone-100">{c.name}</td>
                  <td className="px-4 py-2.5 font-mono text-stone-300">{c.phone || '—'}</td>
                  <td className="px-4 py-2.5">{c.customerType}</td>
                  <td className="px-4 py-2.5 text-stone-400">{c.city || '—'}</td>
                  <td className="px-4 py-2.5">
                    <span className={c.isActive ? 'text-emerald-400' : 'text-red-400'}>
                      {c.isActive ? 'Active' : 'Inactive'}
                    </span>
                  </td>
                  <td className="px-4 py-2.5 text-right space-x-1.5">
                    <button
                      type="button"
                      onClick={() => void openHistory(c.id)}
                      className="inline-flex items-center gap-1 rounded border border-stone-700 px-2 py-1 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
                    >
                      <History className="w-3.5 h-3.5" /> History
                    </button>
                    <button
                      type="button"
                      onClick={() => openEdit(c)}
                      className="inline-flex items-center gap-1 rounded border border-stone-700 px-2 py-1 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
                    >
                      <Edit3 className="w-3.5 h-3.5" /> Edit
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {modalOpen && (
        <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
          <div className="w-full max-w-lg bg-stone-900 border border-stone-700 rounded-xl p-6 shadow-2xl">
            <h3 className="text-base font-bold text-stone-100 mb-4">
              {editing ? `Edit Customer (${editing.code})` : 'New Customer'}
            </h3>
            <form onSubmit={handleSave} className="space-y-3">
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs text-stone-400 mb-1">Full Name</label>
                  <input
                    type="text"
                    required
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  />
                </div>
                <div>
                  <label className="block text-xs text-stone-400 mb-1">Phone</label>
                  <input
                    type="text"
                    value={phone}
                    onChange={(e) => setPhone(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  />
                </div>
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs text-stone-400 mb-1">Type</label>
                  <select
                    value={custType}
                    onChange={(e) => setCustType(e.target.value as 'RETAIL' | 'WHOLESALE')}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  >
                    <option value="RETAIL">RETAIL</option>
                    <option value="WHOLESALE">WHOLESALE</option>
                  </select>
                </div>
                <div>
                  <label className="block text-xs text-stone-400 mb-1">City</label>
                  <input
                    type="text"
                    value={city}
                    onChange={(e) => setCity(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  />
                </div>
              </div>
              <div>
                <label className="block text-xs text-stone-400 mb-1">Address</label>
                <input
                  type="text"
                  value={address}
                  onChange={(e) => setAddress(e.target.value)}
                  className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                />
              </div>
              {editing && (
                <label className="flex items-center gap-2 text-xs text-stone-200 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={isActive}
                    onChange={(e) => setIsActive(e.target.checked)}
                  />
                  Customer Active
                </label>
              )}
              <div className="flex justify-end gap-2 pt-3 border-t border-stone-800">
                <button
                  type="button"
                  onClick={() => setModalOpen(false)}
                  className="rounded-lg border border-stone-700 px-4 py-2 text-xs text-stone-300 cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  className="rounded-lg bg-amber-600 hover:bg-amber-500 px-4 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
                >
                  Save Customer
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {history && (
        <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
          <div className="w-full max-w-2xl bg-stone-900 border border-stone-700 rounded-xl p-6 shadow-2xl space-y-4">
            <div className="flex items-center justify-between">
              <div>
                <h3 className="text-base font-bold text-stone-100">
                  {history.customer.name} ({history.customer.code})
                </h3>
                <p className="text-xs text-stone-400">
                  Visits: {history.visitCount} · Total Spent: {formatPkr(history.totalSpentPaisa)}
                </p>
              </div>
              <button
                type="button"
                onClick={() => setHistory(null)}
                className="rounded border border-stone-700 px-3 py-1 text-xs text-stone-300 cursor-pointer"
              >
                Close
              </button>
            </div>
            <div className="max-h-64 overflow-y-auto border border-stone-800 rounded-lg">
              <table className="w-full text-left text-xs">
                <thead className="bg-stone-950 text-stone-400 uppercase">
                  <tr>
                    <th className="px-3 py-2">Invoice #</th>
                    <th className="px-3 py-2">Branch</th>
                    <th className="px-3 py-2">Date</th>
                    <th className="px-3 py-2 text-right">Amount</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-800">
                  {history.recentSales.map((s) => (
                    <tr key={s.saleId}>
                      <td className="px-3 py-2 font-mono text-amber-300">{s.invoiceNo}</td>
                      <td className="px-3 py-2">{s.locationCode}</td>
                      <td className="px-3 py-2 text-stone-400">{formatDateTime(s.soldAt)}</td>
                      <td className="px-3 py-2 text-right font-mono">{formatPkr(s.totalPaisa)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
