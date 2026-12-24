import '../env.js';
import fs from 'node:fs/promises';
import path from 'node:path';
import { Pool } from 'pg';

async function main() {
  const url = process.env.DATABASE_URL;
  if (!url) {
    throw new Error('DATABASE_URL environment variable is required');
  }
  const pool = new Pool({ connectionString: url });
  try {
    const sqlPath = path.resolve(process.cwd(), 'migrations', '001_central_schema.sql');
    const sql = await fs.readFile(sqlPath, 'utf8');
    await pool.query(sql);
    await pool.query(
      `INSERT INTO schema_migrations (version) VALUES ('001_central_schema') ON CONFLICT DO NOTHING`,
    );
    console.log('Central PostgreSQL migrations applied successfully.');
  } finally {
    await pool.end();
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
