import React, { useCallback, useEffect, useState } from 'react';
import { Edit3, Plus, UserCheck } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { LocationDto, SessionDto } from '../../types/phase1';
import type { EmployeeDto } from '../../types/phase4';
import { formatPkr, paisaToInput, parsePkrToPaisa } from '../../utils/money';

interface Props {
  session: SessionDto;
}

export const EmployeesPanel: React.FC<Props> = ({ session }) => {
  const [employees, setEmployees] = useState<EmployeeDto[]>([]);
  const [locations, setLocations] = useState<LocationDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [modalOpen, setModalOpen] = useState(false);
  const [editing, setEditing] = useState<EmployeeDto | null>(null);
  const [fullName, setFullName] = useState('');
  const [phone, setPhone] = useState('');
  const [cnicLast4, setCnicLast4] = useState('');
  const [designation, setDesignation] = useState('');
  const [locationId, setLocationId] = useState(session.locationId);
  const [hireDate, setHireDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [salaryStr, setSalaryStr] = useState('0');
  const [isActive, setIsActive] = useState(true);

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [emps, locs] = await Promise.all([
        api.listEmployees(session.sessionToken, { includeInactive: true }),
        api.listLocations(session.sessionToken),
      ]);
      setEmployees(emps);
      setLocations(locs);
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
    setEditing(null);
    setFullName('');
    setPhone('');
    setCnicLast4('');
    setDesignation('Leather Craftsman');
    setLocationId(session.locationId);
    setHireDate(new Date().toISOString().slice(0, 10));
    setSalaryStr('0');
    setIsActive(true);
    setModalOpen(true);
  };

  const openEdit = (e: EmployeeDto) => {
    setEditing(e);
    setFullName(e.fullName);
    setPhone(e.phone);
    setCnicLast4(e.cnicLast4);
    setDesignation(e.designation);
    setLocationId(e.locationId);
    setHireDate(e.hireDate);
    setSalaryStr(paisaToInput(e.baseSalaryPaisa));
    setIsActive(e.isActive);
    setModalOpen(true);
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    const salary = parsePkrToPaisa(salaryStr);
    if (salary === null) {
      setError('Enter a valid base salary in PKR.');
      return;
    }
    setError(null);
    try {
      await api.saveEmployee(session.sessionToken, {
        employeeId: editing?.id,
        fullName,
        phone,
        cnicLast4: cnicLast4.trim() || undefined,
        designation,
        locationId,
        hireDate,
        baseSalaryPaisa: salary,
        isActive,
      });
      setModalOpen(false);
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-bold text-stone-100 flex items-center gap-2">
            <UserCheck className="w-5 h-5 text-amber-400" />
            Employees &amp; Factory Workers ({employees.length})
          </h2>
          <p className="text-xs text-stone-400">
            Manage factory artisans, cutters, stitchers, and outlet retail staff.
          </p>
        </div>
        <button
          type="button"
          onClick={openCreate}
          className="inline-flex items-center gap-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 px-3.5 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
        >
          <Plus className="w-4 h-4" /> Add Employee
        </button>
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-2.5 text-sm text-red-200">
          {error}
        </div>
      )}

      <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
        {loading ? (
          <div className="p-6 text-sm text-stone-400">Loading employees...</div>
        ) : employees.length === 0 ? (
          <div className="p-8 text-center text-sm text-stone-400">No employees recorded yet.</div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
              <tr>
                <th className="px-4 py-3">Code</th>
                <th className="px-4 py-3">Name</th>
                <th className="px-4 py-3">Designation</th>
                <th className="px-4 py-3">Location</th>
                <th className="px-4 py-3">Phone</th>
                <th className="px-4 py-3 text-right">Base Salary</th>
                <th className="px-4 py-3">Status</th>
                <th className="px-4 py-3 text-right">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-stone-800">
              {employees.map((emp) => (
                <tr key={emp.id} className="hover:bg-stone-800/40">
                  <td className="px-4 py-2.5 font-mono text-amber-300">{emp.employeeCode}</td>
                  <td className="px-4 py-2.5 font-semibold text-stone-100">{emp.fullName}</td>
                  <td className="px-4 py-2.5 text-stone-300">{emp.designation}</td>
                  <td className="px-4 py-2.5 font-mono text-stone-400">{emp.locationCode}</td>
                  <td className="px-4 py-2.5 font-mono text-stone-300">{emp.phone || '—'}</td>
                  <td className="px-4 py-2.5 text-right font-mono">{formatPkr(emp.baseSalaryPaisa)}</td>
                  <td className="px-4 py-2.5">
                    <span className={emp.isActive ? 'text-emerald-400' : 'text-red-400'}>
                      {emp.isActive ? 'Active' : 'Inactive'}
                    </span>
                  </td>
                  <td className="px-4 py-2.5 text-right">
                    <button
                      type="button"
                      onClick={() => openEdit(emp)}
                      className="inline-flex items-center gap-1 rounded border border-stone-700 px-2.5 py-1 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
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
              {editing ? `Edit Employee (${editing.employeeCode})` : 'New Employee'}
            </h3>
            <form onSubmit={handleSave} className="space-y-3">
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs text-stone-400 mb-1">Full Name</label>
                  <input
                    type="text"
                    required
                    value={fullName}
                    onChange={(e) => setFullName(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  />
                </div>
                <div>
                  <label className="block text-xs text-stone-400 mb-1">Designation</label>
                  <input
                    type="text"
                    required
                    value={designation}
                    onChange={(e) => setDesignation(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  />
                </div>
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs text-stone-400 mb-1">Phone</label>
                  <input
                    type="text"
                    value={phone}
                    onChange={(e) => setPhone(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  />
                </div>
                <div>
                  <label className="block text-xs text-stone-400 mb-1">CNIC Last 4 Digits</label>
                  <input
                    type="text"
                    maxLength={4}
                    value={cnicLast4}
                    onChange={(e) => setCnicLast4(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm font-mono text-stone-100"
                  />
                </div>
              </div>
              <div className="grid grid-cols-3 gap-3">
                <div>
                  <label className="block text-xs text-stone-400 mb-1">Location</label>
                  <select
                    value={locationId}
                    onChange={(e) => setLocationId(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-2 py-2 text-xs text-stone-100"
                  >
                    {locations.map((l) => (
                      <option key={l.id} value={l.id}>
                        [{l.code}] {l.name}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-xs text-stone-400 mb-1">Hire Date</label>
                  <input
                    type="date"
                    required
                    value={hireDate}
                    onChange={(e) => setHireDate(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-2 py-2 text-xs text-stone-100"
                  />
                </div>
                <div>
                  <label className="block text-xs text-stone-400 mb-1">Base Salary (PKR)</label>
                  <input
                    type="text"
                    required
                    value={salaryStr}
                    onChange={(e) => setSalaryStr(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-2 py-2 text-xs font-mono text-stone-100"
                  />
                </div>
              </div>
              {editing && (
                <label className="flex items-center gap-2 text-xs text-stone-200 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={isActive}
                    onChange={(e) => setIsActive(e.target.checked)}
                  />
                  Active Employee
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
                  Save Employee
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
