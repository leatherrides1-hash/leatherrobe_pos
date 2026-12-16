import React, { useCallback, useEffect, useState } from 'react';
import { Plus, ReceiptText } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { SessionDto } from '../../types/phase1';
import { PAYMENT_METHODS, type PaymentMethod } from '../../types/phase3';
import type { ExpenseCategoryDto, ExpenseDto } from '../../types/phase4';
import { formatPkr, parsePkrToPaisa } from '../../utils/money';

interface Props {
  session: SessionDto;
}

export const ExpensesPanel: React.FC<Props> = ({ session }) => {
  const [categories, setCategories] = useState<ExpenseCategoryDto[]>([]);
  const [expenses, setExpenses] = useState<ExpenseDto[]>([]);
  const [totalAmount, setTotalAmount] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);

  const [categoryId, setCategoryId] = useState('');
  const [method, setMethod] = useState<PaymentMethod>('CASH');
  const [amountStr, setAmountStr] = useState('');
  const [paidTo, setPaidTo] = useState('');
  const [referenceNo, setReferenceNo] = useState('');
  const [description, setDescription] = useState('');
  const [expenseDate, setExpenseDate] = useState(() => new Date().toISOString().slice(0, 10));

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [cats, page] = await Promise.all([
        api.listExpenseCategories(session.sessionToken),
        api.listExpenses(session.sessionToken, { limit: 100, offset: 0 }),
      ]);
      setCategories(cats);
      if (cats.length > 0 && !categoryId) setCategoryId(cats[0].id);
      setExpenses(page.items);
      setTotalAmount(page.totalAmountPaisa);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [categoryId, session.sessionToken]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const amt = parsePkrToPaisa(amountStr);
    if (amt === null || amt <= 0) {
      setError('Enter a valid expense amount > 0.');
      return;
    }
    setError(null);
    setSuccess(null);
    try {
      const created = await api.createExpense(session.sessionToken, {
        categoryId,
        paymentMethod: method,
        amountPaisa: amt,
        paidTo,
        referenceNo: method === 'CASH' ? undefined : referenceNo,
        description,
        expenseDate,
      });
      setSuccess(`Recorded expense ${created.expenseNo} (${formatPkr(created.amountPaisa)}).`);
      setAmountStr('');
      setPaidTo('');
      setReferenceNo('');
      setDescription('');
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-bold text-stone-100 flex items-center gap-2">
            <ReceiptText className="w-5 h-5 text-amber-400" />
            Branch Expenses ({session.locationCode})
          </h2>
          <p className="text-xs text-stone-400">
            Record raw leather, worker wages, utilities, freight, and outlet expenses. Cash expenses deduct from the open drawer.
          </p>
        </div>
        <div className="bg-stone-900 border border-stone-800 rounded-xl px-4 py-2 text-right">
          <div className="text-[11px] text-stone-400 uppercase">Total Shown</div>
          <div className="text-base font-bold font-mono text-amber-300">{formatPkr(totalAmount)}</div>
        </div>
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
        onSubmit={handleSubmit}
        className="bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-3"
      >
        <div className="text-sm font-bold text-stone-100 flex items-center gap-1.5">
          <Plus className="w-4 h-4 text-amber-400" /> Record Expense
        </div>
        <div className="grid grid-cols-1 md:grid-cols-4 gap-3 text-xs">
          <select
            value={categoryId}
            onChange={(e) => setCategoryId(e.target.value)}
            className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-stone-100"
          >
            {categories.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </select>
          <select
            value={method}
            onChange={(e) => setMethod(e.target.value as PaymentMethod)}
            className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-stone-100"
          >
            {PAYMENT_METHODS.map((m) => (
              <option key={m.code} value={m.code}>
                {m.label}
              </option>
            ))}
          </select>
          <input
            type="text"
            required
            placeholder="Amount (PKR)"
            value={amountStr}
            onChange={(e) => setAmountStr(e.target.value)}
            className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 font-mono text-stone-100"
          />
          <input
            type="date"
            required
            value={expenseDate}
            onChange={(e) => setExpenseDate(e.target.value)}
            className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-stone-100"
          />
        </div>
        <div className="grid grid-cols-1 md:grid-cols-3 gap-3 text-xs">
          <input
            type="text"
            placeholder="Paid to (person / vendor)"
            value={paidTo}
            onChange={(e) => setPaidTo(e.target.value)}
            className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-stone-100"
          />
          {method !== 'CASH' && (
            <input
              type="text"
              required
              placeholder="Reference / Txn #"
              value={referenceNo}
              onChange={(e) => setReferenceNo(e.target.value)}
              className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-stone-100"
            />
          )}
          <input
            type="text"
            required
            minLength={3}
            placeholder="Description (min 3 chars)"
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            className={`${method === 'CASH' ? 'md:col-span-2' : ''} rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-stone-100`}
          />
        </div>
        <div className="flex justify-end">
          <button
            type="submit"
            className="rounded-lg bg-amber-600 hover:bg-amber-500 px-4 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
          >
            Save Expense
          </button>
        </div>
      </form>

      <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
        {loading ? (
          <div className="p-6 text-sm text-stone-400">Loading expenses...</div>
        ) : expenses.length === 0 ? (
          <div className="p-8 text-center text-sm text-stone-400">No expenses recorded yet.</div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
              <tr>
                <th className="px-4 py-2.5">Expense #</th>
                <th className="px-4 py-2.5">Date</th>
                <th className="px-4 py-2.5">Category</th>
                <th className="px-4 py-2.5">Method</th>
                <th className="px-4 py-2.5">Paid To</th>
                <th className="px-4 py-2.5">Description</th>
                <th className="px-4 py-2.5 text-right">Amount</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-stone-800">
              {expenses.map((ex) => (
                <tr key={ex.id} className="hover:bg-stone-800/40">
                  <td className="px-4 py-2.5 font-mono text-amber-300">{ex.expenseNo}</td>
                  <td className="px-4 py-2.5 text-stone-300">{ex.expenseDate}</td>
                  <td className="px-4 py-2.5 text-stone-200">{ex.categoryName}</td>
                  <td className="px-4 py-2.5 text-stone-400">{ex.paymentMethod}</td>
                  <td className="px-4 py-2.5 text-stone-300">{ex.paidTo || '—'}</td>
                  <td className="px-4 py-2.5 text-stone-300">{ex.description}</td>
                  <td className="px-4 py-2.5 text-right font-mono font-bold text-stone-100">
                    {formatPkr(ex.amountPaisa)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
};
