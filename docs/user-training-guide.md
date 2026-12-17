# LeatherRobeInds POS & Retail Management — Complete User Training Guide

Welcome to **LeatherRobeInds POS**, the offline-first Windows desktop application built for LeatherRobeInds manufacturing (Factory/Industry), Warehouses, and Retail Outlets in Pakistan.

---

## Table of Contents

1. [System Basics & Golden Rules](#1-system-basics--golden-rules)
2. [Installation, First-Time Setup & Sign-In](#2-installation-first-time-setup--sign-in)
3. [Locations, Users, Roles & Audit Logs (Admin)](#3-locations-users-roles--audit-logs-admin)
4. [Products, Categories & Multi-Outlet Verification](#4-products-categories--multi-outlet-verification)
5. [Factory Production (In-House Manufacturing)](#5-factory-production-in-house-manufacturing)
6. [Inventory, Stock Adjustments & Cross-Branch Availability](#6-inventory-stock-adjustments--cross-branch-availability)
7. [Stock Transfers & Delivery Verification](#7-stock-transfers--delivery-verification)
8. [Cashier POS Register & Daily Shift Workflow](#8-cashier-pos-register--daily-shift-workflow)
9. [Returns, Exchanges & Invoice Lookup](#9-returns-exchanges--invoice-lookup)
10. [Customers, Employees, Expenses & Bank/Digital Ledger](#10-customers-employees-expenses--bankdigital-ledger)
11. [Admin Dashboard, Reports & Receipt Settings](#11-admin-dashboard-reports--receipt-settings)
12. [Encrypted Backups & Offline Synchronization](#12-encrypted-backups--offline-synchronization)
13. [Daily Checklists by Role](#13-daily-checklists-by-role)
14. [Troubleshooting & Best Practices](#14-troubleshooting--best-practices)

---

## 1. System Basics & Golden Rules

- **Offline-First Operation**: All POS billing, stock tracking, production entries, expenses, and cash shifts work 100% without internet. Transactions are saved locally in SQLite and automatically queued for synchronization when internet is available.
- **No Barcodes or Scanners**: Products are identified by **SKU** and found by fast keyboard search (product name, SKU, category, size, colour, or material).
- **Currency (PKR)**: All money is stored in whole paisa internally and displayed in **PKR** so totals and splits never suffer from rounding errors.
- **No Silent Deletions**: Completed sales, stock movements, and audit logs cannot be deleted or overwritten. Mistakes are corrected only through **Returns & Exchanges** or **Stock Adjustments** with full audit history.
- **Location-Scoped Work**: Every action is tagged with the **Active Location** you chose at sign-in (for example, `FAC-01` for Industry/Factory or `OUT-01` for Outlet 1).

---

## 2. Installation, First-Time Setup & Sign-In

### 2.1 Installing on Windows
1. Double-click `LeatherRobeInds-POS-0.1.0-x64-setup.exe`.
2. Follow the Windows installer prompts to install the application.
3. Launch **LeatherRobeInds POS** from the Desktop shortcut or Windows Start Menu.

### 2.2 Initial System Setup (First Launch Only)
On a fresh installation, the **Initial System Setup** screen appears automatically:
1. Confirm or customize your initial **Factory (`FAC-01`)** and **Retail Outlet (`OUT-01`)** names.
2. Create the **Owner / Admin** account:
   - **Username** (e.g., `admin`)
   - **Full Name**
   - **Password** (minimum 8 characters; keep it private)
   - **Manager Override PIN** (optional 4–6 digit numeric PIN used to quickly authorize discounts, returns, or transfer shortages at the counter)
3. Click **Complete Setup**.

### 2.3 Daily Sign-In
1. Select your **Active Location** from the dropdown (`FAC-01`, `OUT-01`, etc.).
   - *Important*: Always sign in to the location where you are physically working. Dispatching a transfer requires signing in at the **source** location; receiving a transfer or ringing up POS sales requires signing in at the **destination/outlet** location.
2. Enter your **Username** and **Password**.
3. Click **Sign In Offline**.

### 2.4 Changing Your Password & Manager Override Approvals
- Use the password option in the top bar / account menu to update your own password at any time.
- When a cashier or staff member performs a restricted action (such as a discount above their role limit, a stock adjustment, a return/exchange, or receiving a transfer with a shortage), a **Manager Approval** modal pops up. A manager enters their **Username** and **Password or Override PIN** to approve that single action. Every approval is permanently recorded in **Audit Logs**.

---

## 3. Locations, Users, Roles & Audit Logs (Admin)

### 3.1 Locations (`Locations`)
1. Open **Locations** from the sidebar.
2. Click **New Location** to add another **Warehouse (`WAREHOUSE`)** or **Retail Outlet (`OUTLET`)** at any time—no database redesign is required.
3. Fill in:
   - **Code** (e.g., `OUT-02`, `WH-01`) — immutable after creation.
   - **Name** (e.g., `Gulberg Outlet`).
   - **Type** (`FACTORY`, `WAREHOUSE`, or `OUTLET`). Every new `OUTLET` is automatically linked to the main Industry (`FACTORY`) as its parent warehouse.
   - **Invoice Prefix** (e.g., `O2`) — used to keep branch invoice numbers unique.
   - **Address & Phone**.
4. Existing locations can be edited for name, address, phone, or active status.

### 3.2 Users & Access (`Users & Access`)
1. Open **Users & Access**.
2. Click **New User** to create accounts for cashiers, outlet managers, factory managers, or accountants.
3. Assign:
   - **Role**
   - **Default Location** and **Allowed Locations** (which branches the user may sign in to)
   - **Password** and optional **Manager Override PIN**
4. Use **Edit** to reset a user's password/PIN, change allowed locations, or deactivate a user who leaves.

### 3.3 Roles & RBAC (`Roles & RBAC`)
1. Open **Roles & RBAC**.
2. Select a role to view or update its **Max Discount Limit** and **Permission Checkboxes** (for example, `catalog.view_cost`, `catalog.manage`, `pos.sell`, `transfers.approve`, `reports.view`, `backup.manage`).
3. Permissions are enforced in the backend database layer—not just by hiding buttons.

### 3.4 Audit Logs (`Audit Logs`)
1. Open **Audit Logs** to review an immutable timeline of logins, product edits, stock adjustments, transfer approvals/dispatches/receipts, POS checkouts, returns, backups, and manager overrides.
2. Filter by **Location**, **Action**, **Entity Type**, or **Search** text.

---

## 4. Products, Categories & Multi-Outlet Verification

### 4.1 Categories (`Products & SKUs`)
LeatherRobeInds comes with 7 standard leather categories:
- `Leather Jackets`
- `Leather Bags`
- `Leather Wallets`
- `Leather Belts`
- `Leather Shoes`
- `Leather Accessories`
- `Other Products`

Authorized managers can add or edit categories using **New Category** or the **Edit** icon next to a selected category.

### 4.2 Creating a Product & SKU Variants
1. Open **Products & SKUs** and click **New Product**.
2. Select the **Category**, enter the **Product Name**, **Material** (e.g., `Full-Grain Cowhide`, `Sheep Nappa`), and **Description**.
3. Under **Variants (SKUs)**, add one row per Size/Colour combination:
   - **SKU**: Must be unique across the entire system. Click the **Sparkle** icon to auto-suggest a category-based SKU (e.g., `JKT-0001-M-BLK`).
   - **Size** & **Colour**: e.g., `M` / `Black`, `L` / `Brown`.
   - **Cost PKR** *(visible/editable only to users with `catalog.view_cost`)*
   - **Retail PKR** & **Wholesale PKR**
   - **Reorder Level**: Minimum stock threshold for low-stock alerts.
4. Click **Add Variant** to add more sizes/colours, then click **Save Product**.

### 4.3 Industry Main Entry vs. Outlet Verification & Own Products
LeatherRobeInds supports both centralized Industry product entry and outlet-specific products:
- **Industry (`FACTORY`) Products**:
  - When the Industry creates a product, it is automatically tagged with the Industry as its origin (`FAC-01`) and queued as **`PENDING`** verification for every Outlet.
  - **At an Outlet**: Open **Products & SKUs** and click the **Industry Pending Verification** filter tab.
  - Click **Verify** on any pending Industry product:
    - Choose **Verified** (and add an optional note) if the product is confirmed for your outlet.
    - Choose **Not Verified / Flag** and enter a required comment if something is wrong (e.g., wrong price, damaged sample, not carried at this branch).
  - Switch to **Verified Industry Products** to view all approved Industry items.
- **Outlet-Owned Products**:
  - Any Outlet can also click **New Product** to add products specific to that outlet.
  - Use the **Own Branch (`<CODE>`)** filter tab to view products created by your current branch.

---

## 5. Factory Production (In-House Manufacturing)

Because LeatherRobeInds manufactures its own leather goods in-house, new finished stock enters the system through **Factory Production** (not supplier purchase orders).

1. Sign in at **Factory (`FAC-01`)** (or any location with production permission).
2. Open **Factory Production**.
3. Optionally select the **Worker / Artisan** who produced the batch.
4. Search and add the produced **SKU(s)** and enter the **Quantity Produced** for each variant.
5. Add batch notes (e.g., *"Batch #14 stitched & quality checked"*).
6. Click **Add Production to Factory Stock**.
   - Factory `on_hand_qty` increases immediately and an immutable `PRODUCTION_IN` movement is written to the stock ledger.

---

## 6. Inventory, Stock Adjustments & Cross-Branch Availability

Open **Inventory & Stock** from the sidebar. There are four sub-tabs:

### 6.1 Stock Levels
- Filter by **Location** (or **All Locations**), search by SKU/product/size/colour, or toggle **Low-stock alerts only** and **Include zero stock**.
- View summary cards for **Total On-Hand Units**, **In-Transit Units**, and **Stock Cost Valuation (PKR)** (for authorized users).

### 6.2 Cross-Branch Stock (Industry & Outlet Stock Lookup)
1. Click the **Cross-Branch Stock** tab.
2. **For Industry Managers**: Uncheck **Only out-of-stock at `<branch>`** to inspect live stock levels for every SKU across the Factory, Warehouses, and all Outlets side by side.
3. **For Outlet Managers (Out-of-Stock Lookup)**: Keep **Only out-of-stock at `<branch>`** checked. Any SKU with `0` stock at your outlet appears with a badge for every other location (`FAC-01`, `WH-01`, `OUT-02`, etc.) showing exactly how many units are on-hand or in-transit elsewhere so you can request a transfer or direct the customer.

### 6.3 Stock Adjustment (`Stock Adjustment (<CODE>)`)
Use this for opening stock counts, physical count variances, damage, shrinkage/loss, display samples, or found stock:
1. Select the **Reason Code** and enter clear **Notes**.
2. Search and add SKU lines with positive (`+`) or negative (`-`) quantity changes.
3. Click **Submit Adjustment** (requires **Manager Approval** if your role does not include `auth.manager_approve`).

### 6.4 Movement Ledger
- Inspect the complete, uneditable history of every stock change (`PRODUCTION_IN`, `TRANSFER_OUT`, `TRANSFER_IN`, `SALE_OUT`, `RETURN_IN`, `ADJUSTMENT_IN`, `ADJUSTMENT_OUT`, `TRANSFER_SHORTAGE`).
- Authorized users can click **Verify Ledger Integrity** to confirm cached balances match the movement ledger with zero mismatches.

---

## 7. Stock Transfers & Delivery Verification

Use **Stock Transfers** to move finished goods from Industry (`FAC-01`) or a Warehouse to an Outlet, or between branches. Every transfer follows four controlled stages: **Draft → Approved → Dispatched → Received**.

### 7.1 Creating, Approving & Dispatching (Sender Branch)
1. Sign in at the **source location** (e.g., `FAC-01`).
2. Open **Stock Transfers** and click **New Transfer**.
3. Choose **From Location** (`FAC-01`) and **To Location** (`OUT-01`), add notes, search/add SKUs with quantities, and click **Create Draft**.
4. Open the draft transfer and click **Approve Transfer**.
5. Click **Dispatch Transfer**, confirm the dispatched quantities, and submit.
   - Stock immediately leaves the sender's `On-Hand` balance and enters the destination outlet's `In-Transit` balance.

### 7.2 Receiving & Verifying Deliveries (Outlet Manager)
1. Sign in at the **destination Outlet** (e.g., `OUT-01`).
2. Open **Stock Transfers** and click **Incoming to `<branch>`** to filter deliveries heading to your outlet.
3. Open a **DISPATCHED** transfer.
4. For each delivered SKU, verify availability in the physical parcel:
   - Click **Available** to confirm all dispatched units arrived (`receivedQty = dispatchedQty`).
   - Click **Not Avail** if the product is missing/unavailable in the delivery (sets `receivedQty = 0` and pre-fills a discrepancy note), or type the exact partial quantity received.
   - If any item is short or unavailable, enter a clear explanation in the line's **Discrepancy Note**.
5. Enter an overall **Delivery verification comment** in the comment box (for example, *"Jacket SKU-001 was not in carton; carton seal intact"*).
6. Click **Confirm Receipt** (if there is a shortage/unavailable item and you are not a manager, a **Manager Approval** prompt will appear).
   - Received units move into the outlet's **On-Hand** stock; any shortage is recorded cleanly in `In-Transit` clearance and audit logs, and the **Delivery Comment** remains visible on the transfer record.

---

## 8. Cashier POS Register & Daily Shift Workflow

### 8.1 Opening a Cash Shift (Start of Day)
1. Sign in at your **Outlet** (`OUT-01`).
2. Open **POS Register** (or **Cash & Shifts**).
3. If no shift is open, enter the **Opening Cash Float (PKR)** in the drawer and click **Open Cash Shift**.

### 8.2 Ringing Up a Sale (Keyboard-First)
1. **Find Products**: Type a SKU, product name, category, size, or colour in the search bar. Use `Up` / `Down` arrow keys and press `Enter` to add to the cart.
2. **Adjust Cart**:
   - Change **Qty** or remove items.
   - Switch between **Retail** and **Wholesale** pricing if applicable.
   - Add an optional **Line Discount** or **Invoice Discount** in PKR. If the discount exceeds your role's limit, click **Complete Sale** and have a Manager enter their approval credentials.
3. **Select Customer (Optional)**: Search an existing customer by name/phone or click **Quick Add Customer** for walk-ins who want a named invoice.
4. **Payment & Split Payments**:
   - Choose a payment method: **Cash**, **Debit/Credit Card**, **JazzCash**, **Easypaisa**, or **Bank Transfer**.
   - Click **Add Split** to split a single invoice across multiple methods (for example, PKR 5,000 Cash + PKR 7,500 JazzCash).
   - For non-cash payments, enter the **Reference / Slip #** (optional or as required by store policy).
   - For Cash, enter **Cash Tendered** to see automatic **Change Due**.
5. **Complete & Print**:
   - Click **Complete Sale**. The sale, all payment lines, and `SALE_OUT` stock movements are saved together in one atomic database transaction.
   - In the **Thermal Receipt Preview** (80mm or 58mm), click **Print Receipt** to send to your Windows thermal printer.

### 8.3 Cash Drawer Movements & Closing the Shift (End of Day)
1. Open **Cash & Shifts**.
2. During the day, use **Add Drawer Movement** to record mid-shift **Cash In** (e.g., extra change added) or **Cash Out** (e.g., petty cash payout) with a reason.
3. At closing time:
   - Count the physical cash in the drawer.
   - Enter the **Counted Cash (PKR)** and optional closing notes.
   - Click **Close Shift**. The system calculates **Expected Cash** (`Opening Float + Cash Sales - Cash Refunds + Cash In - Cash Out`) and records any **Over / Short Variance**.

---

## 9. Returns, Exchanges & Invoice Lookup

### 9.1 Processing a Return or Exchange (`Returns & Exchanges`)
1. Open **Returns & Exchanges**.
2. Enter the original **Invoice #** (e.g., `O1-INV-000042`) and click **Find Sale**.
3. Select the item(s) and **Return Quantity** (cannot exceed the remaining returnable quantity).
4. Choose whether to **Restock to Inventory** (checked for salable items; unchecked for damaged goods).
5. Choose **RETURN** (refund) or **EXCHANGE** (with replacement note/reference) and select the **Refund Method** (`Cash`, `Bank Transfer`, etc.).
6. Enter the **Reason**, obtain **Manager Approval** if required, and click **Complete Return**.

### 9.2 Viewing & Reprinting Past Invoices (`Sales & Invoices`)
1. Open **Sales & Invoices**.
2. Search by Invoice #, customer name/phone, or date range.
3. Click any sale to inspect payment splits and click **Print Receipt** to reprint a duplicate receipt.

---

## 10. Customers, Employees, Expenses & Bank/Digital Ledger

- **Customers (`Customers`)**: Add or edit **Retail** and **Wholesale** customers, view total spend, and inspect purchase & return history.
- **Employees (`Employees`)**: Maintain records for factory artisans, outlet cashiers, and managers (role/designation, branch, phone, CNIC/notes, active status).
- **Expenses (`Expenses`)**: Create expense categories (e.g., *Electricity, Packaging, Tea/Hospitality, Courier*) and record daily branch expenses in PKR.
- **Bank & Digital (`Bank & Digital`)**: Register your business **Bank**, **JazzCash**, and **Easypaisa** accounts and review the digital payment ledger from POS sales and expenses.

---

## 11. Admin Dashboard, Reports & Receipt Settings

### 11.1 Admin Dashboard (`Admin Dashboard`)
View real-time KPIs: today's sales, month-to-date sales, gross profit estimate, expenses, low-stock alerts, active cash shifts, and pending transfers across locations.

### 11.2 Reports (`Reports`)
Select a date range and optional location filter to run, print, or **Export CSV** for:
- **Period Sales** (Daily / Monthly)
- **Branch-Wise Sales**
- **Product-Wise Sales**
- **Cashier-Wise Sales**
- **Gross Profit** (Revenue − Cost − Expenses)
- **Expenses by Category**
- **Payment Reconciliation** (Cash, Card, JazzCash, Easypaisa, Bank Transfer)
- **Stock Valuation**
- **Returns & Refunds**
- **Transfer History**
- **Stock Movements**

### 11.3 Receipt Settings (`Receipt Settings`)
Configure your **Business Name**, **Tagline**, **Address**, **Phone**, **Footer Message** (e.g., *"Exchange within 7 days with original receipt"*), and thermal paper width (**80mm** or **58mm**).

---

## 12. Encrypted Backups & Offline Synchronization

### 12.1 Encrypted Backups (`Backup & Restore`)
1. Open **Backup & Restore**.
2. Enter a strong **Backup Passphrase** (keep this passphrase safe—it cannot be recovered if lost).
3. Click **Create Encrypted Backup** to save a `.lrbackup` file locally (and copy it to a USB drive or external storage regularly).
4. To restore on a replacement PC or recover after hardware failure, select the `.lrbackup` file, enter the passphrase, and click **Restore Backup** (requires admin authorization).

### 12.2 Offline Synchronization (`Offline Sync`)
1. Open **Offline Sync** to check:
   - **Sync Server URL** and connection status
   - **Pending Outbox Events** waiting to upload
   - **Last Sync Timestamp**
   - **Sync Conflicts** (if any)
2. When internet is connected, click **Sync Now** (or let automatic sync run).
3. Synchronization is **idempotent**: retrying a failed sync will never create duplicate invoices, payments, or stock movements.
4. If a conflict appears (for example, the same record edited offline on two terminals), inspect both versions in the **Conflicts** panel and choose the winning resolution.

---

## 13. Daily Checklists by Role

### Cashier (Outlet)
1. Sign in to your Outlet (`OUT-01` / `OUT-02`).
2. **Open Cash Shift** with opening float.
3. Ring up sales using SKU/name search, apply approved discounts only, record split payment references, and print thermal receipts.
4. At closing, count physical cash, enter counted amount, and **Close Cash Shift**.
5. Run **Sync Now** if internet is available.

### Outlet Manager
1. Check **Products & SKUs → Industry Pending Verification** and verify or flag new Industry products with comments.
2. Check **Stock Transfers → Incoming to `<branch>`** and verify all arriving deliveries (mark **Available** / **Not Avail** and add a **Delivery verification comment** if anything is missing).
3. Check **Inventory & Stock → Cross-Branch Stock** (with **Only out-of-stock at `<branch>`**) whenever a customer asks for an out-of-stock SKU to see which warehouse or other outlet has it.
4. Authorize any cashier discount overrides, returns/exchanges, and review end-of-day **Payment Reconciliation** and **Cash Shifts**.

### Industry / Warehouse Manager
1. Sign in at `FAC-01` (or `WH-01`).
2. Record daily artisan output in **Factory Production**.
3. Enter new main catalog products in **Products & SKUs** (automatically sent to outlets as `PENDING` verification).
4. Monitor stock across all outlets via **Inventory & Stock → Cross-Branch Stock**.
5. Create, approve, and dispatch stock transfers to outlets in **Stock Transfers**.

### Owner / Admin
1. Review **Admin Dashboard** and **Reports** (Gross Profit, Branch Sales, Payment Reconciliation).
2. Audit **Audit Logs** and **Offline Sync** status.
3. Create an **Encrypted Backup** (`.lrbackup`) at least daily or weekly and store a copy off-machine.

---

## 14. Troubleshooting & Best Practices

- **"Cannot dispatch/receive transfer from this location"**: Check the top bar to see which location you are signed into. Sign out and sign in to the matching source (for Dispatch) or destination (for Receive) location.
- **No printer output**: Verify your Windows default thermal printer is powered on, loaded with 80mm/58mm paper, and selected in the Windows print dialog when clicking **Print Receipt**. Match the paper width in **Receipt Settings**.
- **Unexpected PC shutdown / power cut**: Reopen **LeatherRobeInds POS** and sign in. SQLite WAL mode protects completed transactions from corruption; check **Cash & Shifts** and **Sales & Invoices** to confirm the last sale was saved before re-ringing.
- **Never share passwords or Manager PINs**: Each staff member should have their own user account so every sale, adjustment, and approval is accurately traced in **Audit Logs**.
