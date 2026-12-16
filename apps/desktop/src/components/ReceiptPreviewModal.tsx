import React, { useState } from 'react';
import { Printer, X } from 'lucide-react';
import { api, ApiError } from '../api/client';
import type { ReceiptDto } from '../types/phase3';
import { formatDateTime } from '../utils/format';
import { formatPkr } from '../utils/money';

interface Props {
  sessionToken: string;
  receipt: ReceiptDto;
  onClose: () => void;
  onPrinted?: () => void;
}

export const ReceiptPreviewModal: React.FC<Props> = ({
  sessionToken,
  receipt,
  onClose,
  onPrinted,
}) => {
  const [printing, setPrinting] = useState(false);
  const [printCount, setPrintCount] = useState(receipt.printCount);
  const [error, setError] = useState<string | null>(null);

  const isDuplicate = printCount > 0;
  const widthClass = receipt.paperWidthMm === 58 ? 'max-w-[260px]' : 'max-w-[340px]';

  const handlePrint = async () => {
    setPrinting(true);
    setError(null);
    try {
      const res = await api.recordReceiptPrint(sessionToken, receipt.saleId);
      setPrintCount(res.printNumber);
      window.print();
      onPrinted?.();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setPrinting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/80 flex items-center justify-center p-4 overflow-y-auto">
      <div className="bg-stone-900 border border-stone-700 rounded-xl p-5 shadow-2xl space-y-4 max-h-[92vh] overflow-y-auto print:border-none print:bg-white print:p-0 print:shadow-none">
        <div className="flex items-center justify-between gap-4 print:hidden">
          <div className="text-sm font-bold text-stone-100">
            Receipt Preview ({receipt.paperWidthMm}mm)
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={printing}
              onClick={() => void handlePrint()}
              className="inline-flex items-center gap-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-3.5 py-1.5 text-xs font-semibold text-stone-950 cursor-pointer"
            >
              <Printer className="w-3.5 h-3.5" />
              {printing ? 'Printing...' : isDuplicate ? 'Reprint Receipt' : 'Print Receipt'}
            </button>
            <button
              type="button"
              onClick={onClose}
              className="rounded border border-stone-700 p-1.5 text-stone-300 hover:bg-stone-800 cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {error && (
          <div className="rounded border border-red-500/40 bg-red-950/50 px-3 py-2 text-xs text-red-200 print:hidden">
            {error}
          </div>
        )}

        {/* Thermal Receipt Paper */}
        <div
          className={`mx-auto ${widthClass} bg-white text-black font-mono text-[11px] leading-snug p-4 rounded shadow print:shadow-none print:p-0`}
        >
          <div className="text-center border-b border-dashed border-black pb-2 mb-2">
            <div className="text-sm font-bold uppercase">{receipt.storeName}</div>
            {receipt.address && <div>{receipt.address}</div>}
            {receipt.phone && <div>Tel: {receipt.phone}</div>}
            {isDuplicate && (
              <div className="mt-1 font-bold tracking-widest border border-black inline-block px-2 py-0.5">
                DUPLICATE REPRINT #{printCount}
              </div>
            )}
          </div>

          <div className="space-y-0.5 border-b border-dashed border-black pb-2 mb-2">
            <div className="flex justify-between">
              <span>Invoice:</span>
              <span className="font-bold">{receipt.invoiceNo}</span>
            </div>
            <div className="flex justify-between">
              <span>Date:</span>
              <span>{formatDateTime(receipt.soldAt)}</span>
            </div>
            <div className="flex justify-between">
              <span>Branch:</span>
              <span>{receipt.locationCode}</span>
            </div>
            <div className="flex justify-between">
              <span>Cashier:</span>
              <span>{receipt.cashierName}</span>
            </div>
            {receipt.customerName && (
              <div className="flex justify-between">
                <span>Customer:</span>
                <span>
                  {receipt.customerName}
                  {receipt.customerPhone ? ` (${receipt.customerPhone})` : ''}
                </span>
              </div>
            )}
          </div>

          <div className="space-y-1.5 border-b border-dashed border-black pb-2 mb-2">
            {receipt.lines.map((line) => (
              <div key={line.lineNo}>
                <div className="font-bold">
                  {line.name}
                  {line.size || line.colour
                    ? ` (${[line.size, line.colour].filter(Boolean).join('/')})`
                    : ''}
                </div>
                <div className="flex justify-between text-[10px]">
                  <span>
                    {line.sku} · {line.qty} × {formatPkr(line.unitPricePaisa)}
                  </span>
                  <span className="font-bold">{formatPkr(line.lineTotalPaisa)}</span>
                </div>
                {line.lineDiscountPaisa > 0 && (
                  <div className="flex justify-between text-[10px]">
                    <span>Line Discount</span>
                    <span>-{formatPkr(line.lineDiscountPaisa)}</span>
                  </div>
                )}
              </div>
            ))}
          </div>

          <div className="space-y-0.5 border-b border-dashed border-black pb-2 mb-2">
            <div className="flex justify-between">
              <span>Gross Total</span>
              <span>{formatPkr(receipt.grossPaisa)}</span>
            </div>
            {receipt.lineDiscountPaisa + receipt.invoiceDiscountPaisa > 0 && (
              <div className="flex justify-between">
                <span>Total Discount</span>
                <span>-{formatPkr(receipt.lineDiscountPaisa + receipt.invoiceDiscountPaisa)}</span>
              </div>
            )}
            <div className="flex justify-between text-xs font-bold pt-1 border-t border-dotted border-black">
              <span>NET TOTAL</span>
              <span>{formatPkr(receipt.totalPaisa)}</span>
            </div>
          </div>

          <div className="space-y-0.5 border-b border-dashed border-black pb-2 mb-2">
            {receipt.payments.map((p, idx) => (
              <div key={`${p.method}-${idx}`}>
                <div className="flex justify-between">
                  <span>{p.methodLabel}</span>
                  <span>{formatPkr(p.tenderedPaisa)}</span>
                </div>
                {p.referenceNo && (
                  <div className="text-[10px]">Ref: {p.referenceNo}</div>
                )}
              </div>
            ))}
            {receipt.changePaisa > 0 && (
              <div className="flex justify-between font-bold">
                <span>Change Returned</span>
                <span>{formatPkr(receipt.changePaisa)}</span>
              </div>
            )}
          </div>

          {receipt.footer && (
            <div className="text-center text-[10px] pt-1">{receipt.footer}</div>
          )}
        </div>
      </div>
    </div>
  );
};
