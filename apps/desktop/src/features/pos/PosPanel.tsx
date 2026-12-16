import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { CreditCard, Plus, Search, ShoppingCart, Trash2, UserPlus } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import { ReceiptPreviewModal } from '../../components/ReceiptPreviewModal';
import { VariantSearchPicker } from '../../components/VariantSearchPicker';
import { ManagerApprovalModal } from '../auth/ManagerApprovalModal';
import type { SessionDto } from '../../types/phase1';
import type { VariantSearchResultDto } from '../../types/phase2';
import {
  PAYMENT_METHODS,
  type CashSessionDto,
  type CustomerDto,
  type PaymentMethod,
  type ReceiptDto,
} from '../../types/phase3';
import { newRequestId } from '../../utils/format';
import { formatBpsPercent, formatPkr, paisaToInput, parsePkrToPaisa } from '../../utils/money';

interface Props {
  session: SessionDto;
  onSaleCompleted?: () => void;
}

interface CartLine {
  variant: VariantSearchResultDto;
  qty: number;
  lineDiscountStr: string;
}

interface PaymentLine {
  method: PaymentMethod;
  amountStr: string;
  tenderedStr: string;
  referenceNo: string;
}

export const PosPanel: React.FC<Props> = ({ session, onSaleCompleted }) => {
  const canWholesale = session.permissions.includes('pos.wholesale');
  const canCreateCustomer = session.permissions.includes('customers.manage');

  const [activeShift, setActiveShift] = useState<CashSessionDto | null>(null);
  const [shiftLoading, setShiftLoading] = useState(true);
  const [openingFloatStr, setOpeningFloatStr] = useState('0');
  const [openingShift, setOpeningShift] = useState(false);

  const [priceTier, setPriceTier] = useState<'RETAIL' | 'WHOLESALE'>('RETAIL');
  const [cart, setCart] = useState<CartLine[]>([]);
  const [invoiceDiscountStr, setInvoiceDiscountStr] = useState('0');
  const [notes, setNotes] = useState('');
  const [requestId, setRequestId] = useState<string>(() => newRequestId());

  // Customer selection / quick add
  const [customerQuery, setCustomerQuery] = useState('');
  const [customerHits, setCustomerHits] = useState<CustomerDto[]>([]);
  const [selectedCustomer, setSelectedCustomer] = useState<CustomerDto | null>(null);
  const [newCustOpen, setNewCustOpen] = useState(false);
  const [newCustName, setNewCustName] = useState('');
  const [newCustPhone, setNewCustPhone] = useState('');
  const [newCustType, setNewCustType] = useState<'RETAIL' | 'WHOLESALE'>('RETAIL');

  // Split payments
  const [payments, setPayments] = useState<PaymentLine[]>([
    { method: 'CASH', amountStr: '0', tenderedStr: '0', referenceNo: '' },
  ]);

  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [approvalOpen, setApprovalOpen] = useState(false);
  const [receipt, setReceipt] = useState<ReceiptDto | null>(null);

  const loadShift = useCallback(async () => {
    setShiftLoading(true);
    try {
      const s = await api.getActiveCashSession(session.sessionToken);
      setActiveShift(s);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setShiftLoading(false);
    }
  }, [session.sessionToken]);

  useEffect(() => {
    void loadShift();
  }, [loadShift]);

  useEffect(() => {
    const q = customerQuery.trim();
    if (!q) {
      setCustomerHits([]);
      return;
    }
    const timer = window.setTimeout(async () => {
      try {
        const hits = await api.searchCustomers(session.sessionToken, q, 8);
        setCustomerHits(hits);
      } catch {
        setCustomerHits([]);
      }
    }, 150);
    return () => window.clearTimeout(timer);
  }, [customerQuery, session.sessionToken]);

  const unitPriceOf = useCallback(
    (v: VariantSearchResultDto) =>
      priceTier === 'WHOLESALE' ? v.wholesalePricePaisa : v.retailPricePaisa,
    [priceTier],
  );

  const totals = useMemo(() => {
    let gross = 0;
    let lineDiscount = 0;
    for (const line of cart) {
      const unit = unitPriceOf(line.variant);
      gross += line.qty * unit;
      const d = parsePkrToPaisa(line.lineDiscountStr) ?? 0;
      lineDiscount += d;
    }
    const invDiscount = parsePkrToPaisa(invoiceDiscountStr) ?? 0;
    const net = Math.max(0, gross - lineDiscount - invDiscount);
    const totalDiscount = lineDiscount + invDiscount;
    const exceedsCap =
      totalDiscount > 0 &&
      gross > 0 &&
      totalDiscount * 10000 > session.maxDiscountBps * gross;
    return { gross, lineDiscount, invDiscount, net, totalDiscount, exceedsCap };
  }, [cart, invoiceDiscountStr, session.maxDiscountBps, unitPriceOf]);

  const paymentSummary = useMemo(() => {
    let applied = 0;
    let change = 0;
    for (const p of payments) {
      const amt = parsePkrToPaisa(p.amountStr) ?? 0;
      const tend = p.method === 'CASH' ? (parsePkrToPaisa(p.tenderedStr) ?? amt) : amt;
      applied += amt;
      if (tend > amt) change += tend - amt;
    }
    return { applied, remaining: totals.net - applied, change };
  }, [payments, totals.net]);

  // Keep single-payment default synced with invoice net total until split
  useEffect(() => {
    if (payments.length === 1 && payments[0].method === 'CASH') {
      const nextStr = paisaToInput(totals.net);
      setPayments([{ method: 'CASH', amountStr: nextStr, tenderedStr: nextStr, referenceNo: '' }]);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [totals.net]);

  const handleOpenShift = async (e: React.FormEvent) => {
    e.preventDefault();
    const floatPaisa = parsePkrToPaisa(openingFloatStr);
    if (floatPaisa === null) {
      setError('Enter a valid opening float in PKR.');
      return;
    }
    setOpeningShift(true);
    setError(null);
    try {
      const opened = await api.openCashSession(session.sessionToken, {
        openingFloatPaisa: floatPaisa,
      });
      setActiveShift(opened);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setOpeningShift(false);
    }
  };

  const addVariantToCart = (v: VariantSearchResultDto) => {
    setError(null);
    setCart((prev) => {
      const existing = prev.find((l) => l.variant.variantId === v.variantId);
      if (existing) {
        return prev.map((l) =>
          l.variant.variantId === v.variantId ? { ...l, qty: l.qty + 1 } : l,
        );
      }
      return [...prev, { variant: v, qty: 1, lineDiscountStr: '0' }];
    });
  };

  const handleQuickAddCustomer = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      const created = await api.createCustomer(session.sessionToken, {
        name: newCustName,
        phone: newCustPhone,
        customerType: newCustType,
      });
      setSelectedCustomer(created);
      setCustomerQuery('');
      setCustomerHits([]);
      setNewCustOpen(false);
      setNewCustName('');
      setNewCustPhone('');
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  const executeCheckout = async (managerApprovalId?: string) => {
    setError(null);
    const parsedLines = [];
    for (const line of cart) {
      const disc = parsePkrToPaisa(line.lineDiscountStr);
      if (disc === null) {
        setError(`Invalid discount for SKU ${line.variant.sku}.`);
        return;
      }
      parsedLines.push({
        variantId: line.variant.variantId,
        qty: line.qty,
        lineDiscountPaisa: disc,
      });
    }
    const invDisc = parsePkrToPaisa(invoiceDiscountStr);
    if (invDisc === null) {
      setError('Invalid invoice discount.');
      return;
    }
    const parsedPayments = [];
    for (const p of payments) {
      const amt = parsePkrToPaisa(p.amountStr);
      if (amt === null || amt <= 0) {
        setError('Each payment line must have a valid amount > 0.');
        return;
      }
      const tend = p.method === 'CASH' ? parsePkrToPaisa(p.tenderedStr) : amt;
      if (tend === null) {
        setError('Invalid cash tendered amount.');
        return;
      }
      parsedPayments.push({
        method: p.method,
        amountPaisa: amt,
        tenderedPaisa: p.method === 'CASH' ? tend : undefined,
        referenceNo: p.referenceNo.trim() || undefined,
      });
    }

    setSubmitting(true);
    try {
      const rec = await api.checkout(session.sessionToken, {
        clientRequestId: requestId,
        customerId: selectedCustomer?.id,
        priceTier,
        lines: parsedLines,
        invoiceDiscountPaisa: invDisc,
        payments: parsedPayments,
        notes: notes.trim() || undefined,
        managerApprovalId,
      });
      setReceipt(rec);
      setCart([]);
      setInvoiceDiscountStr('0');
      setNotes('');
      setSelectedCustomer(null);
      setRequestId(newRequestId());
      setPayments([{ method: 'CASH', amountStr: '0', tenderedStr: '0', referenceNo: '' }]);
      onSaleCompleted?.();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  };

  const handleCheckoutClick = () => {
    if (cart.length === 0) {
      setError('Add at least one SKU to the cart.');
      return;
    }
    if (totals.exceedsCap && !session.permissions.includes('auth.manager_approve')) {
      setApprovalOpen(true);
    } else {
      void executeCheckout();
    }
  };

  if (shiftLoading) {
    return <div className="text-sm text-stone-400">Checking active cash shift...</div>;
  }

  if (!activeShift) {
    return (
      <div className="max-w-md mx-auto mt-10 bg-stone-900 border border-stone-800 rounded-2xl p-6 space-y-4">
        <h2 className="text-lg font-bold text-stone-100">Open Cash Shift to Start Selling</h2>
        <p className="text-xs text-stone-400">
          No cash session is currently open at [{session.locationCode}] {session.locationName}.
        </p>
        {error && (
          <div className="rounded bg-red-950/50 border border-red-500/40 px-3 py-2 text-xs text-red-200">
            {error}
          </div>
        )}
        <form onSubmit={handleOpenShift} className="space-y-3">
          <div>
            <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
              Opening Cash Float (PKR)
            </label>
            <input
              type="text"
              required
              autoFocus
              value={openingFloatStr}
              onChange={(e) => setOpeningFloatStr(e.target.value)}
              className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100 font-mono"
            />
          </div>
          <button
            type="submit"
            disabled={openingShift}
            className="w-full rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 py-2.5 text-xs font-semibold text-stone-950 cursor-pointer"
          >
            {openingShift ? 'Opening...' : 'Open Cash Shift'}
          </button>
        </form>
      </div>
    );
  }

  return (
    <div className="grid grid-cols-1 xl:grid-cols-12 gap-5">
      {/* Left: Search + Cart */}
      <div className="xl:col-span-7 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-lg font-bold text-stone-100 flex items-center gap-2">
              <ShoppingCart className="w-5 h-5 text-amber-400" />
              POS Register · {session.locationCode}
            </h2>
            <p className="text-xs text-stone-400">
              Shift {activeShift.sessionNo} · Cashier: {activeShift.cashierName}
            </p>
          </div>
          {canWholesale && (
            <div className="inline-flex rounded-lg border border-stone-700 bg-stone-900 p-0.5 text-xs">
              {(['RETAIL', 'WHOLESALE'] as const).map((tier) => (
                <button
                  key={tier}
                  type="button"
                  onClick={() => setPriceTier(tier)}
                  className={`px-3 py-1 rounded-md font-semibold cursor-pointer ${
                    priceTier === tier ? 'bg-amber-600 text-stone-950' : 'text-stone-300'
                  }`}
                >
                  {tier}
                </button>
              ))}
            </div>
          )}
        </div>

        <VariantSearchPicker
          sessionToken={session.sessionToken}
          locationId={session.locationId}
          placeholder="Search SKU, product name, category, size, or colour (arrows + Enter)..."
          onSelect={addVariantToCart}
        />

        {error && (
          <div className="rounded-lg border border-red-500/40 bg-red-950/50 px-3.5 py-2.5 text-xs text-red-200">
            {error}
          </div>
        )}

        <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
          {cart.length === 0 ? (
            <div className="p-10 text-center text-sm text-stone-500">
              Cart is empty. Search by SKU, product name, size, or colour above.
            </div>
          ) : (
            <table className="w-full text-left text-xs">
              <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
                <tr>
                  <th className="px-3 py-2.5">Item</th>
                  <th className="px-3 py-2.5 text-right">Price</th>
                  <th className="px-3 py-2.5 text-right">Qty</th>
                  <th className="px-3 py-2.5 text-right">Disc (PKR)</th>
                  <th className="px-3 py-2.5 text-right">Total</th>
                  <th className="px-3 py-2.5"></th>
                </tr>
              </thead>
              <tbody className="divide-y divide-stone-800">
                {cart.map((line, idx) => {
                  const unit = unitPriceOf(line.variant);
                  const disc = parsePkrToPaisa(line.lineDiscountStr) ?? 0;
                  const lineTotal = line.qty * unit - disc;
                  return (
                    <tr key={line.variant.variantId}>
                      <td className="px-3 py-2.5">
                        <div className="font-semibold text-stone-100">{line.variant.productName}</div>
                        <div className="text-[11px] font-mono text-amber-300">
                          {line.variant.sku}
                          {line.variant.size || line.variant.colour
                            ? ` · ${[line.variant.size, line.variant.colour].filter(Boolean).join('/')}`
                            : ''}
                          <span className="text-stone-500 ml-2">Avail: {line.variant.onHandQty}</span>
                        </div>
                      </td>
                      <td className="px-3 py-2.5 text-right font-mono text-stone-300">
                        {formatPkr(unit)}
                      </td>
                      <td className="px-3 py-2.5 text-right">
                        <input
                          type="number"
                          min={1}
                          value={line.qty}
                          onChange={(e) => {
                            const qty = Math.max(1, Number.parseInt(e.target.value, 10) || 1);
                            setCart((prev) =>
                              prev.map((l, i) => (i === idx ? { ...l, qty } : l)),
                            );
                          }}
                          className="w-16 rounded bg-stone-950 border border-stone-700 px-2 py-1 text-right font-mono text-stone-100"
                        />
                      </td>
                      <td className="px-3 py-2.5 text-right">
                        <input
                          type="text"
                          value={line.lineDiscountStr}
                          onChange={(e) =>
                            setCart((prev) =>
                              prev.map((l, i) =>
                                i === idx ? { ...l, lineDiscountStr: e.target.value } : l,
                              ),
                            )
                          }
                          className="w-20 rounded bg-stone-950 border border-stone-700 px-2 py-1 text-right font-mono text-stone-100"
                        />
                      </td>
                      <td className="px-3 py-2.5 text-right font-mono font-bold text-stone-100">
                        {formatPkr(lineTotal)}
                      </td>
                      <td className="px-3 py-2.5 text-right">
                        <button
                          type="button"
                          onClick={() =>
                            setCart((prev) => prev.filter((_, i) => i !== idx))
                          }
                          className="text-red-400 hover:text-red-300 cursor-pointer"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </div>
      </div>

      {/* Right: Customer, Totals & Split Payments */}
      <div className="xl:col-span-5 space-y-4">
        {/* Customer */}
        <div className="bg-stone-900 border border-stone-800 rounded-xl p-4 space-y-2.5">
          <div className="flex items-center justify-between">
            <span className="text-xs font-bold uppercase text-stone-400">Customer</span>
            {canCreateCustomer && (
              <button
                type="button"
                onClick={() => setNewCustOpen((v) => !v)}
                className="inline-flex items-center gap-1 text-xs text-amber-400 hover:text-amber-300 cursor-pointer"
              >
                <UserPlus className="w-3.5 h-3.5" /> Quick Add
              </button>
            )}
          </div>
          {selectedCustomer ? (
            <div className="flex items-center justify-between rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-xs">
              <div>
                <span className="font-semibold text-stone-100">{selectedCustomer.name}</span>
                {selectedCustomer.phone && (
                  <span className="text-stone-400 ml-2">{selectedCustomer.phone}</span>
                )}
              </div>
              <button
                type="button"
                onClick={() => setSelectedCustomer(null)}
                className="text-stone-400 hover:text-stone-200 cursor-pointer"
              >
                Walk-in
              </button>
            </div>
          ) : (
            <div className="relative">
              <Search className="w-3.5 h-3.5 text-stone-400 absolute left-3 top-2.5" />
              <input
                type="text"
                placeholder="Walk-in customer (search name or phone)..."
                value={customerQuery}
                onChange={(e) => setCustomerQuery(e.target.value)}
                className="w-full rounded-lg bg-stone-950 border border-stone-700 pl-8 pr-3 py-2 text-xs text-stone-100"
              />
              {customerHits.length > 0 && (
                <div className="absolute z-30 mt-1 w-full rounded-lg bg-stone-900 border border-stone-700 shadow-xl divide-y divide-stone-800 max-h-40 overflow-y-auto">
                  {customerHits.map((c) => (
                    <button
                      key={c.id}
                      type="button"
                      onClick={() => {
                        setSelectedCustomer(c);
                        setCustomerQuery('');
                        setCustomerHits([]);
                      }}
                      className="w-full text-left px-3 py-2 text-xs hover:bg-stone-800 cursor-pointer"
                    >
                      <span className="font-semibold text-stone-100">{c.name}</span>
                      <span className="text-stone-400 ml-2">{c.phone}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}

          {newCustOpen && (
            <form onSubmit={handleQuickAddCustomer} className="pt-2 border-t border-stone-800 grid grid-cols-3 gap-2">
              <input
                type="text"
                required
                placeholder="Name"
                value={newCustName}
                onChange={(e) => setNewCustName(e.target.value)}
                className="rounded bg-stone-950 border border-stone-700 px-2 py-1.5 text-xs text-stone-100"
              />
              <input
                type="text"
                required
                placeholder="Phone"
                value={newCustPhone}
                onChange={(e) => setNewCustPhone(e.target.value)}
                className="rounded bg-stone-950 border border-stone-700 px-2 py-1.5 text-xs text-stone-100"
              />
              <div className="flex gap-1">
                <select
                  value={newCustType}
                  onChange={(e) => setNewCustType(e.target.value as 'RETAIL' | 'WHOLESALE')}
                  className="rounded bg-stone-950 border border-stone-700 px-1.5 py-1.5 text-xs text-stone-100"
                >
                  <option value="RETAIL">Retail</option>
                  <option value="WHOLESALE">Wholesale</option>
                </select>
                <button
                  type="submit"
                  className="rounded bg-amber-600 px-2.5 text-xs font-semibold text-stone-950 cursor-pointer"
                >
                  Save
                </button>
              </div>
            </form>
          )}
        </div>

        {/* Totals & Discount */}
        <div className="bg-stone-900 border border-stone-800 rounded-xl p-4 space-y-2.5 text-xs">
          <div className="flex justify-between text-stone-300">
            <span>Gross Subtotal</span>
            <span className="font-mono">{formatPkr(totals.gross)}</span>
          </div>
          <div className="flex items-center justify-between text-stone-300">
            <span>Invoice Discount (PKR)</span>
            <input
              type="text"
              value={invoiceDiscountStr}
              onChange={(e) => setInvoiceDiscountStr(e.target.value)}
              className="w-24 rounded bg-stone-950 border border-stone-700 px-2 py-1 text-right font-mono text-stone-100"
            />
          </div>
          {totals.exceedsCap && (
            <div className="text-[11px] text-amber-400">
              Discount exceeds your role cap ({formatBpsPercent(session.maxDiscountBps)}). Manager approval required.
            </div>
          )}
          <div className="flex justify-between text-base font-bold text-amber-300 pt-2 border-t border-stone-800">
            <span>NET PAYABLE</span>
            <span className="font-mono">{formatPkr(totals.net)}</span>
          </div>
        </div>

        {/* Split Payments */}
        <div className="bg-stone-900 border border-stone-800 rounded-xl p-4 space-y-3 text-xs">
          <div className="flex items-center justify-between">
            <span className="font-bold uppercase text-stone-400 flex items-center gap-1.5">
              <CreditCard className="w-3.5 h-3.5 text-amber-400" />
              Split Payments
            </span>
            <button
              type="button"
              onClick={() =>
                setPayments((prev) => [
                  ...prev,
                  {
                    method: 'CARD',
                    amountStr: paisaToInput(Math.max(0, paymentSummary.remaining)),
                    tenderedStr: '0',
                    referenceNo: '',
                  },
                ])
              }
              className="inline-flex items-center gap-1 text-amber-400 hover:text-amber-300 cursor-pointer"
            >
              <Plus className="w-3.5 h-3.5" /> Add Split
            </button>
          </div>

          <div className="space-y-2">
            {payments.map((p, idx) => (
              <div key={idx} className="grid grid-cols-12 gap-1.5 items-center">
                <select
                  value={p.method}
                  onChange={(e) =>
                    setPayments((prev) =>
                      prev.map((row, i) =>
                        i === idx
                          ? { ...row, method: e.target.value as PaymentMethod }
                          : row,
                      ),
                    )
                  }
                  className="col-span-4 rounded bg-stone-950 border border-stone-700 px-2 py-1.5 text-stone-100"
                >
                  {PAYMENT_METHODS.map((m) => (
                    <option key={m.code} value={m.code}>
                      {m.label}
                    </option>
                  ))}
                </select>
                <input
                  type="text"
                  placeholder="Applied"
                  title="Amount applied to invoice"
                  value={p.amountStr}
                  onChange={(e) =>
                    setPayments((prev) =>
                      prev.map((row, i) =>
                        i === idx
                          ? {
                              ...row,
                              amountStr: e.target.value,
                              tenderedStr:
                                row.method === 'CASH' && row.tenderedStr === row.amountStr
                                  ? e.target.value
                                  : row.tenderedStr,
                            }
                          : row,
                      ),
                    )
                  }
                  className="col-span-3 rounded bg-stone-950 border border-stone-700 px-2 py-1.5 text-right font-mono text-stone-100"
                />
                {p.method === 'CASH' ? (
                  <input
                    type="text"
                    placeholder="Cash Recv"
                    title="Cash tendered by customer"
                    value={p.tenderedStr}
                    onChange={(e) =>
                      setPayments((prev) =>
                        prev.map((row, i) =>
                          i === idx ? { ...row, tenderedStr: e.target.value } : row,
                        ),
                      )
                    }
                    className="col-span-4 rounded bg-stone-950 border border-stone-700 px-2 py-1.5 text-right font-mono text-stone-100"
                  />
                ) : (
                  <input
                    type="text"
                    placeholder="Ref / Txn #"
                    value={p.referenceNo}
                    onChange={(e) =>
                      setPayments((prev) =>
                        prev.map((row, i) =>
                          i === idx ? { ...row, referenceNo: e.target.value } : row,
                        ),
                      )
                    }
                    className="col-span-4 rounded bg-stone-950 border border-stone-700 px-2 py-1.5 text-stone-100"
                  />
                )}
                <div className="col-span-1 text-right">
                  {payments.length > 1 && (
                    <button
                      type="button"
                      onClick={() =>
                        setPayments((prev) => prev.filter((_, i) => i !== idx))
                      }
                      className="text-red-400 cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>

          <div className="flex justify-between pt-2 border-t border-stone-800 text-stone-300">
            <span>Remaining:</span>
            <span
              className={`font-mono font-bold ${
                paymentSummary.remaining === 0 ? 'text-emerald-400' : 'text-amber-400'
              }`}
            >
              {formatPkr(paymentSummary.remaining)}
            </span>
          </div>
          {paymentSummary.change > 0 && (
            <div className="flex justify-between text-emerald-300 font-bold">
              <span>Change to Return:</span>
              <span className="font-mono">{formatPkr(paymentSummary.change)}</span>
            </div>
          )}

          <input
            type="text"
            placeholder="Optional invoice notes..."
            value={notes}
            onChange={(e) => setNotes(e.target.value)}
            className="w-full rounded bg-stone-950 border border-stone-700 px-3 py-1.5 text-xs text-stone-100"
          />

          <button
            type="button"
            disabled={submitting || cart.length === 0 || paymentSummary.remaining !== 0}
            onClick={handleCheckoutClick}
            className="w-full rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-40 py-2.5 text-sm font-bold text-stone-950 cursor-pointer"
          >
            {submitting ? 'Completing Sale...' : `Complete Sale · ${formatPkr(totals.net)}`}
          </button>
        </div>
      </div>

      {approvalOpen && (
        <ManagerApprovalModal
          sessionToken={session.sessionToken}
          actionType="POS_DISCOUNT"
          targetEntity="sale"
          targetId="pending"
          title="Manager Approval Required for Discount"
          description="Discount exceeds your role cap. Authorize to complete this sale."
          onApproved={(appr) => {
            setApprovalOpen(false);
            void executeCheckout(appr.approvalId);
          }}
          onCancel={() => setApprovalOpen(false)}
        />
      )}

      {receipt && (
        <ReceiptPreviewModal
          sessionToken={session.sessionToken}
          receipt={receipt}
          onClose={() => setReceipt(null)}
        />
      )}
    </div>
  );
};
