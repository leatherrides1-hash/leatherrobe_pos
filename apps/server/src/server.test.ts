import { describe, expect, it } from 'vitest';
import { buildServer } from './app.js';
import { InMemorySyncStore } from './syncStore.js';

describe('Central Sync Server', () => {
  it('handles idempotent retries without duplicating sales and detects version conflicts', async () => {
    const app = buildServer({
      store: new InMemorySyncStore(),
      syncSharedSecret: 'test-secret-123',
    });

    const unauth = await app.inject({
      method: 'POST',
      url: '/api/sync/push',
      payload: { deviceId: 'dev-1', events: [] },
    });
    expect(unauth.statusCode).toBe(401);

    const saleEvent = {
      eventId: 'sale-1:INSERT',
      locationId: 'out-1',
      entityType: 'sale',
      entityId: 'sale-1',
      operation: 'INSERT' as const,
      payload: { invoiceNo: 'INV-OUT1-000001', totalPaisa: 250_000 },
    };

    const push1 = await app.inject({
      method: 'POST',
      url: '/api/sync/push',
      headers: { 'x-sync-secret': 'test-secret-123' },
      payload: { deviceId: 'dev-1', events: [saleEvent] },
    });
    expect(push1.statusCode).toBe(200);
    expect(push1.json().ackedEventIds).toEqual(['sale-1:INSERT']);

    // Retry the exact same batch -> must NOT duplicate
    const push2 = await app.inject({
      method: 'POST',
      url: '/api/sync/push',
      headers: { 'x-sync-secret': 'test-secret-123' },
      payload: { deviceId: 'dev-1', events: [saleEvent] },
    });
    expect(push2.statusCode).toBe(200);

    const summary = await app.inject({
      method: 'GET',
      url: '/api/reports/consolidated',
      headers: { 'x-sync-secret': 'test-secret-123' },
    });
    expect(summary.json().totalSalesPaisa).toBe(250_000);
    expect(summary.json().syncedEventCount).toBe(1);

    // Master update conflict detection
    await app.inject({
      method: 'POST',
      url: '/api/sync/push',
      headers: { 'x-sync-secret': 'test-secret-123' },
      payload: {
        deviceId: 'dev-1',
        events: [
          {
            eventId: 'prod-1:v2',
            locationId: 'fac-1',
            entityType: 'product',
            entityId: 'prod-1',
            operation: 'UPDATE',
            payload: { version: 2, name: 'Updated Jacket' },
          },
        ],
      },
    });

    const stalePush = await app.inject({
      method: 'POST',
      url: '/api/sync/push',
      headers: { 'x-sync-secret': 'test-secret-123' },
      payload: {
        deviceId: 'dev-2',
        events: [
          {
            eventId: 'prod-1:stale',
            locationId: 'out-1',
            entityType: 'product',
            entityId: 'prod-1',
            operation: 'UPDATE',
            payload: { version: 2, name: 'Conflicting Offline Edit' },
          },
        ],
      },
    });
    expect(stalePush.json().conflicts).toHaveLength(1);

    const pull = await app.inject({
      method: 'GET',
      url: '/api/sync/pull?since=0&limit=50',
      headers: { 'x-sync-secret': 'test-secret-123' },
    });
    expect(pull.json().events).toHaveLength(3);
  });

  it('aggregates live multi-outlet stock availability on the hub', async () => {
    const app = buildServer({
      store: new InMemorySyncStore(),
      syncSharedSecret: 'test-secret-123',
    });

    await app.inject({
      method: 'POST',
      url: '/api/sync/push',
      headers: { 'x-sync-secret': 'test-secret-123' },
      payload: {
        deviceId: 'dev-hub',
        events: [
          {
            eventId: 'loc-fac:v1:INSERT',
            locationId: 'fac-1',
            entityType: 'location',
            entityId: 'fac-1',
            operation: 'INSERT',
            payload: { code: 'FAC-01', name: 'Main Industry', locationType: 'FACTORY', isActive: true, version: 1 },
          },
          {
            eventId: 'loc-out1:v1:INSERT',
            locationId: 'out-1',
            entityType: 'location',
            entityId: 'out-1',
            operation: 'INSERT',
            payload: { code: 'OUT-01', name: 'Outlet 1', locationType: 'OUTLET', isActive: true, version: 1 },
          },
          {
            eventId: 'prod-jkt:v1:INSERT',
            locationId: 'fac-1',
            entityType: 'product',
            entityId: 'prod-jkt',
            operation: 'INSERT',
            payload: { categoryId: 'cat-1', name: 'Biker Jacket', isActive: true, version: 1 },
          },
          {
            eventId: 'var-jkt-m:v1:INSERT',
            locationId: 'fac-1',
            entityType: 'product_variant',
            entityId: 'var-jkt-m',
            operation: 'INSERT',
            payload: { productId: 'prod-jkt', sku: 'JKT-001-M-BLK', size: 'M', colour: 'Black', isActive: true, version: 1 },
          },
          {
            eventId: 'mov-1:INSERT',
            locationId: 'fac-1',
            entityType: 'stock_movement',
            entityId: 'mov-1',
            operation: 'INSERT',
            payload: { variantId: 'var-jkt-m', bucket: 'ON_HAND', movementType: 'PRODUCTION_IN', qtyDelta: 7 },
          },
        ],
      },
    });

    const hubRes = await app.inject({
      method: 'GET',
      url: '/api/hub/stock-availability?currentLocationId=out-1&onlyOutOfStockHere=true',
      headers: { 'x-sync-secret': 'test-secret-123' },
    });
    expect(hubRes.statusCode).toBe(200);
    const rows = hubRes.json();
    expect(rows).toHaveLength(1);
    expect(rows[0].sku).toBe('JKT-001-M-BLK');
    expect(rows[0].currentLocationOnHand).toBe(0);
    expect(rows[0].totalNetworkOnHand).toBe(7);
  });
});
