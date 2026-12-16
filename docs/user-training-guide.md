# LeatherRobeInds POS — User Training Guide

## 1. First-Time Setup & Sign In
1. Launch **LeatherRobeInds POS** from the Windows Start Menu or Desktop shortcut.
2. On first launch, complete the **Initial System Setup** wizard:
   - Confirm your Factory (`FAC-01`) and Retail Outlet (`OUT-01`) names.
   - Create your Owner/Admin username, strong password (minimum 8 characters), and an optional 4–6 digit Manager Override PIN.
3. On subsequent launches, select your **Active Location** (`FAC-01` or `OUT-01`), enter your username and password, and click **Sign In Offline**.

## 2. Managing Products & SKUs (Factory / Admin)
1. Open **Products & SKUs**.
2. Choose one of the 7 leather categories (`Leather Jackets`, `Leather Bags`, `Leather Wallets`, `Leather Belts`, `Leather Shoes`, `Leather Accessories`, `Other Products`).
3. Click **New Product**, enter the product name and leather material, and add SKU variants (Size, Colour, Cost PKR, Retail PKR, Wholesale PKR, Reorder Alert Level). Use the sparkle button to auto-suggest a category SKU.

## 3. Recording Factory Production & Transfers
1. Sign in at **Factory (`FAC-01`)**.
2. Open **Factory Production**, select the artisan/worker (optional), search produced SKUs, enter quantities made, and click **Add Production to Factory Stock**.
3. To send stock to the outlet, open **Stock Transfers → New Transfer** (`FAC-01` → `OUT-01`), add SKUs, and **Create Draft**.
4. **Approve** the transfer, then **Dispatch** from `FAC-01` (stock moves to *In Transit* for the outlet).
5. Sign in at **Outlet (`OUT-01`)**, open the transfer, and click **Confirm Receipt**. If fewer units arrive than dispatched, enter a discrepancy note (manager approval required if non-manager).

## 4. Cashier Daily POS Workflow (Works Offline)
1. **Open Shift**: Open **POS Register** (or **Cash & Shifts**), enter your opening cash float in PKR, and click **Open Cash Shift**.
2. **Ring Up a Sale**:
   - Search products by SKU, name, category, size, or colour using the keyboard (`Up`/`Down` arrows + `Enter`).
   - Adjust quantities, optional line/invoice discount, or select/quick-add a customer.
   - If a discount exceeds your role limit, a Manager enters their username + PIN/password to approve.
   - Select payment method(s): **Cash**, **Debit/Credit Card**, **JazzCash**, **Easypaisa**, or **Bank Transfer**. Click **Add Split** to split a single invoice across multiple methods. For non-cash methods, enter the transaction reference #.
   - Click **Complete Sale**, then click **Print Receipt** on the 80mm/58mm thermal preview.
3. **Returns & Exchanges**: Open **Returns & Exchanges**, enter the Invoice #, choose quantities to return and whether to restock, select **RETURN** or **EXCHANGE**, enter the reason, and authorize with Manager Approval.
4. **Close Shift**: At end of day, open **Cash & Shifts**, count the physical cash in the drawer, enter the counted PKR amount, and click **Close Shift**.

## 5. Reports, Encrypted Backups & Offline Sync
- **Admin Dashboard & Reports**: View live KPIs and export CSV / print any of the 10+ reports (Daily/Monthly Sales, Branch/Product/Cashier Sales, Gross Profit, Expenses, Payment Reconciliation, Stock Valuation, Stock Movement, Transfers, Returns).
- **Backup & Restore**: Open **Backup & Restore** to create an encrypted `.lrbackup` snapshot protected by your passphrase.
- **Offline Sync**: Open **Offline Sync** to inspect queued outbox events, resolve any conflicts, or click **Sync Now** when connected to the central server.
