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
});
