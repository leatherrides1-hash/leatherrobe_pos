import crypto from 'node:crypto';
import type { Pool } from 'pg';

export interface SyncEventInput {
  eventId: string;
  locationId: string;
  entityType: string;
  entityId: string;
  operation: 'INSERT' | 'UPDATE';
  payload: Record<string, unknown>;
}

export interface SyncConflictDto {
  id: string;
  entityType: string;
  entityId: string;
  deviceId: string;
  localPayload: Record<string, unknown>;
  serverPayload: Record<string, unknown>;
  status: 'OPEN' | 'RESOLVED_SERVER' | 'RESOLVED_CLIENT';
  createdAt: string;
}

export interface PushResult {
  ackedEventIds: string[];
  conflicts: SyncConflictDto[];
  serverSeq: number;
}

export interface PullEventDto {
  eventId: string;
  serverSeq: number;
  deviceId: string;
  locationId: string;
  entityType: string;
  entityId: string;
  operation: string;
  payload: Record<string, unknown>;
  receivedAt: string;
}

export interface ConsolidatedSummary {
  totalSalesPaisa: number;
  totalReturnsPaisa: number;
  totalExpensesPaisa: number;
  syncedEventCount: number;
  openConflictsCount: number;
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

export interface HubStockQuery {
  search?: string;
  currentLocationId?: string;
  onlyOutOfStockHere?: boolean;
  limit?: number;
}

export interface SyncStore {
  pushEvents(deviceId: string, events: SyncEventInput[]): Promise<PushResult>;
  pullEvents(sinceSeq: number, limit: number): Promise<{ events: PullEventDto[]; latestSeq: number }>;
  getConsolidatedSummary(): Promise<ConsolidatedSummary>;
  getHubStockAvailability(query: HubStockQuery): Promise<CrossBranchSkuDto[]>;
}

const MUTABLE_MASTER_TYPES = new Set([
  'product',
  'product_variant',
  'category',
  'location',
  'customer',
  'employee',
  'user',
  'role',
  'stock_transfer',
]);

export class PgSyncStore implements SyncStore {
  constructor(private readonly pool: Pool) {}

  async pushEvents(deviceId: string, events: SyncEventInput[]): Promise<PushResult> {
    const client = await this.pool.connect();
    const ackedEventIds: string[] = [];
    const conflicts: SyncConflictDto[] = [];
    let latestSeq = 0;

    try {
      await client.query('BEGIN');
      for (const ev of events) {
        const ins = await client.query<{ server_seq: string }>(
          `INSERT INTO processed_sync_events (event_id, device_id, location_id, entity_type, entity_id, operation, payload_json)
           VALUES ($1, $2, $3, $4, $5, $6, $7::jsonb)
           ON CONFLICT (event_id) DO NOTHING
           RETURNING server_seq`,
          [ev.eventId, deviceId, ev.locationId, ev.entityType, ev.entityId, ev.operation, JSON.stringify(ev.payload)],
        );

        ackedEventIds.push(ev.eventId);

        if (ins.rowCount === 0) {
          // Idempotent retry: already processed earlier
          continue;
        }
        latestSeq = Math.max(latestSeq, Number(ins.rows[0].server_seq));

        if (ev.entityType === 'sale') {
          await client.query(
            `INSERT INTO central_sales (id, invoice_no, location_id, cashier_user_id, total_paisa, total_cost_paisa, sold_at, payload_json)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8::jsonb)
             ON CONFLICT (id) DO NOTHING`,
            [
              ev.entityId,
              String(ev.payload.invoiceNo ?? ''),
              ev.locationId,
              String(ev.payload.cashierUserId ?? ''),
              Number(ev.payload.totalPaisa ?? 0),
              Number(ev.payload.totalCostPaisa ?? 0),
              String(ev.payload.soldAt ?? new Date().toISOString()),
              JSON.stringify(ev.payload),
            ],
          );
        } else if (ev.entityType === 'sales_return') {
          await client.query(
            `INSERT INTO central_sales_returns (id, return_no, original_sale_id, location_id, refund_total_paisa, returned_at, payload_json)
             VALUES ($1, $2, $3, $4, $5, $6, $7::jsonb)
             ON CONFLICT (id) DO NOTHING`,
            [
              ev.entityId,
              String(ev.payload.returnNo ?? ''),
              String(ev.payload.originalSaleId ?? ''),
              ev.locationId,
              Number(ev.payload.refundTotalPaisa ?? 0),
              String(ev.payload.returnedAt ?? new Date().toISOString()),
              JSON.stringify(ev.payload),
            ],
          );
        } else if (ev.entityType === 'stock_movement') {
          await client.query(
            `INSERT INTO central_stock_movements (id, location_id, variant_id, movement_type, qty_delta, created_at, payload_json)
             VALUES ($1, $2, $3, $4, $5, $6, $7::jsonb)
             ON CONFLICT (id) DO NOTHING`,
            [
              ev.entityId,
              ev.locationId,
              String(ev.payload.variantId ?? ''),
              String(ev.payload.movementType ?? ''),
              Number(ev.payload.qtyDelta ?? 0),
              String(ev.payload.createdAt ?? new Date().toISOString()),
              JSON.stringify(ev.payload),
            ],
          );
        } else if (ev.entityType === 'expense') {
          await client.query(
            `INSERT INTO central_expenses (id, expense_no, location_id, payment_method, amount_paisa, expense_date, payload_json)
             VALUES ($1, $2, $3, $4, $5, $6, $7::jsonb)
             ON CONFLICT (id) DO NOTHING`,
            [
              ev.entityId,
              String(ev.payload.expenseNo ?? ''),
              ev.locationId,
              String(ev.payload.paymentMethod ?? ''),
              Number(ev.payload.amountPaisa ?? 0),
              String(ev.payload.expenseDate ?? ''),
              JSON.stringify(ev.payload),
            ],
          );
        } else if (ev.entityType === 'audit_log') {
          await client.query(
            `INSERT INTO central_audit_logs (id, location_id, device_id, action, entity_type, entity_id, created_at, payload_json)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8::jsonb)
             ON CONFLICT (id) DO NOTHING`,
            [
              ev.entityId,
              ev.locationId,
              deviceId,
              String(ev.payload.action ?? ''),
              String(ev.payload.entityType ?? ''),
              String(ev.payload.entityId ?? ''),
              String(ev.payload.createdAt ?? new Date().toISOString()),
              JSON.stringify(ev.payload),
            ],
          );
        } else if (MUTABLE_MASTER_TYPES.has(ev.entityType)) {
          const incomingVersion = Number(ev.payload.version ?? 1);
          const existing = await client.query<{ version: string; payload_json: Record<string, unknown> }>(
            `SELECT version, payload_json FROM central_master_entities WHERE entity_type = $1 AND entity_id = $2`,
            [ev.entityType, ev.entityId],
          );
          if (existing.rowCount && Number(existing.rows[0].version) >= incomingVersion && ev.operation === 'UPDATE') {
            const conflictId = crypto.randomUUID();
            const createdAt = new Date().toISOString();
            await client.query(
              `INSERT INTO sync_conflicts (id, entity_type, entity_id, device_id, local_payload_json, server_payload_json, status)
               VALUES ($1, $2, $3, $4, $5::jsonb, $6::jsonb, 'OPEN')`,
              [
                conflictId,
                ev.entityType,
                ev.entityId,
                deviceId,
                JSON.stringify(ev.payload),
                JSON.stringify(existing.rows[0].payload_json),
              ],
            );
            conflicts.push({
              id: conflictId,
              entityType: ev.entityType,
              entityId: ev.entityId,
              deviceId,
              localPayload: ev.payload,
              serverPayload: existing.rows[0].payload_json,
              status: 'OPEN',
              createdAt,
            });
          } else {
            await client.query(
              `INSERT INTO central_master_entities (entity_type, entity_id, version, payload_json, updated_at)
               VALUES ($1, $2, $3, $4::jsonb, NOW())
               ON CONFLICT (entity_type, entity_id)
               DO UPDATE SET version = EXCLUDED.version, payload_json = EXCLUDED.payload_json, updated_at = NOW()`,
              [ev.entityType, ev.entityId, incomingVersion, JSON.stringify(ev.payload)],
            );
            if (ev.entityType === 'location') {
              await client.query(
                `INSERT INTO locations (id, code, name, location_type, invoice_prefix, is_active, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $6, NOW())
                 ON CONFLICT (id)
                 DO UPDATE SET name = EXCLUDED.name, is_active = EXCLUDED.is_active, updated_at = NOW()`,
                [
                  ev.entityId,
                  String(ev.payload.code ?? ev.entityId),
                  String(ev.payload.name ?? ''),
                  String(ev.payload.locationType ?? 'OUTLET'),
                  String(ev.payload.invoicePrefix ?? ev.entityId.slice(0, 6)),
                  ev.payload.isActive !== false,
                ],
              );
            }
          }
        }
      }
      if (latestSeq === 0) {
        const seqRes = await client.query<{ max_seq: string | null }>(
          `SELECT MAX(server_seq) AS max_seq FROM processed_sync_events`,
        );
        latestSeq = Number(seqRes.rows[0]?.max_seq ?? 0);
      }
      await client.query('COMMIT');
      return { ackedEventIds, conflicts, serverSeq: latestSeq };
    } catch (err) {
      await client.query('ROLLBACK');
      throw err;
    } finally {
      client.release();
    }
  }

  async pullEvents(sinceSeq: number, limit: number): Promise<{ events: PullEventDto[]; latestSeq: number }> {
    const res = await this.pool.query<{
      event_id: string;
      server_seq: string;
      device_id: string;
      location_id: string;
      entity_type: string;
      entity_id: string;
      operation: string;
      payload_json: Record<string, unknown>;
      received_at: Date;
    }>(
      `SELECT event_id, server_seq, device_id, location_id, entity_type, entity_id, operation, payload_json, received_at
       FROM processed_sync_events
       WHERE server_seq > $1
       ORDER BY server_seq ASC
       LIMIT $2`,
      [sinceSeq, limit],
    );

    const events: PullEventDto[] = res.rows.map((r) => ({
      eventId: r.event_id,
      serverSeq: Number(r.server_seq),
      deviceId: r.device_id,
      locationId: r.location_id,
      entityType: r.entity_type,
      entityId: r.entity_id,
      operation: r.operation,
      payload: r.payload_json,
      receivedAt: r.received_at.toISOString(),
    }));
    const latestSeq = events.length > 0 ? events[events.length - 1].serverSeq : sinceSeq;
    return { events, latestSeq };
  }

  async getConsolidatedSummary(): Promise<ConsolidatedSummary> {
    const res = await this.pool.query<{
      sales: string;
      returns: string;
      expenses: string;
      events: string;
      conflicts: string;
    }>(`
      SELECT
        (SELECT COALESCE(SUM(total_paisa), 0) FROM central_sales) AS sales,
        (SELECT COALESCE(SUM(refund_total_paisa), 0) FROM central_sales_returns) AS returns,
        (SELECT COALESCE(SUM(amount_paisa), 0) FROM central_expenses) AS expenses,
        (SELECT COUNT(*) FROM processed_sync_events) AS events,
        (SELECT COUNT(*) FROM sync_conflicts WHERE status = 'OPEN') AS conflicts
    `);
    const row = res.rows[0];
    return {
      totalSalesPaisa: Number(row.sales),
      totalReturnsPaisa: Number(row.returns),
      totalExpensesPaisa: Number(row.expenses),
      syncedEventCount: Number(row.events),
      openConflictsCount: Number(row.conflicts),
    };
  }

  async getHubStockAvailability(query: HubStockQuery): Promise<CrossBranchSkuDto[]> {
    const limit = Math.min(200, Math.max(1, query.limit ?? 100));
    const search = (query.search ?? '').trim().toLowerCase();

    const [locRes, varRes, balRes] = await Promise.all([
      this.pool.query<{
        id: string;
        code: string;
        name: string;
        location_type: string;
      }>(
        `SELECT id, code, name, location_type
         FROM locations
         WHERE is_active = TRUE
         ORDER BY CASE location_type WHEN 'FACTORY' THEN 1 WHEN 'WAREHOUSE' THEN 2 ELSE 3 END, code`,
      ),
      this.pool.query<{
        variant_id: string;
        sku: string;
        size: string;
        colour: string;
        product_name: string;
        category_name: string;
      }>(
        `SELECT
           v.entity_id AS variant_id,
           COALESCE(v.payload_json->>'sku', v.entity_id) AS sku,
           COALESCE(v.payload_json->>'size', '') AS size,
           COALESCE(v.payload_json->>'colour', '') AS colour,
           COALESCE(p.payload_json->>'name', v.entity_id) AS product_name,
           COALESCE(c.payload_json->>'name', '') AS category_name
         FROM central_master_entities v
         LEFT JOIN central_master_entities p
           ON p.entity_type = 'product' AND p.entity_id = v.payload_json->>'productId'
         LEFT JOIN central_master_entities c
           ON c.entity_type = 'category' AND c.entity_id = p.payload_json->>'categoryId'
         WHERE v.entity_type = 'product_variant'
           AND COALESCE((v.payload_json->>'isActive')::boolean, TRUE) = TRUE
           AND COALESCE((p.payload_json->>'isActive')::boolean, TRUE) = TRUE
           AND ($1 = '' OR LOWER(
             COALESCE(v.payload_json->>'sku', '') || ' ' ||
             COALESCE(p.payload_json->>'name', '') || ' ' ||
             COALESCE(c.payload_json->>'name', '') || ' ' ||
             COALESCE(v.payload_json->>'size', '') || ' ' ||
             COALESCE(v.payload_json->>'colour', '')
           ) LIKE '%' || $1 || '%')
         ORDER BY product_name, sku
         LIMIT $2`,
        [search, limit],
      ),
      this.pool.query<{
        variant_id: string;
        location_id: string;
        bucket: string;
        qty: string;
      }>(
        `SELECT
           variant_id,
           location_id,
           COALESCE(payload_json->>'bucket', 'ON_HAND') AS bucket,
           COALESCE(SUM(qty_delta), 0) AS qty
         FROM central_stock_movements
         GROUP BY variant_id, location_id, COALESCE(payload_json->>'bucket', 'ON_HAND')`,
      ),
    ]);

    const balanceMap = new Map<string, { onHand: number; inTransit: number }>();
    for (const b of balRes.rows) {
      const k = `${b.variant_id}:${b.location_id}`;
      const entry = balanceMap.get(k) ?? { onHand: 0, inTransit: 0 };
      if (b.bucket === 'IN_TRANSIT') {
        entry.inTransit += Number(b.qty);
      } else {
        entry.onHand += Number(b.qty);
      }
      balanceMap.set(k, entry);
    }

    const out: CrossBranchSkuDto[] = [];
    for (const v of varRes.rows) {
      const cells: BranchStockCellDto[] = locRes.rows.map((l) => {
        const b = balanceMap.get(`${v.variant_id}:${l.id}`) ?? { onHand: 0, inTransit: 0 };
        return {
          locationId: l.id,
          locationCode: l.code,
          locationName: l.name,
          locationType: l.location_type,
          onHandQty: b.onHand,
          inTransitQty: b.inTransit,
        };
      });
      const currentLocationOnHand = query.currentLocationId
        ? (cells.find((c) => c.locationId === query.currentLocationId)?.onHandQty ?? 0)
        : 0;
      if (query.onlyOutOfStockHere && query.currentLocationId && currentLocationOnHand > 0) {
        continue;
      }
      const totalNetworkOnHand = cells.reduce((sum, c) => sum + c.onHandQty, 0);
      out.push({
        variantId: v.variant_id,
        sku: v.sku,
        productName: v.product_name,
        categoryName: v.category_name,
        size: v.size,
        colour: v.colour,
        currentLocationOnHand,
        totalNetworkOnHand,
        locations: cells,
      });
    }
    return out;
  }
}

export class InMemorySyncStore implements SyncStore {
  private seq = 0;
  private readonly processed = new Map<string, PullEventDto>();
  private readonly sales = new Map<string, number>();
  private readonly returns = new Map<string, number>();
  private readonly expenses = new Map<string, number>();
  private readonly master = new Map<string, { version: number; payload: Record<string, unknown> }>();
  private readonly stockMovements: {
    locationId: string;
    variantId: string;
    bucket: string;
    qtyDelta: number;
  }[] = [];
  private readonly conflicts: SyncConflictDto[] = [];

  async pushEvents(deviceId: string, events: SyncEventInput[]): Promise<PushResult> {
    const ackedEventIds: string[] = [];
    const newConflicts: SyncConflictDto[] = [];

    for (const ev of events) {
      ackedEventIds.push(ev.eventId);
      if (this.processed.has(ev.eventId)) {
        continue;
      }
      this.seq += 1;
      this.processed.set(ev.eventId, {
        eventId: ev.eventId,
        serverSeq: this.seq,
        deviceId,
        locationId: ev.locationId,
        entityType: ev.entityType,
        entityId: ev.entityId,
        operation: ev.operation,
        payload: ev.payload,
        receivedAt: new Date().toISOString(),
      });

      if (ev.entityType === 'sale') {
        this.sales.set(ev.entityId, Number(ev.payload.totalPaisa ?? 0));
      } else if (ev.entityType === 'sales_return') {
        this.returns.set(ev.entityId, Number(ev.payload.refundTotalPaisa ?? 0));
      } else if (ev.entityType === 'expense') {
        this.expenses.set(ev.entityId, Number(ev.payload.amountPaisa ?? 0));
      } else if (ev.entityType === 'stock_movement') {
        this.stockMovements.push({
          locationId: ev.locationId,
          variantId: String(ev.payload.variantId ?? ''),
          bucket: String(ev.payload.bucket ?? 'ON_HAND'),
          qtyDelta: Number(ev.payload.qtyDelta ?? 0),
        });
      } else if (MUTABLE_MASTER_TYPES.has(ev.entityType)) {
        const key = `${ev.entityType}:${ev.entityId}`;
        const incomingVersion = Number(ev.payload.version ?? 1);
        const existing = this.master.get(key);
        if (existing && existing.version >= incomingVersion && ev.operation === 'UPDATE') {
          const conflict: SyncConflictDto = {
            id: crypto.randomUUID(),
            entityType: ev.entityType,
            entityId: ev.entityId,
            deviceId,
            localPayload: ev.payload,
            serverPayload: existing.payload,
            status: 'OPEN',
            createdAt: new Date().toISOString(),
          };
          this.conflicts.push(conflict);
          newConflicts.push(conflict);
        } else {
          this.master.set(key, { version: incomingVersion, payload: ev.payload });
        }
      }
    }

    return { ackedEventIds, conflicts: newConflicts, serverSeq: this.seq };
  }

  async pullEvents(sinceSeq: number, limit: number): Promise<{ events: PullEventDto[]; latestSeq: number }> {
    const events = Array.from(this.processed.values())
      .filter((e) => e.serverSeq > sinceSeq)
      .sort((a, b) => a.serverSeq - b.serverSeq)
      .slice(0, limit);
    const latestSeq = events.length > 0 ? events[events.length - 1].serverSeq : sinceSeq;
    return { events, latestSeq };
  }

  async getConsolidatedSummary(): Promise<ConsolidatedSummary> {
    const sum = (m: Map<string, number>) => Array.from(m.values()).reduce((a, b) => a + b, 0);
    return {
      totalSalesPaisa: sum(this.sales),
      totalReturnsPaisa: sum(this.returns),
      totalExpensesPaisa: sum(this.expenses),
      syncedEventCount: this.processed.size,
      openConflictsCount: this.conflicts.filter((c) => c.status === 'OPEN').length,
    };
  }

  async getHubStockAvailability(query: HubStockQuery): Promise<CrossBranchSkuDto[]> {
    const limit = Math.min(200, Math.max(1, query.limit ?? 100));
    const search = (query.search ?? '').trim().toLowerCase();

    const locs = Array.from(this.master.entries())
      .filter(([k]) => k.startsWith('location:'))
      .map(([k, v]) => ({
        id: k.slice('location:'.length),
        code: String(v.payload.code ?? ''),
        name: String(v.payload.name ?? ''),
        locationType: String(v.payload.locationType ?? 'OUTLET'),
        isActive: v.payload.isActive !== false,
      }))
      .filter((l) => l.isActive);

    const variants = Array.from(this.master.entries())
      .filter(([k]) => k.startsWith('product_variant:'))
      .map(([k, v]) => {
        const variantId = k.slice('product_variant:'.length);
        const prod = this.master.get(`product:${String(v.payload.productId ?? '')}`);
        const cat = prod
          ? this.master.get(`category:${String(prod.payload.categoryId ?? '')}`)
          : undefined;
        return {
          variantId,
          sku: String(v.payload.sku ?? variantId),
          size: String(v.payload.size ?? ''),
          colour: String(v.payload.colour ?? ''),
          productName: String(prod?.payload.name ?? variantId),
          categoryName: String(cat?.payload.name ?? ''),
        };
      })
      .filter((v) => {
        if (!search) return true;
        return `${v.sku} ${v.productName} ${v.categoryName} ${v.size} ${v.colour}`
          .toLowerCase()
          .includes(search);
      })
      .slice(0, limit);

    const out: CrossBranchSkuDto[] = [];
    for (const v of variants) {
      const cells: BranchStockCellDto[] = locs.map((l) => {
        let onHand = 0;
        let inTransit = 0;
        for (const m of this.stockMovements) {
          if (m.variantId === v.variantId && m.locationId === l.id) {
            if (m.bucket === 'IN_TRANSIT') inTransit += m.qtyDelta;
            else onHand += m.qtyDelta;
          }
        }
        return {
          locationId: l.id,
          locationCode: l.code,
          locationName: l.name,
          locationType: l.locationType,
          onHandQty: onHand,
          inTransitQty: inTransit,
        };
      });
      const currentLocationOnHand = query.currentLocationId
        ? (cells.find((c) => c.locationId === query.currentLocationId)?.onHandQty ?? 0)
        : 0;
      if (query.onlyOutOfStockHere && query.currentLocationId && currentLocationOnHand > 0) {
        continue;
      }
      out.push({
        variantId: v.variantId,
        sku: v.sku,
        productName: v.productName,
        categoryName: v.categoryName,
        size: v.size,
        colour: v.colour,
        currentLocationOnHand,
        totalNetworkOnHand: cells.reduce((s, c) => s + c.onHandQty, 0),
        locations: cells,
      });
    }
    return out;
  }
}
