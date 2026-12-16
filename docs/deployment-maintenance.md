# LeatherRobeInds POS — Deployment & Maintenance Guide

## 1. Central Server Setup (Dedicated PC)

### Prerequisites
- Windows 10/11 or Linux dedicated PC on the factory LAN / static IP.
- PostgreSQL 15+ installed and running.
- Node.js 22+ LTS installed.

### Database & API Setup
1. Create the PostgreSQL database and user:
   ```sql
   CREATE USER leatherrobe WITH PASSWORD 'USE_A_STRONG_PASSWORD';
   CREATE DATABASE leatherrobe_central OWNER leatherrobe;
   ```
2. Configure environment variables in `apps/server/.env` (copy from `apps/server/.env.example`):
   ```env
   PORT=4000
   HOST=0.0.0.0
   DATABASE_URL=postgres://leatherrobe:USE_A_STRONG_PASSWORD@localhost:5432/leatherrobe_central
   SYNC_SHARED_SECRET=GENERATE_32_CHAR_RANDOM_SECRET
   ```
3. Install dependencies, run migrations, build, and start:
   ```powershell
   cd apps/server
   npm install
   npm run migrate
   npm run build
   npm start
   ```
4. Verify health: `http://<SERVER_IP>:4000/health` returns `{"status":"ok"}`.
5. For remote outlet sync over the internet, place a TLS reverse proxy (Caddy or Nginx with HTTPS) in front of port `4000`.

## 2. Outlet & Factory Desktop Installation
1. Run `LeatherRobeInds POS_0.1.0_x64-setup.exe` on each Windows POS PC.
2. Complete the **Initial System Setup** wizard on first launch.
3. In **Settings → Receipt & Thermal Printer**, configure the branch name, address, phone, and thermal paper width (`80 mm` or `58 mm`).
4. In **Settings → Global System & Central Server**, set `Central Server URL` (e.g., `http://192.168.1.50:4000` or `https://sync.yourdomain.com`).
5. **Thermal Printer Setup**: Install the Windows printer driver for your USB/LAN thermal printer and set it as the default Windows printer (or select it in the Windows print dialog when clicking **Print Receipt**). Test a sample receipt before go-live.

## 3. Backups & Maintenance
- **Local SQLite Path**: `%APPDATA%\com.leatherrobeinds.pos\leatherrobe_pos.db`
- **Encrypted Daily Backup**: Use **Backup & Restore → Create Encrypted Backup** daily and copy `.lrbackup` files to an external USB drive or cloud folder. Store the passphrase securely offline.
- **Central PostgreSQL Backup**: Schedule daily `pg_dump -Fc leatherrobe_central > backup_$(date +%F).dump` on the dedicated server PC.
- **Adding New Outlets / Warehouses**: Open **Locations → Add Location** in the desktop app; no database migration or code change is required.
