//! Merge companies from another backup file into the open database.
//!
//! Each company in the backup whose name is not already in the live books is
//! copied with its masters, vouchers and payroll rows. New ids are given to
//! every row, and references are moved to the new ids. Companies with a name
//! that already exists are skipped. A safety backup is written first.

use crate::core;
use crate::models::MergeResult;
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, Transaction};
use std::collections::{HashMap, HashSet};
use std::path::Path;

struct CopySpec {
    table: &'static str,
    columns: &'static [&'static str],
    filter: &'static str,
    order: &'static str,
    maps: &'static [(&'static str, &'static str)],
}

const COPIES: &[CopySpec] = &[
    CopySpec {
        table: "groups",
        columns: &[
            "company_id",
            "name",
            "primary_id",
            "nature",
            "is_primary",
            "system_key",
            "sort_order",
            "created_at",
        ],
        filter: "c.company_id = ?1",
        order: "c.is_primary DESC, c.id ASC",
        maps: &[("primary_id", "groups")],
    },
    CopySpec {
        table: "ledgers",
        columns: &[
            "company_id",
            "name",
            "group_id",
            "opening_balance",
            "gstin",
            "state",
            "gst_type",
            "created_at",
            "address",
            "credit_days",
            "bank_name",
            "bank_account",
            "bank_ifsc",
            "bank_branch",
            "interest_rate",
            "interest_grace_days",
        ],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[("group_id", "groups")],
    },
    CopySpec {
        table: "stock_groups",
        columns: &["company_id", "name", "is_primary", "created_at"],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[],
    },
    CopySpec {
        table: "units",
        columns: &["company_id", "name", "decimals", "created_at"],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[],
    },
    CopySpec {
        table: "godowns",
        columns: &["company_id", "name", "is_primary", "created_at"],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[],
    },
    CopySpec {
        table: "cost_categories",
        columns: &["company_id", "name", "created_at"],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[],
    },
    CopySpec {
        table: "cost_centres",
        columns: &["company_id", "name", "category_id", "created_at"],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[("category_id", "cost_categories")],
    },
    CopySpec {
        table: "employees",
        columns: &[
            "company_id",
            "code",
            "name",
            "department",
            "designation",
            "doj",
            "basic_pay",
            "pan",
            "uan",
            "esi_no",
            "bank_name",
            "bank_account",
            "bank_ifsc",
            "active",
            "created_at",
        ],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[],
    },
    CopySpec {
        table: "pay_heads",
        columns: &[
            "company_id",
            "name",
            "kind",
            "statutory",
            "calc_type",
            "amount",
            "percent",
            "percent_of",
            "ledger_id",
            "created_at",
            "employer_paid",
        ],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[("ledger_id", "ledgers")],
    },
    CopySpec {
        table: "stock_items",
        columns: &[
            "company_id",
            "name",
            "stock_group_id",
            "unit_id",
            "opening_qty",
            "opening_rate",
            "hsn",
            "gst_rate",
            "track_batches",
            "reorder_level",
            "created_at",
        ],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[("stock_group_id", "stock_groups"), ("unit_id", "units")],
    },
    CopySpec {
        table: "vouchers",
        columns: &[
            "company_id",
            "voucher_type",
            "voucher_no",
            "date",
            "narration",
            "party_ledger_id",
            "item_ledger_id",
            "taxable_value",
            "cgst_amount",
            "sgst_amount",
            "igst_amount",
            "is_interstate",
            "due_date",
            "instrument_type",
            "instrument_no",
            "instrument_date",
            "created_at",
            "updated_at",
        ],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[
            ("party_ledger_id", "ledgers"),
            ("item_ledger_id", "ledgers"),
        ],
    },
    CopySpec {
        table: "voucher_entries",
        columns: &[
            "voucher_id",
            "ledger_id",
            "amount",
            "position",
            "cost_centre_id",
            "reconciled",
            "cleared_date",
        ],
        filter: "c.voucher_id IN (SELECT id FROM bk.vouchers WHERE company_id = ?1)",
        order: "c.id ASC",
        maps: &[
            ("voucher_id", "vouchers"),
            ("ledger_id", "ledgers"),
            ("cost_centre_id", "cost_centres"),
        ],
    },
    CopySpec {
        table: "voucher_items",
        columns: &[
            "voucher_id",
            "item_id",
            "qty",
            "rate",
            "amount",
            "hsn",
            "gst_rate",
            "cgst_amount",
            "sgst_amount",
            "igst_amount",
            "position",
            "ref_item_id",
            "gross_amount",
            "discount_amount",
            "batch_no",
            "expiry_date",
            "godown_id",
            "to_godown_id",
            "item_role",
            "to_item_id",
            "to_batch_no",
            "to_expiry_date",
        ],
        filter: "c.voucher_id IN (SELECT id FROM bk.vouchers WHERE company_id = ?1)",
        order: "c.id ASC",
        maps: &[
            ("voucher_id", "vouchers"),
            ("item_id", "stock_items"),
            ("ref_item_id", "voucher_items"),
            ("godown_id", "godowns"),
            ("to_godown_id", "godowns"),
            ("to_item_id", "stock_items"),
        ],
    },
    CopySpec {
        table: "voucher_charges",
        columns: &[
            "voucher_id",
            "ledger_id",
            "amount",
            "position",
            "gst_rate",
            "cgst_amount",
            "sgst_amount",
            "igst_amount",
        ],
        filter: "c.voucher_id IN (SELECT id FROM bk.vouchers WHERE company_id = ?1)",
        order: "c.id ASC",
        maps: &[("voucher_id", "vouchers"), ("ledger_id", "ledgers")],
    },
    CopySpec {
        table: "bill_allocations",
        columns: &[
            "company_id",
            "voucher_id",
            "bill_voucher_id",
            "ledger_id",
            "amount",
            "created_at",
        ],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[
            ("voucher_id", "vouchers"),
            ("bill_voucher_id", "vouchers"),
            ("ledger_id", "ledgers"),
        ],
    },
    CopySpec {
        table: "bom_lines",
        columns: &[
            "company_id",
            "parent_item_id",
            "component_item_id",
            "qty",
        ],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[
            ("parent_item_id", "stock_items"),
            ("component_item_id", "stock_items"),
        ],
    },
    CopySpec {
        table: "attendance",
        columns: &["company_id", "employee_id", "month", "paid_days", "leave_days"],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[("employee_id", "employees")],
    },
    CopySpec {
        table: "payroll_runs",
        columns: &["company_id", "month", "voucher_id", "created_at"],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[("voucher_id", "vouchers")],
    },
    CopySpec {
        table: "payroll_lines",
        columns: &[
            "payroll_run_id",
            "employee_id",
            "paid_days",
            "leave_days",
            "basic_pay",
            "gross_earnings",
            "total_deductions",
            "net_pay",
        ],
        filter: "c.payroll_run_id IN (SELECT id FROM bk.payroll_runs WHERE company_id = ?1)",
        order: "c.id ASC",
        maps: &[
            ("payroll_run_id", "payroll_runs"),
            ("employee_id", "employees"),
        ],
    },
    CopySpec {
        table: "payroll_line_items",
        columns: &[
            "payroll_line_id",
            "pay_head_id",
            "pay_head_name",
            "kind",
            "statutory",
            "amount",
        ],
        filter: "c.payroll_line_id IN (SELECT l.id FROM bk.payroll_lines l JOIN bk.payroll_runs r ON r.id = l.payroll_run_id WHERE r.company_id = ?1)",
        order: "c.id ASC",
        maps: &[
            ("payroll_line_id", "payroll_lines"),
            ("pay_head_id", "pay_heads"),
        ],
    },
    CopySpec {
        table: "year_closes",
        columns: &[
            "company_id",
            "fy_start",
            "fy_end",
            "next_books_from",
            "closed_at",
            "backup_path",
            "ledger_count",
            "stock_item_count",
        ],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[],
    },
    CopySpec {
        table: "year_close_ledger_balances",
        columns: &[
            "year_close_id",
            "ledger_id",
            "ledger_name",
            "closing_balance",
        ],
        filter: "c.year_close_id IN (SELECT id FROM bk.year_closes WHERE company_id = ?1)",
        order: "c.id ASC",
        maps: &[
            ("year_close_id", "year_closes"),
            ("ledger_id", "ledgers"),
        ],
    },
    CopySpec {
        table: "year_close_stock_balances",
        columns: &[
            "year_close_id",
            "stock_item_id",
            "item_name",
            "closing_qty",
            "closing_value",
        ],
        filter: "c.year_close_id IN (SELECT id FROM bk.year_closes WHERE company_id = ?1)",
        order: "c.id ASC",
        maps: &[
            ("year_close_id", "year_closes"),
            ("stock_item_id", "stock_items"),
        ],
    },
    CopySpec {
        table: "bank_statement_applied",
        columns: &[
            "company_id",
            "ledger_id",
            "file_name",
            "row_number",
            "matched_entry_id",
            "applied_at",
        ],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[
            ("ledger_id", "ledgers"),
            ("matched_entry_id", "voucher_entries"),
        ],
    },
    // entity_id is left out: row ids change in the merge.
    CopySpec {
        table: "audit_log",
        columns: &["company_id", "ts", "action", "entity", "detail", "user_name"],
        filter: "c.company_id = ?1",
        order: "c.id ASC",
        maps: &[],
    },
];

fn table_cols(conn: &Connection, schema: &str, table: &str) -> Result<HashSet<String>, String> {
    let sql = format!("PRAGMA {}.table_info({})", schema, table);
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| e.to_string())?;
    let mut out = HashSet::new();
    for r in rows {
        out.insert(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

fn copy_table(
    tx: &Transaction,
    old_company: i64,
    new_company: i64,
    spec: &CopySpec,
    id_maps: &mut HashMap<String, HashMap<i64, i64>>,
) -> Result<usize, String> {
    let bk_cols = table_cols(tx, "bk", spec.table)?;
    let main_cols = table_cols(tx, "main", spec.table)?;
    let cols: Vec<&str> = spec
        .columns
        .iter()
        .copied()
        .filter(|c| bk_cols.contains(*c) && main_cols.contains(*c))
        .collect();
    if cols.is_empty() || !bk_cols.contains("id") || !main_cols.contains("id") {
        return Ok(0);
    }
    let mut select_fields = vec!["c.id".to_string()];
    select_fields.extend(cols.iter().map(|c| format!("c.{}", c)));
    let select_sql = format!(
        "SELECT {} FROM bk.{} c WHERE {} ORDER BY {}",
        select_fields.join(", "),
        spec.table,
        spec.filter,
        spec.order
    );
    let placeholders: Vec<String> = (1..=cols.len()).map(|i| format!("?{}", i)).collect();
    let insert_sql = format!(
        "INSERT INTO {} ({}) VALUES ({})",
        spec.table,
        cols.join(", "),
        placeholders.join(", ")
    );
    let mut stmt = tx.prepare(&select_sql).map_err(|e| e.to_string())?;
    let mut rows = stmt
        .query(params![old_company])
        .map_err(|e| e.to_string())?;
    let mut count = 0usize;
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let old_id: i64 = row.get(0).map_err(|e| e.to_string())?;
        let mut values: Vec<Value> = Vec::with_capacity(cols.len());
        for (i, col) in cols.iter().enumerate() {
            let val: Value = row.get(i + 1).map_err(|e| e.to_string())?;
            let mapped = if *col == "company_id" {
                Value::Integer(new_company)
            } else if let Some((_, map_key)) = spec.maps.iter().find(|(c, _)| c == col) {
                match val {
                    Value::Null => Value::Null,
                    Value::Integer(old) => {
                        let new = id_maps
                            .get(*map_key)
                            .and_then(|m| m.get(&old))
                            .ok_or_else(|| {
                                format!(
                                    "Backup table '{}' points to a missing {} row.",
                                    spec.table, map_key
                                )
                            })?;
                        Value::Integer(*new)
                    }
                    other => other,
                }
            } else {
                val
            };
            values.push(mapped);
        }
        tx.execute(&insert_sql, params_from_iter(values.iter()))
            .map_err(|e| format!("Merge failed in {}: {}", spec.table, e))?;
        let new_id = tx.last_insert_rowid();
        id_maps
            .entry(spec.table.to_string())
            .or_default()
            .insert(old_id, new_id);
        count += 1;
    }
    Ok(count)
}

fn insert_company(
    tx: &Transaction,
    old_company: i64,
) -> Result<i64, String> {
    let bk_cols = table_cols(tx, "bk", "companies")?;
    let main_cols = table_cols(tx, "main", "companies")?;
    let want = [
        "name",
        "books_from",
        "address",
        "currency",
        "state",
        "gstin",
        "created_at",
        "lock_date",
        "cost_centres_enabled",
        "year_closed_until",
    ];
    let cols: Vec<&str> = want
        .iter()
        .copied()
        .filter(|c| bk_cols.contains(*c) && main_cols.contains(*c))
        .collect();
    let select_sql = format!(
        "SELECT {} FROM bk.companies WHERE id = ?1",
        cols.iter().map(|c| format!("c.{}", c)).collect::<Vec<_>>().join(", ")
    );
    // Use a plain alias-free select.
    let select_sql = select_sql.replace("c.", "");
    let mut values: Vec<Value> = Vec::with_capacity(cols.len());
    {
        let mut stmt = tx.prepare(&select_sql).map_err(|e| e.to_string())?;
        let mut rows = stmt.query(params![old_company]).map_err(|e| e.to_string())?;
        let row = rows
            .next()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Company row is missing in the backup.".to_string())?;
        for i in 0..cols.len() {
            values.push(row.get(i).map_err(|e| e.to_string())?);
        }
    }
    let placeholders: Vec<String> = (1..=cols.len()).map(|i| format!("?{}", i)).collect();
    let insert_sql = format!(
        "INSERT INTO companies ({}) VALUES ({})",
        cols.join(", "),
        placeholders.join(", ")
    );
    tx.execute(&insert_sql, params_from_iter(values.iter()))
        .map_err(|e| format!("Merge failed in companies: {}", e))?;
    Ok(tx.last_insert_rowid())
}

/// Merge companies from `backup_path` into `conn`. Returns names copied and
/// skipped (a company with the same name is already in the live books).
pub fn merge_backup(
    conn: &mut Connection,
    backup_path: &Path,
    backup_name: &str,
    backups_dir: &Path,
) -> Result<MergeResult, String> {
    if !backup_path.is_file() {
        return Err("Backup file not found.".into());
    }
    let src = Connection::open_with_flags(backup_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "Backup file is not a valid ZledgerCraft database.".to_string())?;
    let _ = src.busy_timeout(std::time::Duration::from_secs(2));
    core::check_database(&src)
        .map_err(|e| format!("Backup file is not a valid ZledgerCraft database: {}", e))?;
    let backup_companies: Vec<(i64, String)> = {
        let mut stmt = src
            .prepare("SELECT id, name FROM companies ORDER BY id ASC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        out
    };
    if backup_companies.is_empty() {
        return Err("The backup has no companies to merge.".into());
    }
    let safety = core::write_backup(conn, backups_dir, "ZledgerCraft-pre-merge")?;
    let path_str = backup_path.to_string_lossy().to_string();
    conn.execute("ATTACH DATABASE ?1 AS bk", params![path_str])
        .map_err(|e| format!("Cannot open backup: {}", e))?;
    let outcome = (|| -> Result<MergeResult, String> {
        let live_names: HashSet<String> = {
            let mut stmt = conn
                .prepare("SELECT name FROM companies")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            let mut out = HashSet::new();
            for r in rows {
                out.insert(r.map_err(|e| e.to_string())?.to_lowercase());
            }
            out
        };
        let mut merged = Vec::new();
        let mut skipped = Vec::new();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for (old_id, name) in &backup_companies {
            if live_names.contains(&name.to_lowercase()) {
                skipped.push(name.clone());
                continue;
            }
            let new_id = insert_company(&tx, *old_id)?;
            let mut id_maps: HashMap<String, HashMap<i64, i64>> = HashMap::new();
            for spec in COPIES {
                copy_table(&tx, *old_id, new_id, spec, &mut id_maps)?;
            }
            // Copy voucher prefixes (no id column).
            tx.execute(
                "INSERT OR IGNORE INTO voucher_prefixes (company_id, voucher_type, prefix)
                 SELECT ?1, voucher_type, prefix FROM bk.voucher_prefixes WHERE company_id = ?2",
                params![new_id, old_id],
            )
            .map_err(|e| format!("Merge failed in voucher_prefixes: {}", e))?;
            // Point voucher references at the new voucher ids.
            {
                let mut stmt = tx
                    .prepare(
                        "SELECT id, ref_voucher_id FROM bk.vouchers
                         WHERE company_id = ?1 AND ref_voucher_id IS NOT NULL",
                    )
                    .map_err(|e| e.to_string())?;
                let rows = stmt
                    .query_map(params![old_id], |r| {
                        Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
                    })
                    .map_err(|e| e.to_string())?;
                let mut pairs = Vec::new();
                for r in rows {
                    pairs.push(r.map_err(|e| e.to_string())?);
                }
                let vmap = id_maps
                    .get("vouchers")
                    .ok_or_else(|| "Backup vouchers are missing.".to_string())?;
                for (old_v, old_ref) in pairs {
                    let new_v = vmap.get(&old_v).ok_or_else(|| {
                        "Backup voucher is missing after copy.".to_string()
                    })?;
                    let new_ref = vmap.get(&old_ref).ok_or_else(|| {
                        "Backup has a voucher reference to a missing voucher.".to_string()
                    })?;
                    tx.execute(
                        "UPDATE vouchers SET ref_voucher_id = ?1 WHERE id = ?2",
                        params![new_ref, new_v],
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
            merged.push(name.clone());
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(MergeResult {
            merged,
            skipped,
            safety,
        })
    })();
    let _ = conn.execute_batch("DETACH DATABASE bk");
    let result = outcome?;
    if !result.merged.is_empty() {
        let detail = format!(
            "Merged {} compan{} from '{}': {}",
            result.merged.len(),
            if result.merged.len() == 1 { "y" } else { "ies" },
            backup_name,
            result.merged.join(", ")
        );
        core::audit(conn, 0, "merge", "backup", None, &detail)?;
    }
    core::check_database(conn)?;
    Ok(result)
}
