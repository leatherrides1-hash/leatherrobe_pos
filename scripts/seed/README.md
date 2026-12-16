# Removable Sample Data

Sample data is kept strictly separate from application source code and database migrations.

## How to Load / Remove Sample Data

Use the standalone SQL script [`sample_data.sql`](./sample_data.sql) against a test SQLite database, or delete the database file to return to a clean production state.

- **Windows SQLite DB path**: `%APPDATA%\com.leatherrobeinds.pos\leatherrobe_pos.db`
- **To reset to clean state**: Close LeatherRobeInds POS and delete `leatherrobe_pos.db` (plus `-wal` and `-shm` files). On next launch, the Initial Setup Wizard starts cleanly with zero sample products or transactions.
