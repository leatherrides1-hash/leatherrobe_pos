import React, { useEffect, useRef, useState } from 'react';
import { Search } from 'lucide-react';
import { api } from '../api/client';
import type { VariantSearchResultDto } from '../types/phase2';
import { formatPkr } from '../utils/money';

interface Props {
  sessionToken: string;
  locationId?: string;
  placeholder?: string;
  onSelect: (variant: VariantSearchResultDto) => void;
}

/**
 * Keyboard-first SKU / product / category / size / colour search picker (no barcodes).
 */
export const VariantSearchPicker: React.FC<Props> = ({
  sessionToken,
  locationId,
  placeholder = 'Search by SKU, product name, category, size, or colour...',
  onSelect,
}) => {
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<VariantSearchResultDto[]>([]);
  const [open, setOpen] = useState(false);
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const trimmed = query.trim();
    if (!trimmed) {
      setResults([]);
      return;
    }
    const timer = window.setTimeout(async () => {
      try {
        const hits = await api.searchVariants(sessionToken, {
          query: trimmed,
          locationId,
          limit: 12,
        });
        setResults(hits);
        setActiveIndex(0);
        setOpen(true);
      } catch {
        setResults([]);
      }
    }, 120);
    return () => window.clearTimeout(timer);
  }, [query, locationId, sessionToken]);

  const choose = (item: VariantSearchResultDto) => {
    onSelect(item);
    setQuery('');
    setResults([]);
    setOpen(false);
    inputRef.current?.focus();
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (!open || results.length === 0) return;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      setActiveIndex((i) => Math.min(results.length - 1, i + 1));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setActiveIndex((i) => Math.max(0, i - 1));
    } else if (e.key === 'Enter') {
      e.preventDefault();
      choose(results[activeIndex]);
    } else if (e.key === 'Escape') {
      setOpen(false);
    }
  };

  return (
    <div className="relative">
      <div className="relative">
        <Search className="w-4 h-4 text-stone-400 absolute left-3 top-2.5" />
        <input
          ref={inputRef}
          type="text"
          value={query}
          placeholder={placeholder}
          onChange={(e) => setQuery(e.target.value)}
          onFocus={() => results.length > 0 && setOpen(true)}
          onKeyDown={handleKeyDown}
          className="w-full rounded-lg bg-stone-950 border border-stone-700 pl-9 pr-3 py-2 text-sm text-stone-100 focus:border-amber-500 focus:outline-none"
        />
      </div>

      {open && results.length > 0 && (
        <div className="absolute z-40 mt-1 w-full rounded-lg bg-stone-900 border border-stone-700 shadow-2xl max-h-64 overflow-y-auto divide-y divide-stone-800">
          {results.map((item, idx) => (
            <button
              key={item.variantId}
              type="button"
              onClick={() => choose(item)}
              className={`w-full text-left px-3 py-2 flex items-center justify-between gap-3 text-xs cursor-pointer ${
                idx === activeIndex ? 'bg-amber-600/20 text-stone-100' : 'hover:bg-stone-800/70 text-stone-200'
              }`}
            >
              <div>
                <div className="font-medium">
                  <span className="font-mono text-amber-300 mr-2">{item.sku}</span>
                  {item.productName}
                </div>
                <div className="text-[11px] text-stone-400">
                  {item.categoryName}
                  {item.size ? ` · Size ${item.size}` : ''}
                  {item.colour ? ` · ${item.colour}` : ''}
                </div>
              </div>
              <div className="text-right shrink-0">
                <div className="font-semibold text-stone-200">{formatPkr(item.retailPricePaisa)}</div>
                <div className="text-[11px] text-stone-400">On hand: {item.onHandQty}</div>
              </div>
            </button>
          ))}
        </div>
      )}
    </div>
  );
};
