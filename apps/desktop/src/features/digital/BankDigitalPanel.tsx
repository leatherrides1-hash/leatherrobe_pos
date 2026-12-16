import React, { useCallback, useEffect, useState } from 'react';
import { Landmark, Plus } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { SessionDto } from '../../types/phase1';
import { paymentMethodLabel } from '../../types/phase3';
import type { BankDigitalAccountDto, DigitalLedgerResponse } from '../../types/phase4';
import { formatDateTime } from '../../utils/format';
import { formatPkr } from '../../utils/money';

interface Props {
  session: SessionDto;
}

export const BankDigitalPanel: React.FC<Props> = ({ session }) => {
  const [accounts, setAccounts] = useState<BankDigitalAccountDto[]>([]);
  const [ledger, setLedger] = useState<DigitalLedgerResponse | null>(null);
  const [methodFilter, setMethodFilter] = useState('');
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [acctType, setAcctType] = useState<'BANK' | 'CARD_POS' | 'JAZZCASH' | 'EASYPAISA'>('BANK');
  const [acctName, setAcctName] = useState('');
  const [acctNumber, setAcctNumber] = useState('');

  const loadData = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [accts, led] = await Promise.all([
        api.listBankDigitalAccounts(session.sessionToken),
        api.listDigitalLedger(session.sessionToken, methodFilter || undefined),
      ]);
      setAccounts(accts);
      setLedger(led);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [methodFilter, session.sessionToken]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const handleAddAccount = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      await api.saveBankDigitalAccount(session.sessionToken, {
        locationId: session.locationId,
        accountType: acctType,
        accountName: acctName,
        accountNumber: acctNumber,
        isActive: true,
      });
      setAcctName('');
      setAcctNumber('');
      await loadData();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-lg font-bold text-stone-100 flex items-center gap-2">
          <Landmark className="w-5 h-5 text-amber-400" />
          Bank &amp; Digital Payment Records ({session.locationCode})
        </h2>
        <p className="text-xs text-stone-400">
          Track Bank Transfers, Card POS terminals, JazzCash, and Easypaisa inflows and outflows.
        </p>
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-2.5 text-sm text-red-200">
          {error}
        </div>
      )}

      {ledger && (
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
          {ledger.summaries.map((s) => (
            <div key={s.method} className="bg-stone-900 border border-stone-800 rounded-xl p-4">
              <div className="text-xs text-stone-400 uppercase font-semibold">
                {paymentMethodLabel(s.method)}
              </div>
              <div className="text-lg font-bold font-mono text-amber-300 mt-1">
                {formatPkr(s.netPaisa)}
              </div>
              <div className="text-[11px] text-stone-400 mt-1">
                In: {formatPkr(s.inflowsPaisa)} · Out: {formatPkr(s.outflowsPaisa)}
              </div>
            </div>
          ))}
        </div>
      )}

      {/* Accounts directory */}
      <div className="bg-stone-900 border border-stone-800 rounded-xl p-5 space-y-3">
        <div className="text-sm font-bold text-stone-100">Configured Accounts &amp; Tills</div>
        <form onSubmit={handleAddAccount} className="grid grid-cols-1 md:grid-cols-4 gap-2 text-xs">
          <select
            value={acctType}
            onChange={(e) =>
              setAcctType(e.target.value as 'BANK' | 'CARD_POS' | 'JAZZCASH' | 'EASYPAISA')
            }
            className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-stone-100"
          >
            <option value="BANK">Bank Account</option>
            <option value="CARD_POS">Card POS Terminal</option>
            <option value="JAZZCASH">JazzCash</option>
            <option value="EASYPAISA">Easypaisa</option>
          </select>
          <input
            type="text"
            required
            placeholder="Account / Till Name"
            value={acctName}
            onChange={(e) => setAcctName(e.target.value)}
            className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-stone-100"
          />
          <input
            type="text"
            placeholder="Account / IBAN / Mobile #"
            value={acctNumber}
            onChange={(e) => setAcctNumber(e.target.value)}
            className="rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 font-mono text-stone-100"
          />
          <button
            type="submit"
            className="inline-flex items-center justify-center gap-1 rounded-lg bg-amber-600 hover:bg-amber-500 px-3 py-2 font-semibold text-stone-950 cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5" /> Add Account
          </button>
        </form>
        {accounts.length > 0 && (
          <div className="flex flex-wrap gap-2 pt-2">
            {accounts.map((a) => (
              <div
                key={a.id}
                className="rounded-lg bg-stone-950 border border-stone-800 px-3 py-1.5 text-xs"
              >
                <span className="font-mono text-amber-300 mr-2">{a.accountType}</span>
                <span className="text-stone-100 font-semibold">{a.accountName}</span>
                {a.accountNumber && (
                  <span className="text-stone-400 ml-2 font-mono">{a.accountNumber}</span>
                )}
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Ledger */}
      <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
        <div className="px-4 py-3 border-b border-stone-800 flex items-center justify-between">
          <span className="text-xs font-bold uppercase text-stone-400">
            Non-Cash Payment Ledger
          </span>
          <select
            value={methodFilter}
            onChange={(e) => setMethodFilter(e.target.value)}
            className="rounded bg-stone-950 border border-stone-700 px-2.5 py-1 text-xs text-stone-100"
          >
            <option value="">All Non-Cash Methods</option>
            <option value="BANK_TRANSFER">Bank Transfer</option>
            <option value="CARD">Card</option>
            <option value="JAZZCASH">JazzCash</option>
            <option value="EASYPAISA">Easypaisa</option>
          </select>
        </div>
        {loading || !ledger ? (
          <div className="p-6 text-sm text-stone-400">Loading ledger...</div>
        ) : ledger.items.length === 0 ? (
          <div className="p-8 text-center text-sm text-stone-400">
            No bank or digital transactions recorded yet.
          </div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
              <tr>
                <th className="px-4 py-2.5">Date</th>
                <th className="px-4 py-2.5">Source</th>
                <th className="px-4 py-2.5">Document</th>
                <th className="px-4 py-2.5">Method</th>
                <th className="px-4 py-2.5">Ref #</th>
                <th className="px-4 py-2.5 text-right">Amount</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-stone-800">
              {ledger.items.map((item) => (
                <tr key={item.id} className="hover:bg-stone-800/40">
                  <td className="px-4 py-2.5 text-stone-400">{formatDateTime(item.occurredAt)}</td>
                  <td className="px-4 py-2.5">{item.sourceType}</td>
                  <td className="px-4 py-2.5 font-mono text-amber-300">{item.referenceDoc}</td>
                  <td className="px-4 py-2.5">{paymentMethodLabel(item.method)}</td>
                  <td className="px-4 py-2.5 font-mono text-stone-300">{item.referenceNo || '—'}</td>
                  <td
                    className={`px-4 py-2.5 text-right font-mono font-bold ${
                      item.direction === 'INFLOW' ? 'text-emerald-400' : 'text-red-400'
                    }`}
                  >
                    {item.direction === 'INFLOW' ? '+' : '-'}
                    {formatPkr(item.amountPaisa)}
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
