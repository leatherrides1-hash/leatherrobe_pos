import cors from '@fastify/cors';
import Fastify from 'fastify';
import { z } from 'zod';
import type { SyncStore } from './syncStore.js';

const syncEventSchema = z.object({
  eventId: z.string().min(4),
  locationId: z.string().min(1),
  entityType: z.string().min(1),
  entityId: z.string().min(1),
  operation: z.enum(['INSERT', 'UPDATE']),
  payload: z.record(z.unknown()),
});

const pushBodySchema = z.object({
  deviceId: z.string().min(1),
  events: z.array(syncEventSchema).max(500),
});

export interface ServerConfig {
  store: SyncStore;
  syncSharedSecret?: string;
  corsOrigin?: string;
}

export function buildServer(config: ServerConfig) {
  const app = Fastify({ logger: false });

  app.register(cors, {
    origin: config.corsOrigin ?? true,
  });

  app.get('/health', async () => ({
    status: 'ok',
    service: 'leatherrobe-central-server',
    timestamp: new Date().toISOString(),
  }));

  app.addHook('onRequest', async (request, reply) => {
    if (request.url === '/health') return;
    if (config.syncSharedSecret) {
      const provided = request.headers['x-sync-secret'];
      if (provided !== config.syncSharedSecret) {
        return reply.code(401).send({ error: 'Unauthorized device sync secret' });
      }
    }
  });

  app.post('/api/sync/push', async (request, reply) => {
    const parsed = pushBodySchema.safeParse(request.body);
    if (!parsed.success) {
      return reply.code(400).send({ error: 'Invalid sync payload', details: parsed.error.flatten() });
    }
    const result = await config.store.pushEvents(parsed.data.deviceId, parsed.data.events);
    return reply.send(result);
  });

  app.get('/api/sync/pull', async (request) => {
    const query = request.query as { since?: string; limit?: string };
    const since = Math.max(0, Number.parseInt(query.since ?? '0', 10) || 0);
    const limit = Math.min(500, Math.max(1, Number.parseInt(query.limit ?? '100', 10) || 100));
    return config.store.pullEvents(since, limit);
  });

  app.get('/api/reports/consolidated', async () => {
    return config.store.getConsolidatedSummary();
  });

  app.get('/api/hub/stock-availability', async (request) => {
    const query = request.query as {
      search?: string;
      currentLocationId?: string;
      onlyOutOfStockHere?: string;
      limit?: string;
    };
    return config.store.getHubStockAvailability({
      search: query.search,
      currentLocationId: query.currentLocationId,
      onlyOutOfStockHere: query.onlyOutOfStockHere === 'true',
      limit: Number.parseInt(query.limit ?? '100', 10) || 100,
    });
  });

  return app;
}
