//! Categories, products, and SKU variants. Products are found by SKU / search only (no barcodes).

use std::collections::HashSet;

use rusqlite::{params, params_from_iter, types::Value, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::audit::{record_audit, AuditEntry};
use crate::auth::require_permission;
use crate::error::{AppError, AppResult};
use crate::ids::{new_id, utc_now_iso};
use crate::services::common::{
    check_money, escape_like, has_perm, like_terms, page_bounds, require_text, to_json, MAX_QTY,
    VARIANT_SEARCH_PARAMS, VARIANT_SEARCH_SQL,
};
use crate::services::inventory_service::{apply_movement, movement_types, MovementInput, StockBucket};

// ---------------------------------------------------------------------------------------------
// Categories
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CategoryDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub sort_order: i64,
    pub is_active: bool,
    pub product_count: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveCategoryInput {
    pub category_id: Option<String>,
    pub code: Option<String>,
    pub name: String,
    pub sort_order: i64,
    pub is_active: bool,
}

const CATEGORY_SELECT: &str = "SELECT c.id, c.code, c.name, c.sort_order, c.is_active,
        (SELECT COUNT(*) FROM products p WHERE p.category_id = c.id)
     FROM categories c";

fn map_category(r: &rusqlite::Row<'_>) -> rusqlite::Result<CategoryDto> {
    Ok(CategoryDto {
        id: r.get(0)?,
        code: r.get(1)?,
        name: r.get(2)?,
        sort_order: r.get(3)?,
        is_active: r.get::<_, i64>(4)? == 1,
        product_count: r.get(5)?,
    })
}

pub fn list_categories(
    conn: &Connection,
    session_token: &str,
    include_inactive: bool,
) -> AppResult<Vec<CategoryDto>> {
    require_permission(conn, session_token, "catalog.view")?;
    let sql = format!(
        "{CATEGORY_SELECT} WHERE (?1 = 1 OR c.is_active = 1) ORDER BY c.sort_order, c.name"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![include_inactive as i64], map_category)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn fetch_category(conn: &Connection, category_id: &str) -> AppResult<CategoryDto> {
    let sql = format!("{CATEGORY_SELECT} WHERE c.id = ?1");
    conn.query_row(&sql, params![category_id], map_category)
        .optional()?
        .ok_or_else(|| AppError::NotFound("Category not found".into()))
}

pub fn save_category(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: SaveCategoryInput,
) -> AppResult<CategoryDto> {
    let ctx = require_permission(conn, session_token, "catalog.manage")?;
    let name = require_text("Category name", &input.name, 2, 60)?;
    if !(0..=10_000).contains(&input.sort_order) {
        return Err(AppError::Validation("Sort order must be between 0 and 10000".into()));
    }

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let now = utc_now_iso();

    let name_taken: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM categories WHERE name = ?1 COLLATE NOCASE AND id <> ?2)",
        params![name, input.category_id.as_deref().unwrap_or("")],
        |r| r.get(0),
    )?;
    if name_taken {
        return Err(AppError::Conflict(format!("Category '{name}' already exists")));
    }

    let (category_id, action, before) = match input.category_id.as_deref() {
        None => {
            let code = input.code.as_deref().unwrap_or("").trim().to_uppercase();
            if !(2..=6).contains(&code.len())
                || !code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            {
                return Err(AppError::Validation(
                    "Category code must be 2 to 6 letters or digits (e.g. JKT)".into(),
                ));
            }
            let code_taken: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM categories WHERE code = ?1 COLLATE NOCASE)",
                params![code],
                |r| r.get(0),
            )?;
            if code_taken {
                return Err(AppError::Conflict(format!("Category code '{code}' already exists")));
            }
            let id = new_id();
            tx.execute(
                "INSERT INTO categories (id, code, name, sort_order, is_active, created_at, updated_at, version)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, 1)",
                params![id, code, name, input.sort_order, input.is_active as i64, now],
            )?;
            (id, "CATEGORY_CREATED", None)
        }
        Some(cid) => {
            let before = fetch_category(&tx, cid)?;
            tx.execute(
                "UPDATE categories SET name = ?1, sort_order = ?2, is_active = ?3, updated_at = ?4, version = version + 1
                 WHERE id = ?5",
                params![name, input.sort_order, input.is_active as i64, now, cid],
            )?;
            (cid.to_string(), "CATEGORY_UPDATED", Some(to_json(&before)?))
        }
    };

    let after = fetch_category(&tx, &category_id)?;
    let after_json = to_json(&after)?;
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action,
            entity_type: "category",
            entity_id: &category_id,
            before: before.as_ref(),
            after: Some(&after_json),
        },
    )?;
    tx.commit()?;
    Ok(after)
}

// ---------------------------------------------------------------------------------------------
// Products & variants
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VariantDto {
    pub id: String,
    pub product_id: String,
    pub sku: String,
    pub size: String,
    pub colour: String,
    /// `None` when the user lacks `catalog.view_cost`.
    pub cost_price_paisa: Option<i64>,
    pub retail_price_paisa: i64,
    pub wholesale_price_paisa: i64,
    pub reorder_level: i64,
    pub is_active: bool,
    pub total_on_hand: i64,
    pub has_movements: bool,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProductDto {
    pub id: String,
    pub category_id: String,
    pub category_code: String,
    pub category_name: String,
    pub name: String,
    pub description: String,
    pub material: String,
    pub is_active: bool,
    pub origin_location_id: Option<String>,
    pub origin_location_code: Option<String>,
    pub origin_location_type: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub version: i64,
    pub variants: Vec<VariantDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductListItemDto {
    pub id: String,
    pub name: String,
    pub category_id: String,
    pub category_name: String,
    pub material: String,
    pub is_active: bool,
    pub variant_count: i64,
    pub active_variant_count: i64,
    pub min_retail_paisa: Option<i64>,
    pub max_retail_paisa: Option<i64>,
    pub total_on_hand: i64,
    pub origin_location_id: Option<String>,
    pub origin_location_code: Option<String>,
    pub origin_location_type: Option<String>,
    pub verification_status: Option<String>,
    pub verification_comment: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductListPage {
    pub items: Vec<ProductListItemDto>,
    pub total: i64,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProductListFilter {
    pub search: Option<String>,
    pub category_id: Option<String>,
    pub scope: Option<String>,
    pub include_inactive: Option<bool>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyProductInput {
    pub product_id: String,
    pub status: String,
    pub comment: String,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VariantInput {
    pub id: Option<String>,
    pub sku: String,
    pub size: String,
    pub colour: String,
    pub cost_price_paisa: Option<i64>,
    pub retail_price_paisa: i64,
    pub wholesale_price_paisa: i64,
    pub reorder_level: i64,
    #[serde(default)]
    pub opening_stock_qty: Option<i64>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveProductInput {
    pub product_id: Option<String>,
    pub category_id: String,
    pub name: String,
    pub description: String,
    pub material: String,
    pub is_active: bool,
    pub variants: Vec<VariantInput>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariantSearchInput {
    pub query: String,
    pub location_id: Option<String>,
    pub include_inactive: Option<bool>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VariantSearchResultDto {
    pub variant_id: String,
    pub product_id: String,
    pub sku: String,
    pub product_name: String,
    pub category_name: String,
    pub size: String,
    pub colour: String,
    pub retail_price_paisa: i64,
    pub wholesale_price_paisa: i64,
    pub cost_price_paisa: Option<i64>,
    pub on_hand_qty: i64,
    pub reorder_level: i64,
    pub is_active: bool,
}

struct NormalizedVariant {
    id: Option<String>,
    sku: String,
    size: String,
    colour: String,
    cost: Option<i64>,
    retail: i64,
    wholesale: i64,
    reorder: i64,
    opening_qty: i64,
    is_active: bool,
}

/// Normalises and validates a SKU: trimmed, upper-case, 2–40 chars of A–Z, 0–9, - _ . /
pub fn validate_sku(raw: &str) -> AppResult<String> {
    let sku = raw.trim().to_uppercase();
    if !(2..=40).contains(&sku.len()) {
        return Err(AppError::Validation(format!(
            "SKU '{sku}' must be 2 to 40 characters"
        )));
    }
    if !sku
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.' | '/'))
    {
        return Err(AppError::Validation(format!(
            "SKU '{sku}' may only contain letters, digits, and - _ . /"
        )));
    }
    Ok(sku)
}

pub(crate) fn fetch_product(conn: &Connection, product_id: &str, show_cost: bool) -> AppResult<ProductDto> {
    let header = conn
        .query_row(
            "SELECT p.id, p.category_id, c.code, c.name, p.name, p.description, p.material,
                    p.is_active, p.origin_location_id, ol.code, ol.location_type,
                    p.created_at, p.updated_at, p.version
             FROM products p
             JOIN categories c ON c.id = p.category_id
             LEFT JOIN locations ol ON ol.id = p.origin_location_id
             WHERE p.id = ?1",
            params![product_id],
            |r| {
                Ok(ProductDto {
                    id: r.get(0)?,
                    category_id: r.get(1)?,
                    category_code: r.get(2)?,
                    category_name: r.get(3)?,
                    name: r.get(4)?,
                    description: r.get(5)?,
                    material: r.get(6)?,
                    is_active: r.get::<_, i64>(7)? == 1,
                    origin_location_id: r.get(8)?,
                    origin_location_code: r.get(9)?,
                    origin_location_type: r.get(10)?,
                    created_at: r.get(11)?,
                    updated_at: r.get(12)?,
                    version: r.get(13)?,
                    variants: Vec::new(),
                })
            },
        )
        .optional()?;
    let Some(mut product) = header else {
        return Err(AppError::NotFound("Product not found".into()));
    };

    let mut stmt = conn.prepare(
        "SELECT v.id, v.product_id, v.sku, v.size, v.colour, v.cost_price_paisa,
                v.retail_price_paisa, v.wholesale_price_paisa, v.reorder_level, v.is_active,
                COALESCE((SELECT SUM(b.on_hand_qty) FROM inventory_balances b WHERE b.variant_id = v.id), 0),
                EXISTS(SELECT 1 FROM stock_movements m WHERE m.variant_id = v.id)
         FROM product_variants v
         WHERE v.product_id = ?1
         ORDER BY v.created_at, v.id",
    )?;
    let rows = stmt.query_map(params![product_id], |r| {
        Ok(VariantDto {
            id: r.get(0)?,
            product_id: r.get(1)?,
            sku: r.get(2)?,
            size: r.get(3)?,
            colour: r.get(4)?,
            cost_price_paisa: if show_cost { Some(r.get(5)?) } else { None },
            retail_price_paisa: r.get(6)?,
            wholesale_price_paisa: r.get(7)?,
            reorder_level: r.get(8)?,
            is_active: r.get::<_, i64>(9)? == 1,
            total_on_hand: r.get(10)?,
            has_movements: r.get::<_, i64>(11)? == 1,
        })
    })?;
    product.variants = rows.collect::<Result<Vec<_>, _>>()?;
    Ok(product)
}

pub fn get_product(conn: &Connection, session_token: &str, product_id: &str) -> AppResult<ProductDto> {
    let ctx = require_permission(conn, session_token, "catalog.view")?;
    fetch_product(conn, product_id, has_perm(&ctx, "catalog.view_cost"))
}

pub fn list_products(
    conn: &Connection,
    session_token: &str,
    filter: ProductListFilter,
) -> AppResult<ProductListPage> {
    let ctx = require_permission(conn, session_token, "catalog.view")?;
    let (limit, offset) = page_bounds(filter.limit, filter.offset, 50, 200);

    let mut where_sql = String::from(" WHERE (? = 1 OR p.is_active = 1)");
    let mut values: Vec<Value> = vec![Value::Integer(filter.include_inactive.unwrap_or(false) as i64)];

    if let Some(cat) = filter.category_id.as_deref().filter(|s| !s.is_empty()) {
        where_sql.push_str(" AND p.category_id = ?");
        values.push(Value::Text(cat.to_string()));
    }
    let scope = filter.scope.as_deref().unwrap_or("ALL").trim().to_uppercase();
    if scope == "OWN" {
        where_sql.push_str(" AND p.origin_location_id = ?");
        values.push(Value::Text(ctx.location_id.clone()));
    } else if scope == "INDUSTRY_PENDING" {
        where_sql.push_str(" AND ol.location_type = 'FACTORY' AND COALESCE(pv.status, 'PENDING') = 'PENDING'");
    } else if scope == "VERIFIED" {
        where_sql.push_str(" AND (p.origin_location_id = ? OR pv.status = 'VERIFIED')");
        values.push(Value::Text(ctx.location_id.clone()));
    }
    for term in like_terms(filter.search.as_deref()) {
        where_sql.push_str(
            " AND (p.name LIKE ? ESCAPE '\\' OR p.material LIKE ? ESCAPE '\\' OR c.name LIKE ? ESCAPE '\\'
                   OR EXISTS(SELECT 1 FROM product_variants v WHERE v.product_id = p.id
                             AND (v.sku LIKE ? ESCAPE '\\' OR v.size LIKE ? ESCAPE '\\' OR v.colour LIKE ? ESCAPE '\\')))",
        );
        for _ in 0..6 {
            values.push(Value::Text(term.clone()));
        }
    }

    let from_sql = " FROM products p
        JOIN categories c ON c.id = p.category_id
        LEFT JOIN locations ol ON ol.id = p.origin_location_id
        LEFT JOIN product_verifications pv ON pv.product_id = p.id AND pv.location_id = ?";
    let mut count_values = values.clone();
    count_values.insert(0, Value::Text(ctx.location_id.clone()));
    let total: i64 = conn.query_row(
        &format!("SELECT COUNT(*) {from_sql} {where_sql}"),
        params_from_iter(count_values.iter()),
        |r| r.get(0),
    )?;

    let list_sql = format!(
        "SELECT p.id, p.name, p.category_id, c.name, p.material, p.is_active,
                (SELECT COUNT(*) FROM product_variants v WHERE v.product_id = p.id),
                (SELECT COUNT(*) FROM product_variants v WHERE v.product_id = p.id AND v.is_active = 1),
                (SELECT MIN(v.retail_price_paisa) FROM product_variants v WHERE v.product_id = p.id AND v.is_active = 1),
                (SELECT MAX(v.retail_price_paisa) FROM product_variants v WHERE v.product_id = p.id AND v.is_active = 1),
                (SELECT COALESCE(SUM(b.on_hand_qty), 0) FROM inventory_balances b
                   JOIN product_variants v ON v.id = b.variant_id WHERE v.product_id = p.id),
                p.origin_location_id, ol.code, ol.location_type, pv.status, COALESCE(pv.comment, ''),
                p.updated_at
         {from_sql} {where_sql}
         ORDER BY p.name COLLATE NOCASE, p.id
         LIMIT ? OFFSET ?"
    );
    let mut list_values = count_values;
    list_values.push(Value::Integer(limit));
    list_values.push(Value::Integer(offset));

    let mut stmt = conn.prepare(&list_sql)?;
    let rows = stmt.query_map(params_from_iter(list_values.iter()), |r| {
        Ok(ProductListItemDto {
            id: r.get(0)?,
            name: r.get(1)?,
            category_id: r.get(2)?,
            category_name: r.get(3)?,
            material: r.get(4)?,
            is_active: r.get::<_, i64>(5)? == 1,
            variant_count: r.get(6)?,
            active_variant_count: r.get(7)?,
            min_retail_paisa: r.get(8)?,
            max_retail_paisa: r.get(9)?,
            total_on_hand: r.get(10)?,
            origin_location_id: r.get(11)?,
            origin_location_code: r.get(12)?,
            origin_location_type: r.get(13)?,
            verification_status: r.get(14)?,
            verification_comment: r.get(15)?,
            updated_at: r.get(16)?,
        })
    })?;
    Ok(ProductListPage {
        items: rows.collect::<Result<Vec<_>, _>>()?,
        total,
    })
}

/// Suggests the next free product code for a category, e.g. `JKT-0008`, based on existing SKUs.
pub fn suggest_product_code(conn: &Connection, session_token: &str, category_id: &str) -> AppResult<String> {
    require_permission(conn, session_token, "catalog.manage")?;
    let code: String = conn
        .query_row("SELECT code FROM categories WHERE id = ?1", params![category_id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::NotFound("Category not found".into()))?;
    let code = code.to_uppercase();

    let mut stmt = conn.prepare("SELECT sku FROM product_variants WHERE sku LIKE ?1 ESCAPE '\\'")?;
    let pattern = format!("{}-%", escape_like(&code));
    let skus = stmt
        .query_map(params![pattern], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;

    let max_seq = skus
        .iter()
        .filter_map(|sku| sku.split('-').nth(1).and_then(|seg| seg.parse::<u32>().ok()))
        .max()
        .unwrap_or(0);
    Ok(format!("{code}-{:04}", max_seq + 1))
}

pub fn search_variants(
    conn: &Connection,
    session_token: &str,
    input: VariantSearchInput,
) -> AppResult<Vec<VariantSearchResultDto>> {
    let ctx = require_permission(conn, session_token, "catalog.view")?;
    let show_cost = has_perm(&ctx, "catalog.view_cost");
    let location_id = input
        .location_id
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| ctx.location_id.clone());
    let limit = input.limit.unwrap_or(20).clamp(1, 100);
    let query = input.query.trim().to_string();

    let mut values: Vec<Value> = vec![Value::Text(location_id)];
    let mut where_sql = String::from(" WHERE (? = 1 OR (v.is_active = 1 AND p.is_active = 1))");
    values.push(Value::Integer(input.include_inactive.unwrap_or(false) as i64));

    for term in like_terms(Some(&query)) {
        where_sql.push_str(" AND ");
        where_sql.push_str(VARIANT_SEARCH_SQL);
        for _ in 0..VARIANT_SEARCH_PARAMS {
            values.push(Value::Text(term.clone()));
        }
    }

    let sql = format!(
        "SELECT v.id, p.id, v.sku, p.name, c.name, v.size, v.colour, v.retail_price_paisa,
                v.wholesale_price_paisa, v.cost_price_paisa, COALESCE(b.on_hand_qty, 0),
                v.reorder_level, (v.is_active = 1 AND p.is_active = 1)
         FROM product_variants v
         JOIN products p ON p.id = v.product_id
         JOIN categories c ON c.id = p.category_id
         LEFT JOIN inventory_balances b ON b.variant_id = v.id AND b.location_id = ?
         {where_sql}
         ORDER BY CASE WHEN v.sku = ? THEN 0 WHEN v.sku LIKE ? ESCAPE '\\' THEN 1 ELSE 2 END,
                  p.name COLLATE NOCASE, v.size COLLATE NOCASE, v.colour COLLATE NOCASE
         LIMIT ?"
    );
    values.push(Value::Text(query.to_uppercase()));
    values.push(Value::Text(format!("{}%", escape_like(&query))));
    values.push(Value::Integer(limit));

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(values.iter()), |r| {
        Ok(VariantSearchResultDto {
            variant_id: r.get(0)?,
            product_id: r.get(1)?,
            sku: r.get(2)?,
            product_name: r.get(3)?,
            category_name: r.get(4)?,
            size: r.get(5)?,
            colour: r.get(6)?,
            retail_price_paisa: r.get(7)?,
            wholesale_price_paisa: r.get(8)?,
            cost_price_paisa: if show_cost { Some(r.get(9)?) } else { None },
            on_hand_qty: r.get(10)?,
            reorder_level: r.get(11)?,
            is_active: r.get::<_, i64>(12)? == 1,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn save_product(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: SaveProductInput,
) -> AppResult<ProductDto> {
    let ctx = require_permission(conn, session_token, "catalog.manage")?;
    let show_cost = has_perm(&ctx, "catalog.view_cost");

    let name = require_text("Product name", &input.name, 2, 200)?;
    let description = require_text("Description", &input.description, 0, 2000)?;
    let material = require_text("Material", &input.material, 0, 100)?;
    if input.variants.len() > 300 {
        return Err(AppError::Validation("A product can have at most 300 variants".into()));
    }

    let mut variants: Vec<NormalizedVariant> = Vec::with_capacity(input.variants.len());
    let mut seen_skus: HashSet<String> = HashSet::new();
    let mut seen_combos: HashSet<(String, String)> = HashSet::new();
    for v in &input.variants {
        let sku = validate_sku(&v.sku)?;
        let size = require_text("Size", &v.size, 0, 40)?;
        let colour = require_text("Colour", &v.colour, 0, 40)?;
        if v.cost_price_paisa.is_some() && !show_cost {
            return Err(AppError::Forbidden("catalog.view_cost".into()));
        }
        if let Some(cost) = v.cost_price_paisa {
            check_money("Cost price", cost)?;
        }
        check_money("Retail price", v.retail_price_paisa)?;
        check_money("Wholesale price", v.wholesale_price_paisa)?;
        if !(0..=MAX_QTY).contains(&v.reorder_level) {
            return Err(AppError::Validation(format!(
                "Reorder level must be between 0 and {MAX_QTY}"
            )));
        }
        let opening_qty = v.opening_stock_qty.unwrap_or(0);
        if !(0..=MAX_QTY).contains(&opening_qty) {
            return Err(AppError::Validation(format!(
                "Opening stock must be between 0 and {MAX_QTY}"
            )));
        }
        if v.id.is_none() && v.cost_price_paisa.is_none() {
            return Err(AppError::Validation(format!("Cost price is required for new SKU {sku}")));
        }
        if !seen_skus.insert(sku.clone()) {
            return Err(AppError::Validation(format!("SKU {sku} is repeated in this product")));
        }
        if !seen_combos.insert((size.to_lowercase(), colour.to_lowercase())) {
            return Err(AppError::Validation(format!(
                "Size '{size}' / colour '{colour}' is repeated in this product"
            )));
        }
        variants.push(NormalizedVariant {
            id: v.id.clone().filter(|s| !s.is_empty()),
            sku,
            size,
            colour,
            cost: v.cost_price_paisa,
            retail: v.retail_price_paisa,
            wholesale: v.wholesale_price_paisa,
            reorder: v.reorder_level,
            opening_qty,
            is_active: v.is_active,
        });
    }
    if input.product_id.is_none() && variants.is_empty() {
        return Err(AppError::Validation("Add at least one variant (SKU) to the product".into()));
    }

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let now = utc_now_iso();

    let category_active: Option<i64> = tx
        .query_row(
            "SELECT is_active FROM categories WHERE id = ?1",
            params![input.category_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(category_active) = category_active else {
        return Err(AppError::NotFound("Category not found".into()));
    };

    let (product_id, before) = match input.product_id.as_deref().filter(|s| !s.is_empty()) {
        None => {
            if category_active != 1 {
                return Err(AppError::Validation("Selected category is inactive".into()));
            }
            let id = new_id();
            tx.execute(
                "INSERT INTO products (id, category_id, name, description, material, is_active, origin_location_id, created_by, created_at, updated_at, version)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, 1)",
                params![id, input.category_id, name, description, material, input.is_active as i64, ctx.location_id, ctx.user_id, now],
            )?;
            if ctx.location_type == "FACTORY" {
                // Queue PENDING verification for all active outlets
                tx.execute(
                    "INSERT OR IGNORE INTO product_verifications (product_id, location_id, status, comment, updated_at)
                     SELECT ?1, id, 'PENDING', '', ?2 FROM locations WHERE location_type = 'OUTLET' AND is_active = 1",
                    params![id, now],
                )?;
            } else {
                // Outlet's own product is immediately verified for that outlet
                tx.execute(
                    "INSERT OR IGNORE INTO product_verifications (product_id, location_id, status, verified_by, comment, verified_at, updated_at)
                     VALUES (?1, ?2, 'VERIFIED', ?3, 'Created at branch', ?4, ?4)",
                    params![id, ctx.location_id, ctx.user_id, now],
                )?;
            }
            (id, None)
        }
        Some(pid) => {
            let before = fetch_product(&tx, pid, true)?;
            if category_active != 1 && before.category_id != input.category_id {
                return Err(AppError::Validation("Selected category is inactive".into()));
            }
            tx.execute(
                "UPDATE products SET category_id = ?1, name = ?2, description = ?3, material = ?4,
                        is_active = ?5, updated_at = ?6, version = version + 1
                 WHERE id = ?7",
                params![input.category_id, name, description, material, input.is_active as i64, now, pid],
            )?;
            (pid.to_string(), Some(before))
        }
    };

    for v in &variants {
        let self_id = v.id.as_deref().unwrap_or("");
        let sku_taken: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM product_variants WHERE sku = ?1 COLLATE NOCASE AND id <> ?2)",
            params![v.sku, self_id],
            |r| r.get(0),
        )?;
        if sku_taken {
            return Err(AppError::Conflict(format!("SKU '{}' already exists", v.sku)));
        }
        let combo_taken: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM product_variants
                           WHERE product_id = ?1 AND size = ?2 COLLATE NOCASE AND colour = ?3 COLLATE NOCASE AND id <> ?4)",
            params![product_id, v.size, v.colour, self_id],
            |r| r.get(0),
        )?;
        if combo_taken {
            return Err(AppError::Conflict(format!(
                "This product already has a variant with size '{}' and colour '{}'",
                v.size, v.colour
            )));
        }

        match v.id.as_deref() {
            None => {
                let cost = v.cost.unwrap_or(0);
                let variant_id = new_id();
                tx.execute(
                    "INSERT INTO product_variants (
                        id, product_id, sku, size, colour, cost_price_paisa, retail_price_paisa,
                        wholesale_price_paisa, reorder_level, is_active, created_at, updated_at, version
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, 1)",
                    params![
                        variant_id,
                        product_id,
                        v.sku,
                        v.size,
                        v.colour,
                        cost,
                        v.retail,
                        v.wholesale,
                        v.reorder,
                        v.is_active as i64,
                        now
                    ],
                )?;
                if v.opening_qty > 0 {
                    apply_movement(
                        &tx,
                        &MovementInput {
                            location_id: &ctx.location_id,
                            variant_id: &variant_id,
                            bucket: StockBucket::OnHand,
                            movement_type: movement_types::OPENING,
                            qty_delta: v.opening_qty,
                            unit_cost_paisa: cost,
                            reference_type: "PRODUCT_OPENING",
                            reference_id: &product_id,
                            reference_no: &v.sku,
                            notes: "Opening stock entered with product",
                            created_by: &ctx.user_id,
                            device_id,
                            allow_negative: false,
                        },
                    )?;
                }
            }
            Some(vid) => {
                let existing: Option<(String, String)> = tx
                    .query_row(
                        "SELECT product_id, sku FROM product_variants WHERE id = ?1",
                        params![vid],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                let Some((owner_product, old_sku)) = existing else {
                    return Err(AppError::NotFound(format!("Variant {vid} not found")));
                };
                if owner_product != product_id {
                    return Err(AppError::Validation("Variant does not belong to this product".into()));
                }
                if !old_sku.eq_ignore_ascii_case(&v.sku) {
                    let has_movements: bool = tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM stock_movements WHERE variant_id = ?1)",
                        params![vid],
                        |r| r.get(0),
                    )?;
                    if has_movements {
                        return Err(AppError::Validation(format!(
                            "SKU {old_sku} cannot be changed because stock movements already exist for it"
                        )));
                    }
                }
                tx.execute(
                    "UPDATE product_variants
                     SET sku = ?1, size = ?2, colour = ?3,
                         cost_price_paisa = COALESCE(?4, cost_price_paisa),
                         retail_price_paisa = ?5, wholesale_price_paisa = ?6, reorder_level = ?7,
                         is_active = ?8, updated_at = ?9, version = version + 1
                     WHERE id = ?10",
                    params![
                        v.sku,
                        v.size,
                        v.colour,
                        v.cost,
                        v.retail,
                        v.wholesale,
                        v.reorder,
                        v.is_active as i64,
                        now,
                        vid
                    ],
                )?;
            }
        }
    }

    let after = fetch_product(&tx, &product_id, true)?;
    let before_json = match &before {
        Some(b) => Some(to_json(b)?),
        None => None,
    };
    let after_json = to_json(&after)?;
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: if before.is_some() { "PRODUCT_UPDATED" } else { "PRODUCT_CREATED" },
            entity_type: "product",
            entity_id: &product_id,
            before: before_json.as_ref(),
            after: Some(&after_json),
        },
    )?;
    tx.commit()?;

    fetch_product(conn, &product_id, show_cost)
}

/// Allows an outlet (or branch) to verify or flag an Industry product in its specific section.
pub fn verify_product_for_location(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    input: VerifyProductInput,
) -> AppResult<()> {
    let ctx = crate::auth::authenticate_session(conn, session_token)?;
    if !has_perm(&ctx, "catalog.manage")
        && !has_perm(&ctx, "inventory.adjust")
        && !has_perm(&ctx, "auth.manager_approve")
    {
        return Err(AppError::Forbidden("catalog.manage".into()));
    }
    let status = input.status.trim().to_uppercase();
    if !matches!(status.as_str(), "VERIFIED" | "REJECTED") {
        return Err(AppError::Validation(
            "Verification status must be VERIFIED or REJECTED".into(),
        ));
    }
    let comment = require_text("Verification comment", &input.comment, 0, 300)?;
    if status == "REJECTED" && comment.chars().count() < 3 {
        return Err(AppError::Validation(
            "Please add a comment explaining why the product was flagged/rejected".into(),
        ));
    }

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM products WHERE id = ?1)",
        params![input.product_id],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(AppError::NotFound("Product not found".into()));
    }
    let now = utc_now_iso();
    tx.execute(
        "INSERT INTO product_verifications (product_id, location_id, status, verified_by, comment, verified_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
         ON CONFLICT(product_id, location_id) DO UPDATE SET
            status = excluded.status,
            verified_by = excluded.verified_by,
            comment = excluded.comment,
            verified_at = excluded.verified_at,
            updated_at = excluded.updated_at",
        params![input.product_id, ctx.location_id, status, ctx.user_id, comment, now],
    )?;

    let after = serde_json::json!({
        "productId": input.product_id,
        "locationId": ctx.location_id,
        "status": status,
        "comment": comment,
    });
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "PRODUCT_LOCATION_VERIFIED",
            entity_type: "product",
            entity_id: &input.product_id,
            before: None,
            after: Some(&after),
        },
    )?;
    tx.commit()?;
    Ok(())
}

/// Permanently deletes a product (and its variants) only if none of its SKUs have
/// stock movements, sales, returns, transfers, or production history.
pub fn delete_product(
    conn: &mut Connection,
    device_id: &str,
    session_token: &str,
    product_id: &str,
) -> AppResult<()> {
    let ctx = require_permission(conn, session_token, "catalog.manage")?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let before = fetch_product(&tx, product_id, true)?;

    let has_history: bool = tx.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM product_variants v
            WHERE v.product_id = ?1 AND (
                EXISTS(SELECT 1 FROM stock_movements sm WHERE sm.variant_id = v.id) OR
                EXISTS(SELECT 1 FROM sale_items si WHERE si.variant_id = v.id) OR
                EXISTS(SELECT 1 FROM sales_return_items sri WHERE sri.variant_id = v.id) OR
                EXISTS(SELECT 1 FROM stock_transfer_items sti WHERE sti.variant_id = v.id) OR
                EXISTS(SELECT 1 FROM production_batch_items pbi WHERE pbi.variant_id = v.id)
            )
        )",
        params![product_id],
        |r| r.get(0),
    )?;

    if has_history {
        return Err(AppError::Validation(
            "Cannot delete this product because it already has stock movements, sales, transfers, or production history. Edit it and uncheck 'Product Active' to hide it instead.".into(),
        ));
    }

    tx.execute(
        "DELETE FROM inventory_balances WHERE variant_id IN (SELECT id FROM product_variants WHERE product_id = ?1)",
        params![product_id],
    )?;
    tx.execute(
        "DELETE FROM product_verifications WHERE product_id = ?1",
        params![product_id],
    )?;
    tx.execute(
        "DELETE FROM product_variants WHERE product_id = ?1",
        params![product_id],
    )?;
    tx.execute("DELETE FROM products WHERE id = ?1", params![product_id])?;

    let before_json = to_json(&before)?;
    record_audit(
        &tx,
        AuditEntry {
            location_id: Some(&ctx.location_id),
            device_id,
            actor_user_id: Some(&ctx.user_id),
            manager_approval_id: None,
            action: "PRODUCT_DELETED",
            entity_type: "product",
            entity_id: product_id,
            before: Some(&before_json),
            after: None,
        },
    )?;
    tx.commit()?;
    Ok(())
}
