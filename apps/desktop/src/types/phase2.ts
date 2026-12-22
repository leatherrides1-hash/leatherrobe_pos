export interface CategoryDto {
  id: string;
  code: string;
  name: string;
  sortOrder: number;
  isActive: boolean;
  productCount: number;
}

export interface VariantDto {
  id: string;
  productId: string;
  sku: string;
  size: string;
  colour: string;
  costPricePaisa: number | null;
  retailPricePaisa: number;
  wholesalePricePaisa: number;
  reorderLevel: number;
  isActive: boolean;
  totalOnHand: number;
  hasMovements: boolean;
}

export interface ProductDto {
  id: string;
  categoryId: string;
  categoryCode: string;
  categoryName: string;
  name: string;
  description: string;
  material: string;
  isActive: boolean;
  originLocationId: string | null;
  originLocationCode: string | null;
  originLocationType: string | null;
  createdAt: string;
  updatedAt: string;
  version: number;
  variants: VariantDto[];
}

export interface ProductListItemDto {
  id: string;
  name: string;
  categoryId: string;
  categoryName: string;
  material: string;
  isActive: boolean;
  variantCount: number;
  activeVariantCount: number;
  minRetailPaisa: number | null;
  maxRetailPaisa: number | null;
  totalOnHand: number;
  originLocationId: string | null;
  originLocationCode: string | null;
  originLocationType: string | null;
  verificationStatus: 'PENDING' | 'VERIFIED' | 'REJECTED' | null;
  verificationComment: string;
  updatedAt: string;
}

export interface ProductListPage {
  items: ProductListItemDto[];
  total: number;
}

export interface VariantSearchResultDto {
  variantId: string;
  productId: string;
  sku: string;
  productName: string;
  categoryName: string;
  size: string;
  colour: string;
  retailPricePaisa: number;
  wholesalePricePaisa: number;
  costPricePaisa: number | null;
  onHandQty: number;
  reorderLevel: number;
  isActive: boolean;
}

export interface StockLevelDto {
  locationId: string;
  locationCode: string;
  locationName: string;
  locationType: string;
  variantId: string;
  sku: string;
  productId: string;
  productName: string;
  categoryName: string;
  size: string;
  colour: string;
  onHandQty: number;
  inTransitQty: number;
  reorderLevel: number;
  isLowStock: boolean;
  retailPricePaisa: number;
  costPricePaisa: number | null;
  stockValuePaisa: number | null;
}

export interface StockLevelPage {
  items: StockLevelDto[];
  total: number;
  totalOnHand: number;
  totalInTransit: number;
  totalValuePaisa: number | null;
}

export interface MovementDto {
  id: string;
  createdAt: string;
  locationId: string;
  locationCode: string;
  locationName: string;
  variantId: string;
  sku: string;
  productName: string;
  size: string;
  colour: string;
  bucket: string;
  movementType: string;
  qtyDelta: number;
  unitCostPaisa: number | null;
  referenceType: string;
  referenceId: string;
  referenceNo: string;
  notes: string;
  createdByName: string;
}

export interface MovementPage {
  items: MovementDto[];
  total: number;
}

export interface AdjustmentResultDto {
  id: string;
  adjustmentNo: string;
  locationId: string;
  reasonCode: string;
  itemCount: number;
  createdAt: string;
}

export interface LedgerMismatchDto {
  locationId: string;
  variantId: string;
  sku: string;
  balanceOnHand: number;
  ledgerOnHand: number;
  balanceInTransit: number;
  ledgerInTransit: number;
}

export interface LedgerVerificationDto {
  checkedAt: string;
  movementCount: number;
  balanceRows: number;
  mismatches: LedgerMismatchDto[];
}

export interface TransferSummaryDto {
  id: string;
  transferNo: string;
  fromLocationId: string;
  fromLocationCode: string;
  fromLocationName: string;
  toLocationId: string;
  toLocationCode: string;
  toLocationName: string;
  status: 'DRAFT' | 'APPROVED' | 'DISPATCHED' | 'RECEIVED' | 'CANCELLED';
  notes: string;
  deliveryComment: string;
  itemCount: number;
  totalRequested: number;
  totalDispatched: number;
  totalReceived: number;
  createdByName: string;
  createdAt: string;
  dispatchedAt: string | null;
  receivedAt: string | null;
}

export interface TransferItemDto {
  id: string;
  variantId: string;
  sku: string;
  productName: string;
  size: string;
  colour: string;
  requestedQty: number;
  dispatchedQty: number;
  receivedQty: number;
  unitCostPaisa: number | null;
  discrepancyNote: string;
  sourceOnHand: number;
}

export interface TransferEventDto {
  id: string;
  eventType: string;
  actorName: string;
  locationCode: string;
  notes: string;
  createdAt: string;
}

export interface TransferDetailDto {
  summary: TransferSummaryDto;
  createdBy: string;
  approvedByName: string | null;
  approvedAt: string | null;
  dispatchedByName: string | null;
  receivedByName: string | null;
  cancelledByName: string | null;
  cancelledAt: string | null;
  cancelReason: string | null;
  items: TransferItemDto[];
  events: TransferEventDto[];
}

export interface TransferPage {
  items: TransferSummaryDto[];
  total: number;
}

export interface BranchStockCellDto {
  locationId: string;
  locationCode: string;
  locationName: string;
  locationType: string;
  onHandQty: number;
  inTransitQty: number;
}

export interface CrossBranchSkuDto {
  variantId: string;
  sku: string;
  productName: string;
  categoryName: string;
  size: string;
  colour: string;
  currentLocationOnHand: number;
  totalNetworkOnHand: number;
  locations: BranchStockCellDto[];
}

export interface HubStockResponseDto {
  source: 'HUB_POSTGRES' | 'LOCAL_OFFLINE';
  items: CrossBranchSkuDto[];
}
