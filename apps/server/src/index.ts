import './env.js';
import { Pool } from 'pg';
import { buildServer } from './app.js';
import { PgSyncStore } from './syncStore.js';

const port = Number.parseInt(process.env.PORT ?? '4000', 10);
const host = process.env.HOST ?? '0.0.0.0';
const databaseUrl = process.env.DATABASE_URL;

if (!databaseUrl) {
  console.error('DATABASE_URL environment variable is required to start the central server.');
  process.exit(1);
}

const pool = new Pool({ connectionString: databaseUrl });
const store = new PgSyncStore(pool);

const app = buildServer({
  store,
  syncSharedSecret: process.env.SYNC_SHARED_SECRET,
  corsOrigin: process.env.CORS_ORIGIN,
});

app.listen({ port, host }).then(() => {
  console.log(`LeatherRobeInds Central Server listening on http://${host}:${port}`);
});
