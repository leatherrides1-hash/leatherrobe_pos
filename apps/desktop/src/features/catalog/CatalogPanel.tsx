import React, { useCallback, useEffect, useState } from 'react';
import { CheckCircle2, Edit3, FolderTree, Plus, Search, Sparkles, Tag, Trash2 } from 'lucide-react';
import { api, ApiError } from '../../api/client';
import type { SessionDto } from '../../types/phase1';
import type { CategoryDto, ProductListItemDto } from '../../types/phase2';
import { formatPkr, paisaToInput, parsePkrToPaisa } from '../../utils/money';

interface Props {
  session: SessionDto;
}

interface VariantDraft {
  id?: string;
  sku: string;
  size: string;
  colour: string;
  costPkr: string;
  retailPkr: string;
  wholesalePkr: string;
  reorderLevel: number;
  openingStockQty: number;
  isActive: boolean;
  hasMovements: boolean;
}

export const CatalogPanel: React.FC<Props> = ({ session }) => {
  const canManage = session.permissions.includes('catalog.manage');
  const canViewCost = session.permissions.includes('catalog.view_cost');

  const [categories, setCategories] = useState<CategoryDto[]>([]);
  const [products, setProducts] = useState<ProductListItemDto[]>([]);
  const [total, setTotal] = useState(0);
  const [selectedCategoryId, setSelectedCategoryId] = useState<string>('');
  const [scope, setScope] = useState<'ALL' | 'OWN' | 'INDUSTRY_PENDING' | 'VERIFIED'>('ALL');
  const [search, setSearch] = useState('');
  const [includeInactive, setIncludeInactive] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Verification modal
  const [verifyTarget, setVerifyTarget] = useState<ProductListItemDto | null>(null);
  const [verifyStatus, setVerifyStatus] = useState<'VERIFIED' | 'REJECTED'>('VERIFIED');
  const [verifyComment, setVerifyComment] = useState('');
  const [verifying, setVerifying] = useState(false);

  // Delete confirmation modal
  const [deleteTarget, setDeleteTarget] = useState<ProductListItemDto | null>(null);
  const [deleting, setDeleting] = useState(false);

  // Product modal
  const [productModalOpen, setProductModalOpen] = useState(false);
  const [editingProductId, setEditingProductId] = useState<string | null>(null);
  const [pCategoryId, setPCategoryId] = useState('');
  const [pName, setPName] = useState('');
  const [pMaterial, setPMaterial] = useState('');
  const [pDescription, setPDescription] = useState('');
  const [pActive, setPActive] = useState(true);
  const [variants, setVariants] = useState<VariantDraft[]>([]);
  const [savingProduct, setSavingProduct] = useState(false);

  // Category modal
  const [catModalOpen, setCatModalOpen] = useState(false);
  const [editingCat, setEditingCat] = useState<CategoryDto | null>(null);
  const [catCode, setCatCode] = useState('');
  const [catName, setCatName] = useState('');
  const [catOrder, setCatOrder] = useState(10);
  const [catActive, setCatActive] = useState(true);

  const loadAll = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [cats, page] = await Promise.all([
        api.listCategories(session.sessionToken, includeInactive),
        api.listProducts(session.sessionToken, {
          search: search.trim() || undefined,
          categoryId: selectedCategoryId || undefined,
          scope,
          includeInactive,
          limit: 100,
          offset: 0,
        }),
      ]);
      setCategories(cats);
      setProducts(page.items);
      setTotal(page.total);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [includeInactive, scope, search, selectedCategoryId, session.sessionToken]);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  const openNewProduct = async () => {
    const defaultCat = selectedCategoryId || categories.find((c) => c.isActive)?.id || '';
    setEditingProductId(null);
    setPCategoryId(defaultCat);
    setPName('');
    setPMaterial('Full-Grain Leather');
    setPDescription('');
    setPActive(true);
    let suggested = 'SKU-0001';
    if (defaultCat) {
      try {
        suggested = await api.suggestProductCode(session.sessionToken, defaultCat);
      } catch {
        // Keep fallback
      }
    }
    setVariants([
      {
        sku: `${suggested}-M-BLK`,
        size: 'M',
        colour: 'Black',
        costPkr: '0',
        retailPkr: '0',
        wholesalePkr: '0',
        reorderLevel: 3,
        openingStockQty: 0,
        isActive: true,
        hasMovements: false,
      },
    ]);
    setError(null);
    setProductModalOpen(true);
  };

  const openEditProduct = async (productId: string) => {
    setError(null);
    try {
      const detail = await api.getProduct(session.sessionToken, productId);
      setEditingProductId(detail.id);
      setPCategoryId(detail.categoryId);
      setPName(detail.name);
      setPMaterial(detail.material);
      setPDescription(detail.description);
      setPActive(detail.isActive);
      setVariants(
        detail.variants.map((v) => ({
          id: v.id,
          sku: v.sku,
          size: v.size,
          colour: v.colour,
          costPkr: v.costPricePaisa !== null ? paisaToInput(v.costPricePaisa) : '',
          retailPkr: paisaToInput(v.retailPricePaisa),
          wholesalePkr: paisaToInput(v.wholesalePricePaisa),
          reorderLevel: v.reorderLevel,
          openingStockQty: v.totalOnHand,
          isActive: v.isActive,
          hasMovements: v.hasMovements,
        })),
      );
      setProductModalOpen(true);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  const handleSuggestSku = async (index: number) => {
    if (!pCategoryId) return;
    try {
      const base = await api.suggestProductCode(session.sessionToken, pCategoryId);
      const row = variants[index];
      const suffix = [row.size.trim(), row.colour.trim()]
        .filter(Boolean)
        .map((s) => s.toUpperCase().replace(/[^A-Z0-9]/g, '').slice(0, 4))
        .join('-');
      const nextSku = suffix ? `${base}-${suffix}` : base;
      setVariants((prev) => prev.map((v, i) => (i === index ? { ...v, sku: nextSku } : v)));
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  const addVariantRow = () => {
    setVariants((prev) => [
      ...prev,
      {
        sku: '',
        size: '',
        colour: '',
        costPkr: prev[0]?.costPkr ?? '0',
        retailPkr: prev[0]?.retailPkr ?? '0',
        wholesalePkr: prev[0]?.wholesalePkr ?? '0',
        reorderLevel: prev[0]?.reorderLevel ?? 2,
        openingStockQty: 0,
        isActive: true,
        hasMovements: false,
      },
    ]);
  };

  const handleSaveProduct = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    const parsedVariants = [];
    for (const v of variants) {
      const retail = parsePkrToPaisa(v.retailPkr);
      const wholesale = parsePkrToPaisa(v.wholesalePkr);
      const cost = canViewCost ? parsePkrToPaisa(v.costPkr) : undefined;
      if (retail === null || wholesale === null) {
        setError(`Invalid retail or wholesale PKR price for SKU '${v.sku || '(blank)'}'.`);
        return;
      }
      if (canViewCost && cost === null) {
        setError(`Invalid cost PKR price for SKU '${v.sku || '(blank)'}'.`);
        return;
      }
      parsedVariants.push({
        id: v.id,
        sku: v.sku,
        size: v.size,
        colour: v.colour,
        costPricePaisa: cost ?? undefined,
        retailPricePaisa: retail,
        wholesalePricePaisa: wholesale,
        reorderLevel: v.reorderLevel,
        openingStockQty: v.id ? undefined : v.openingStockQty,
        isActive: v.isActive,
      });
    }

    setSavingProduct(true);
    try {
      await api.saveProduct(session.sessionToken, {
        productId: editingProductId ?? undefined,
        categoryId: pCategoryId,
        name: pName,
        description: pDescription,
        material: pMaterial,
        isActive: pActive,
        variants: parsedVariants,
      });
      setProductModalOpen(false);
      await loadAll();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    } finally {
      setSavingProduct(false);
    }
  };

  const openCategoryModal = (cat: CategoryDto | null) => {
    setEditingCat(cat);
    setCatCode(cat?.code ?? '');
    setCatName(cat?.name ?? '');
    setCatOrder(cat?.sortOrder ?? (categories.length + 1) * 10);
    setCatActive(cat?.isActive ?? true);
    setCatModalOpen(true);
  };

  const handleSaveCategory = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      await api.saveCategory(session.sessionToken, {
        categoryId: editingCat?.id,
        code: editingCat ? undefined : catCode,
        name: catName,
        sortOrder: catOrder,
        isActive: catActive,
      });
      setCatModalOpen(false);
      await loadAll();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : String(err));
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-bold text-stone-100">Products, Categories &amp; SKUs</h2>
          <p className="text-xs text-stone-400">
            Identify products by unique SKU and keyboard search (name, SKU, category, size, colour).
          </p>
        </div>
        {canManage && (
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => openCategoryModal(null)}
              className="inline-flex items-center gap-1.5 rounded-lg border border-stone-700 bg-stone-900 hover:bg-stone-800 px-3 py-2 text-xs font-semibold text-stone-200 cursor-pointer"
            >
              <FolderTree className="w-3.5 h-3.5 text-amber-400" />
              New Category
            </button>
            <button
              type="button"
              onClick={() => void openNewProduct()}
              className="inline-flex items-center gap-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 px-3.5 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
            >
              <Plus className="w-4 h-4" />
              New Product
            </button>
          </div>
        )}
      </div>

      {/* Category pills */}
      <div className="flex flex-wrap items-center gap-1.5">
        <button
          type="button"
          onClick={() => setSelectedCategoryId('')}
          className={`rounded-lg px-3 py-1.5 text-xs font-semibold cursor-pointer ${
            selectedCategoryId === ''
              ? 'bg-amber-600 text-stone-950'
              : 'bg-stone-900 border border-stone-800 text-stone-300 hover:bg-stone-800'
          }`}
        >
          All Categories ({total})
        </button>
        {categories.map((cat) => (
          <div key={cat.id} className="inline-flex items-center">
            <button
              type="button"
              onClick={() => setSelectedCategoryId(cat.id)}
              className={`rounded-lg px-3 py-1.5 text-xs font-semibold cursor-pointer ${
                selectedCategoryId === cat.id
                  ? 'bg-amber-600 text-stone-950'
                  : 'bg-stone-900 border border-stone-800 text-stone-300 hover:bg-stone-800'
              }`}
            >
              {cat.name} ({cat.productCount})
            </button>
            {canManage && selectedCategoryId === cat.id && (
              <button
                type="button"
                title="Edit category"
                onClick={() => openCategoryModal(cat)}
                className="ml-1 p-1 rounded border border-stone-700 text-stone-300 hover:bg-stone-800 cursor-pointer"
              >
                <Edit3 className="w-3 h-3" />
              </button>
            )}
          </div>
        ))}
      </div>

      {/* Scope filter (Industry verification vs Outlet own products) */}
      <div className="flex flex-wrap items-center gap-2">
        {(
          [
            { key: 'ALL', label: 'All Products' },
            { key: 'INDUSTRY_PENDING', label: 'Industry Pending Verification' },
            { key: 'VERIFIED', label: 'Verified Industry Products' },
            { key: 'OWN', label: `Own Branch (${session.locationCode})` },
          ] as const
        ).map((s) => (
          <button
            key={s.key}
            type="button"
            onClick={() => setScope(s.key)}
            className={`rounded-lg px-3 py-1.5 text-xs font-medium border cursor-pointer ${
              scope === s.key
                ? 'bg-emerald-600/20 border-emerald-500 text-emerald-300'
                : 'bg-stone-900 border-stone-800 text-stone-300 hover:border-stone-700'
            }`}
          >
            {s.label}
          </button>
        ))}
      </div>

      {/* Search bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="relative flex-1 min-w-[260px] max-w-md">
          <Search className="w-4 h-4 text-stone-400 absolute left-3 top-2.5" />
          <input
            type="text"
            placeholder="Search product, SKU, size, colour, material..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-lg bg-stone-900 border border-stone-700 pl-9 pr-3 py-2 text-xs text-stone-100 focus:border-amber-500 focus:outline-none"
          />
        </div>
        <label className="flex items-center gap-2 text-xs text-stone-400 cursor-pointer">
          <input
            type="checkbox"
            checked={includeInactive}
            onChange={(e) => setIncludeInactive(e.target.checked)}
          />
          Show inactive
        </label>
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/40 bg-red-950/50 px-4 py-2.5 text-sm text-red-200">
          {error}
        </div>
      )}

      {/* Product table */}
      <div className="bg-stone-900 border border-stone-800 rounded-xl overflow-hidden">
        {loading ? (
          <div className="p-6 text-sm text-stone-400">Loading catalog...</div>
        ) : products.length === 0 ? (
          <div className="p-8 text-center text-sm text-stone-400">
            No products found. Click <span className="text-amber-400 font-semibold">New Product</span> to add your first SKU.
          </div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="bg-stone-950/70 uppercase text-stone-400 border-b border-stone-800">
              <tr>
                <th className="px-4 py-3">Product</th>
                <th className="px-4 py-3">Origin / Verification</th>
                <th className="px-4 py-3">Category</th>
                <th className="px-4 py-3">Material</th>
                <th className="px-4 py-3">SKUs</th>
                <th className="px-4 py-3">Retail Range</th>
                <th className="px-4 py-3">Total Stock</th>
                <th className="px-4 py-3">Status</th>
                <th className="px-4 py-3 text-right">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-stone-800">
              {products.map((p) => (
                <tr key={p.id} className="hover:bg-stone-800/40">
                  <td className="px-4 py-3 font-semibold text-stone-100">{p.name}</td>
                  <td className="px-4 py-3">
                    <div className="flex flex-wrap items-center gap-1.5">
                      {p.originLocationCode && (
                        <span className="rounded bg-stone-800 px-1.5 py-0.5 text-[10px] font-mono text-stone-300">
                          {p.originLocationCode}
                        </span>
                      )}
                      {p.verificationStatus && (
                        <span
                          className={`rounded px-1.5 py-0.5 text-[10px] font-semibold ${
                            p.verificationStatus === 'VERIFIED'
                              ? 'bg-emerald-950/70 text-emerald-300'
                              : p.verificationStatus === 'REJECTED'
                                ? 'bg-red-950/70 text-red-300'
                                : 'bg-amber-950/70 text-amber-300'
                          }`}
                        >
                          {p.verificationStatus}
                        </span>
                      )}
                    </div>
                    {p.verificationComment && (
                      <div className="mt-0.5 text-[10px] text-stone-400 truncate max-w-[180px]" title={p.verificationComment}>
                        {p.verificationComment}
                      </div>
                    )}
                  </td>
                  <td className="px-4 py-3 text-stone-300">{p.categoryName}</td>
                  <td className="px-4 py-3 text-stone-400">{p.material || '—'}</td>
                  <td className="px-4 py-3 text-stone-300">
                    {p.activeVariantCount}/{p.variantCount}
                  </td>
                  <td className="px-4 py-3 text-amber-300 font-medium">
                    {p.minRetailPaisa === null
                      ? '—'
                      : p.minRetailPaisa === p.maxRetailPaisa
                        ? formatPkr(p.minRetailPaisa)
                        : `${formatPkr(p.minRetailPaisa)} – ${formatPkr(p.maxRetailPaisa!)}`}
                  </td>
                  <td className="px-4 py-3 font-mono text-stone-200">{p.totalOnHand}</td>
                  <td className="px-4 py-3">
                    <span
                      className={`rounded px-2 py-0.5 text-[11px] ${
                        p.isActive
                          ? 'bg-emerald-950/70 text-emerald-300'
                          : 'bg-red-950/70 text-red-300'
                      }`}
                    >
                      {p.isActive ? 'Active' : 'Inactive'}
                    </span>
                  </td>
                  <td className="px-4 py-3 text-right">
                    <div className="inline-flex items-center gap-1.5">
                      {canManage && p.originLocationId !== session.locationId && (
                        <button
                          type="button"
                          onClick={() => {
                            setVerifyTarget(p);
                            setVerifyStatus(p.verificationStatus === 'REJECTED' ? 'REJECTED' : 'VERIFIED');
                            setVerifyComment(p.verificationComment || '');
                            setError(null);
                          }}
                          className="inline-flex items-center gap-1 rounded border border-emerald-700/60 px-2.5 py-1 text-xs text-emerald-300 hover:bg-emerald-950/60 cursor-pointer"
                        >
                          <CheckCircle2 className="w-3.5 h-3.5" />
                          Verify
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => void openEditProduct(p.id)}
                        className="inline-flex items-center gap-1 rounded border border-stone-700 px-2.5 py-1 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
                      >
                        <Edit3 className="w-3.5 h-3.5" />
                        {canManage ? 'Edit' : 'View'}
                      </button>
                      {canManage && (
                        <button
                          type="button"
                          onClick={() => {
                            setError(null);
                            setDeleteTarget(p);
                          }}
                          className="inline-flex items-center gap-1 rounded border border-red-800/70 px-2.5 py-1 text-xs text-red-300 hover:bg-red-950/60 cursor-pointer"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                          Delete
                        </button>
                      )}
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {/* Product & Variants Modal */}
      {productModalOpen && (
        <div className="fixed inset-0 z-50 bg-black/80 flex items-center justify-center p-4 overflow-y-auto">
          <div className="w-full max-w-4xl bg-stone-900 border border-stone-700 rounded-xl p-6 shadow-2xl my-6">
            <h3 className="text-base font-bold text-stone-100 flex items-center gap-2 mb-4">
              <Tag className="w-4 h-4 text-amber-400" />
              {editingProductId ? 'Edit Product & SKU Variants' : 'New Product & SKU Variants'}
            </h3>

            <form onSubmit={handleSaveProduct} className="space-y-4">
              <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                <div>
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    Category
                  </label>
                  <select
                    required
                    disabled={!canManage}
                    value={pCategoryId}
                    onChange={(e) => setPCategoryId(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  >
                    {categories.map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.name}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    Product Name
                  </label>
                  <input
                    type="text"
                    required
                    disabled={!canManage}
                    value={pName}
                    onChange={(e) => setPName(e.target.value)}
                    placeholder="e.g. Classic Biker Jacket"
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  />
                </div>
                <div>
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    Leather / Material
                  </label>
                  <input
                    type="text"
                    disabled={!canManage}
                    value={pMaterial}
                    onChange={(e) => setPMaterial(e.target.value)}
                    placeholder="e.g. Full-Grain Cowhide"
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  />
                </div>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-4 gap-3 items-end">
                <div className="md:col-span-3">
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    Description
                  </label>
                  <input
                    type="text"
                    disabled={!canManage}
                    value={pDescription}
                    onChange={(e) => setPDescription(e.target.value)}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                  />
                </div>
                <label className="flex items-center gap-2 text-xs text-stone-200 pb-2 cursor-pointer">
                  <input
                    type="checkbox"
                    disabled={!canManage}
                    checked={pActive}
                    onChange={(e) => setPActive(e.target.checked)}
                  />
                  Product Active
                </label>
              </div>

              <div className="border-t border-stone-800 pt-3">
                <div className="flex items-center justify-between mb-2">
                  <span className="text-xs font-bold uppercase tracking-wider text-amber-400">
                    SKU Variants ({variants.length})
                  </span>
                  {canManage && (
                    <button
                      type="button"
                      onClick={addVariantRow}
                      className="inline-flex items-center gap-1 rounded border border-stone-700 px-2.5 py-1 text-xs text-stone-200 hover:bg-stone-800 cursor-pointer"
                    >
                      <Plus className="w-3.5 h-3.5" /> Add SKU Variant
                    </button>
                  )}
                </div>

                <div className="grid grid-cols-12 gap-2 px-2 pb-1 text-[10px] font-semibold uppercase text-stone-400">
                  <div className="col-span-3">SKU</div>
                  <div className="col-span-1">Size</div>
                  <div className="col-span-1">Colour</div>
                  {canViewCost && <div className="col-span-1">Cost</div>}
                  <div className={canViewCost ? 'col-span-2' : 'col-span-3'}>Retail</div>
                  <div className="col-span-1">Wholesale</div>
                  <div className="col-span-1">Reorder</div>
                  <div className="col-span-1">Stock ({session.locationCode})</div>
                  <div className="col-span-1 text-right">Active</div>
                </div>

                <div className="space-y-2 max-h-72 overflow-y-auto pr-1">
                  {variants.map((v, idx) => (
                    <div
                      key={v.id ?? `new-${idx}`}
                      className="grid grid-cols-12 gap-2 items-center bg-stone-950 border border-stone-800 rounded-lg p-2 text-xs"
                    >
                      <div className="col-span-3 flex gap-1">
                        <input
                          type="text"
                          required
                          disabled={!canManage || v.hasMovements}
                          title={v.hasMovements ? 'SKU locked because stock movements exist' : 'Unique SKU'}
                          placeholder="SKU"
                          value={v.sku}
                          onChange={(e) =>
                            setVariants((prev) =>
                              prev.map((row, i) =>
                                i === idx ? { ...row, sku: e.target.value.toUpperCase() } : row,
                              ),
                            )
                          }
                          className="w-full rounded bg-stone-900 border border-stone-700 px-2 py-1.5 font-mono text-amber-300"
                        />
                        {canManage && !v.hasMovements && (
                          <button
                            type="button"
                            title="Suggest SKU"
                            onClick={() => void handleSuggestSku(idx)}
                            className="p-1.5 rounded border border-stone-700 text-stone-400 hover:text-amber-300 cursor-pointer"
                          >
                            <Sparkles className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </div>
                      <input
                        type="text"
                        disabled={!canManage}
                        placeholder="Size"
                        value={v.size}
                        onChange={(e) =>
                          setVariants((prev) =>
                            prev.map((row, i) => (i === idx ? { ...row, size: e.target.value } : row)),
                          )
                        }
                        className="col-span-1 rounded bg-stone-900 border border-stone-700 px-2 py-1.5 text-stone-100"
                      />
                      <input
                        type="text"
                        disabled={!canManage}
                        placeholder="Colour"
                        value={v.colour}
                        onChange={(e) =>
                          setVariants((prev) =>
                            prev.map((row, i) => (i === idx ? { ...row, colour: e.target.value } : row)),
                          )
                        }
                        className="col-span-1 rounded bg-stone-900 border border-stone-700 px-2 py-1.5 text-stone-100"
                      />
                      {canViewCost && (
                        <input
                          type="text"
                          required
                          disabled={!canManage}
                          placeholder="Cost PKR"
                          title="Cost Price (PKR)"
                          value={v.costPkr}
                          onChange={(e) =>
                            setVariants((prev) =>
                              prev.map((row, i) =>
                                i === idx ? { ...row, costPkr: e.target.value } : row,
                              ),
                            )
                          }
                          className="col-span-1 rounded bg-stone-900 border border-stone-700 px-2 py-1.5 text-stone-100"
                        />
                      )}
                      <input
                        type="text"
                        required
                        disabled={!canManage}
                        placeholder="Retail PKR"
                        title="Retail Price (PKR)"
                        value={v.retailPkr}
                        onChange={(e) =>
                          setVariants((prev) =>
                            prev.map((row, i) =>
                              i === idx ? { ...row, retailPkr: e.target.value } : row,
                            ),
                          )
                        }
                        className={`${canViewCost ? 'col-span-2' : 'col-span-3'} rounded bg-stone-900 border border-stone-700 px-2 py-1.5 text-stone-100`}
                      />
                      <input
                        type="text"
                        required
                        disabled={!canManage}
                        placeholder="Wholesale"
                        title="Wholesale Price (PKR)"
                        value={v.wholesalePkr}
                        onChange={(e) =>
                          setVariants((prev) =>
                            prev.map((row, i) =>
                              i === idx ? { ...row, wholesalePkr: e.target.value } : row,
                            ),
                          )
                        }
                        className="col-span-1 rounded bg-stone-900 border border-stone-700 px-2 py-1.5 text-stone-100"
                      />
                      <input
                        type="number"
                        min={0}
                        disabled={!canManage}
                        title="Reorder Alert Level"
                        value={v.reorderLevel}
                        onChange={(e) =>
                          setVariants((prev) =>
                            prev.map((row, i) =>
                              i === idx
                                ? { ...row, reorderLevel: Math.max(0, Number(e.target.value) || 0) }
                                : row,
                            ),
                          )
                        }
                        className="col-span-1 rounded bg-stone-900 border border-stone-700 px-2 py-1.5 text-stone-100"
                      />
                      <input
                        type="number"
                        min={0}
                        disabled={!canManage || Boolean(v.id)}
                        title={
                          v.id
                            ? 'Existing variant stock is updated via Inventory → Stock Adjustment'
                            : `Opening stock at ${session.locationCode}`
                        }
                        value={v.openingStockQty}
                        onChange={(e) =>
                          setVariants((prev) =>
                            prev.map((row, i) =>
                              i === idx
                                ? { ...row, openingStockQty: Math.max(0, Number.parseInt(e.target.value, 10) || 0) }
                                : row,
                            ),
                          )
                        }
                        className="col-span-1 rounded bg-stone-900 border border-stone-700 px-2 py-1.5 text-stone-100 disabled:opacity-60"
                      />
                      <div className="col-span-1 flex items-center justify-end gap-1">
                        <input
                          type="checkbox"
                          disabled={!canManage}
                          title="SKU Active"
                          checked={v.isActive}
                          onChange={(e) =>
                            setVariants((prev) =>
                              prev.map((row, i) =>
                                i === idx ? { ...row, isActive: e.target.checked } : row,
                              ),
                            )
                          }
                        />
                        {canManage && !v.id && variants.length > 1 && (
                          <button
                            type="button"
                            onClick={() =>
                              setVariants((prev) => prev.filter((_, i) => i !== idx))
                            }
                            className="text-red-400 hover:text-red-300 p-1 cursor-pointer"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              </div>

              <div className="flex justify-end gap-2 pt-3 border-t border-stone-800">
                <button
                  type="button"
                  onClick={() => setProductModalOpen(false)}
                  className="rounded-lg border border-stone-700 px-4 py-2 text-xs font-semibold text-stone-300 hover:bg-stone-800 cursor-pointer"
                >
                  Close
                </button>
                {canManage && (
                  <button
                    type="submit"
                    disabled={savingProduct}
                    className="rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-5 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
                  >
                    {savingProduct ? 'Saving...' : 'Save Product'}
                  </button>
                )}
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Category Modal */}
      {catModalOpen && (
        <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
          <div className="w-full max-w-md bg-stone-900 border border-stone-700 rounded-xl p-6 shadow-2xl">
            <h3 className="text-base font-bold text-stone-100 mb-4">
              {editingCat ? `Edit Category (${editingCat.code})` : 'New Category'}
            </h3>
            <form onSubmit={handleSaveCategory} className="space-y-3">
              {!editingCat && (
                <div>
                  <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                    Code (2–6 chars)
                  </label>
                  <input
                    type="text"
                    required
                    maxLength={6}
                    value={catCode}
                    onChange={(e) => setCatCode(e.target.value.toUpperCase())}
                    className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm font-mono text-stone-100"
                  />
                </div>
              )}
              <div>
                <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                  Category Name
                </label>
                <input
                  type="text"
                  required
                  value={catName}
                  onChange={(e) => setCatName(e.target.value)}
                  className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                />
              </div>
              <div>
                <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                  Sort Order
                </label>
                <input
                  type="number"
                  min={0}
                  value={catOrder}
                  onChange={(e) => setCatOrder(Number(e.target.value) || 0)}
                  className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-sm text-stone-100"
                />
              </div>
              {editingCat && (
                <label className="flex items-center gap-2 text-xs text-stone-200 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={catActive}
                    onChange={(e) => setCatActive(e.target.checked)}
                  />
                  Category Active
                </label>
              )}
              <div className="flex justify-end gap-2 pt-3 border-t border-stone-800">
                <button
                  type="button"
                  onClick={() => setCatModalOpen(false)}
                  className="rounded-lg border border-stone-700 px-4 py-2 text-xs font-semibold text-stone-300 hover:bg-stone-800 cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  className="rounded-lg bg-amber-600 hover:bg-amber-500 px-4 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
                >
                  Save Category
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
      {/* Product Verification Modal */}
      {verifyTarget && (
        <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
          <div className="w-full max-w-md bg-stone-900 border border-stone-700 rounded-xl p-6 shadow-2xl space-y-4">
            <h3 className="text-base font-bold text-stone-100">
              Verify Industry Product — {verifyTarget.name}
            </h3>
            <p className="text-xs text-stone-400">
              Confirm whether this Industry product is verified for outlet <span className="text-stone-200 font-semibold">{session.locationCode}</span> or flag an issue.
            </p>
            <div className="flex gap-2">
              <button
                type="button"
                onClick={() => setVerifyStatus('VERIFIED')}
                className={`flex-1 rounded-lg border px-3 py-2 text-xs font-semibold cursor-pointer ${
                  verifyStatus === 'VERIFIED'
                    ? 'bg-emerald-600/20 border-emerald-500 text-emerald-300'
                    : 'border-stone-700 text-stone-300'
                }`}
              >
                Verified
              </button>
              <button
                type="button"
                onClick={() => setVerifyStatus('REJECTED')}
                className={`flex-1 rounded-lg border px-3 py-2 text-xs font-semibold cursor-pointer ${
                  verifyStatus === 'REJECTED'
                    ? 'bg-red-600/20 border-red-500 text-red-300'
                    : 'border-stone-700 text-stone-300'
                }`}
              >
                Not Verified / Flag
              </button>
            </div>
            <div>
              <label className="block text-xs font-semibold uppercase text-stone-400 mb-1">
                Comment {verifyStatus === 'REJECTED' ? '(Required)' : '(Optional)'}
              </label>
              <textarea
                rows={3}
                value={verifyComment}
                onChange={(e) => setVerifyComment(e.target.value)}
                placeholder="Notes on product quality, pricing, or availability..."
                className="w-full rounded-lg bg-stone-950 border border-stone-700 px-3 py-2 text-xs text-stone-100"
              />
            </div>
            <div className="flex justify-end gap-2 pt-2 border-t border-stone-800">
              <button
                type="button"
                onClick={() => setVerifyTarget(null)}
                className="rounded-lg border border-stone-700 px-4 py-2 text-xs font-semibold text-stone-300 hover:bg-stone-800 cursor-pointer"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={verifying}
                onClick={async () => {
                  setVerifying(true);
                  setError(null);
                  try {
                    await api.verifyProductForLocation(session.sessionToken, {
                      productId: verifyTarget.id,
                      status: verifyStatus,
                      comment: verifyComment,
                    });
                    setVerifyTarget(null);
                    await loadAll();
                  } catch (err) {
                    setError(err instanceof ApiError ? err.message : String(err));
                  } finally {
                    setVerifying(false);
                  }
                }}
                className="rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 px-4 py-2 text-xs font-semibold text-stone-950 cursor-pointer"
              >
                {verifying ? 'Saving...' : 'Save Verification'}
              </button>
              </div>
            </div>
          </div>
        )}

      {/* Delete Product Confirmation Modal */}
      {deleteTarget && (
        <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
          <div className="w-full max-w-md bg-stone-900 border border-stone-700 rounded-xl p-6 shadow-2xl space-y-4">
            <h3 className="text-base font-bold text-stone-100">
              Delete Product — {deleteTarget.name}
            </h3>
            <p className="text-xs text-stone-300">
              This will permanently remove <span className="font-semibold text-stone-100">{deleteTarget.name}</span> and its SKUs. Products that already have sales, stock movements, transfers, or production history cannot be deleted and should be marked Inactive instead.
            </p>
            <div className="flex justify-end gap-2 pt-2 border-t border-stone-800">
              <button
                type="button"
                onClick={() => setDeleteTarget(null)}
                className="rounded-lg border border-stone-700 px-4 py-2 text-xs font-semibold text-stone-300 hover:bg-stone-800 cursor-pointer"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={deleting}
                onClick={async () => {
                  setDeleting(true);
                  setError(null);
                  try {
                    await api.deleteProduct(session.sessionToken, deleteTarget.id);
                    setDeleteTarget(null);
                    await loadAll();
                  } catch (err) {
                    setError(err instanceof ApiError ? err.message : String(err));
                    setDeleteTarget(null);
                  } finally {
                    setDeleting(false);
                  }
                }}
                className="rounded-lg bg-red-600 hover:bg-red-500 disabled:opacity-50 px-4 py-2 text-xs font-semibold text-white cursor-pointer"
              >
                {deleting ? 'Deleting...' : 'Delete Permanently'}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
