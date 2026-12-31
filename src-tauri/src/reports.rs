use crate::core::{self, company_books_from, db_err, list_vouchers_range, prev_day, valid_date};
use crate::models::*;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;

fn round_paise(x: f64) -> i64 {
    if x.is_finite() {
        x.round() as i64
    } else {
        0
    }
}

struct ItemBase {
    id: i64,
    name: String,
    group_name: String,
    unit_name: String,
    unit_decimals: i64,
    opening_qty: f64,
    opening_rate: i64,
    track_batches: bool,
}

fn stock_items_base(conn: &Connection, company_id: i64) -> Result<Vec<ItemBase>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT si.id, si.name, sg.name, u.name, u.decimals, si.opening_qty, si.opening_rate, si.track_batches
             FROM stock_items si
             JOIN stock_groups sg ON sg.id = si.stock_group_id
             JOIN units u ON u.id = si.unit_id
             WHERE si.company_id = ?1
             ORDER BY si.name COLLATE NOCASE",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id], |r| {
            Ok(ItemBase {
                id: r.get(0)?,
                name: r.get(1)?,
                group_name: r.get(2)?,
                unit_name: r.get(3)?,
                unit_decimals: r.get(4)?,
                opening_qty: r.get(5)?,
                opening_rate: r.get(6)?,
                track_batches: r.get::<_, i64>(7)? != 0,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    Ok(out)
}

struct Valuation {
    opening_value: i64,
    in_qty: f64,
    in_value: i64,
    out_qty: f64,
    out_value: i64,
    closing_qty: f64,
    closing_value: i64,
    closing_rate: i64,
}

#[derive(Clone)]
struct Layer {
    qty: f64,
    cost: f64,
    source_item: Option<i64>,
    batch_no: String,
    expiry_date: String,
}

struct BatchTotals {
    batch_no: String,
    expiry_date: String,
    opening_qty: f64,
    in_qty: f64,
    out_qty: f64,
    closing_qty: f64,
    closing_value: i64,
}

struct FullValuation {
    valuation: Valuation,
    batches: Vec<BatchTotals>,
    layers: Vec<Layer>,
    last_rate: i64,
}

/// Consume positive layers oldest first, optionally only from one batch.
/// Returns chunks as (qty, cost). If stock is short, adds a negative layer at
/// `short_rate` so closing stock stays signed and valued.
fn consume_layers(
    layers: &mut Vec<Layer>,
    qty: f64,
    short_rate: i64,
    only_batch: Option<&str>,
) -> Vec<(f64, f64)> {
    let mut remaining = qty;
    let mut used = Vec::new();
    for layer in layers.iter_mut() {
        if remaining <= 1e-9 {
            break;
        }
        if layer.qty <= 1e-9 {
            continue;
        }
        if let Some(b) = only_batch {
            if !layer.batch_no.eq_ignore_ascii_case(b) {
                continue;
            }
        }
        let take = remaining.min(layer.qty);
        let chunk_cost = if (layer.qty - take).abs() <= 1e-9 {
            layer.cost
        } else if layer.qty > 1e-12 {
            layer.cost / layer.qty * take
        } else {
            0.0
        };
        layer.qty -= take;
        layer.cost -= chunk_cost;
        remaining -= take;
        used.push((take, chunk_cost));
    }
    if remaining > 1e-9 {
        let cost = remaining * short_rate as f64;
        layers.push(Layer {
            qty: -remaining,
            cost: -cost,
            source_item: None,
            batch_no: only_batch.unwrap_or("").to_string(),
            expiry_date: String::new(),
        });
        used.push((remaining, cost));
    }
    used
}

fn batch_key(batch_no: &str, expiry: &str) -> (String, String) {
    (batch_no.to_lowercase(), expiry.to_string())
}

/// FIFO valuation of one item up to (and including) `as_on`.
/// Non-batch items consume all layers oldest first. Batch items consume the
/// line's batch oldest first; entry validation already split sales by FEFO.
/// Returns the item valuation and per-batch totals for batch items.
fn value_item_full(
    conn: &Connection,
    item: &ItemBase,
    as_on: &str,
    exclude_voucher_id: Option<i64>,
) -> Result<FullValuation, String> {
    let opening_value = round_paise(item.opening_qty * item.opening_rate as f64);
    let mut layers: Vec<Layer> = Vec::new();
    let mut batch_acc: std::collections::BTreeMap<(String, String), BatchTotals> =
        std::collections::BTreeMap::new();
    if item.opening_qty > 0.0 {
        layers.push(Layer {
            qty: item.opening_qty,
            cost: item.opening_qty * item.opening_rate as f64,
            source_item: None,
            batch_no: if item.track_batches { "Opening".to_string() } else { String::new() },
            expiry_date: String::new(),
        });
        if item.track_batches {
            batch_acc.insert(
                batch_key("Opening", ""),
                BatchTotals {
                    batch_no: "Opening".to_string(),
                    expiry_date: String::new(),
                    opening_qty: item.opening_qty,
                    in_qty: 0.0,
                    out_qty: 0.0,
                    closing_qty: 0.0,
                    closing_value: 0,
                },
            );
        }
    }
    let mut in_qty = 0.0f64;
    let mut in_value = 0i64;
    let mut out_qty = 0.0f64;
    let mut last_rate = item.opening_rate;
    // Cost chunks used by each sale line, so a credit note restores the same cost.
    let mut sale_usage: HashMap<i64, Vec<(f64, f64)>> = HashMap::new();
    let mut line_rate: HashMap<i64, i64> = HashMap::new();
    let mut note_source: HashMap<i64, i64> = HashMap::new();

    let mut stmt = conn
        .prepare(
            "SELECT v.voucher_type, vi.id, vi.qty, vi.rate, vi.amount, vi.ref_item_id, vi.batch_no, vi.expiry_date,
                    vi.item_role, COALESCE(rv.voucher_type, ''),
                    vi.item_id, vi.to_item_id, vi.to_batch_no, vi.to_expiry_date
             FROM voucher_items vi JOIN vouchers v ON v.id = vi.voucher_id
             LEFT JOIN voucher_items rvi ON rvi.id = vi.ref_item_id
             LEFT JOIN vouchers rv ON rv.id = rvi.voucher_id
             WHERE (vi.item_id = ?1 OR vi.to_item_id = ?1) AND v.date <= ?2
               AND (?3 IS NULL OR v.id <> ?3)
             ORDER BY v.date ASC, v.id ASC, vi.position ASC, vi.id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![item.id, as_on, exclude_voucher_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, f64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
                r.get::<_, i64>(10)?,
                r.get::<_, Option<i64>>(11)?,
                r.get::<_, String>(12)?,
                r.get::<_, String>(13)?,
            ))
        })
        .map_err(db_err)?;
    let mut events = Vec::new();
    for row in rows {
        events.push(row.map_err(db_err)?);
    }
    for (
        vtype,
        line_id,
        qty,
        rate,
        amount,
        ref_item_id,
        batch_no,
        expiry_date,
        item_role,
        ref_type,
        row_item_id,
        to_item_id,
        to_batch_no,
        to_expiry_date,
    ) in events
    {
        if matches!(vtype.as_str(), "sales" | "purchase")
            && matches!(ref_type.as_str(), "delivery_note" | "receipt_note")
        {
            line_rate.insert(line_id, rate);
            if let Some(src) = ref_item_id {
                note_source.insert(line_id, src);
            }
            continue;
        }
        line_rate.insert(line_id, rate);
        let only = if item.track_batches && !batch_no.is_empty() {
            Some(batch_no.as_str())
        } else {
            None
        };
        let acc_key = batch_key(&batch_no, &expiry_date);
        match vtype.as_str() {
            "purchase" => {
                if qty > 0.0 {
                    layers.push(Layer {
                        qty,
                        cost: amount as f64,
                        source_item: Some(line_id),
                        batch_no: if item.track_batches { batch_no.clone() } else { String::new() },
                        expiry_date: if item.track_batches { expiry_date.clone() } else { String::new() },
                    });
                    last_rate = rate;
                    if item.track_batches {
                        let acc = batch_acc.entry(acc_key).or_insert_with(|| BatchTotals {
                            batch_no: batch_no.clone(),
                            expiry_date: expiry_date.clone(),
                            opening_qty: 0.0,
                            in_qty: 0.0,
                            out_qty: 0.0,
                            closing_qty: 0.0,
                            closing_value: 0,
                        });
                        acc.in_qty += qty;
                    }
                }
                in_qty += qty;
                in_value += amount;
            }
            "sales" => {
                out_qty += qty;
                let used = consume_layers(&mut layers, qty, last_rate, only);
                if item.track_batches {
                    let acc = batch_acc.entry(acc_key).or_insert_with(|| BatchTotals {
                        batch_no: batch_no.clone(),
                        expiry_date: expiry_date.clone(),
                        opening_qty: 0.0,
                        in_qty: 0.0,
                        out_qty: 0.0,
                        closing_qty: 0.0,
                        closing_value: 0,
                    });
                    acc.out_qty += qty;
                }
                sale_usage.insert(line_id, used);
            }
            "sales_return" => {
                in_qty += qty;
                let mut remaining = qty;
                let mut restored = 0.0f64;
                let restore_batch = if item.track_batches { batch_no.clone() } else { String::new() };
                let restore_expiry = if item.track_batches { expiry_date.clone() } else { String::new() };
                if let Some(raw_ref_id) = ref_item_id {
                    let ref_id = note_source.get(&raw_ref_id).copied().unwrap_or(raw_ref_id);
                    if let Some(chunks) = sale_usage.get_mut(&ref_id) {
                        while remaining > 1e-9 {
                            let Some((chunk_qty, chunk_cost)) = chunks.last_mut() else {
                                break;
                            };
                            if *chunk_qty <= 1e-9 {
                                chunks.pop();
                                continue;
                            }
                            let take = remaining.min(*chunk_qty);
                            let part_cost = if (*chunk_qty - take).abs() <= 1e-9 {
                                *chunk_cost
                            } else {
                                *chunk_cost / *chunk_qty * take
                            };
                            layers.push(Layer {
                                qty: take,
                                cost: part_cost,
                                source_item: None,
                                batch_no: restore_batch.clone(),
                                expiry_date: restore_expiry.clone(),
                            });
                            restored += part_cost;
                            remaining -= take;
                            *chunk_qty -= take;
                            *chunk_cost -= part_cost;
                            if *chunk_qty <= 1e-9 {
                                chunks.pop();
                            }
                        }
                        if chunks.is_empty() {
                            sale_usage.remove(&ref_id);
                        }
                    }
                }
                if remaining > 1e-9 {
                    let mapped_ref = ref_item_id
                        .map(|id| note_source.get(&id).copied().unwrap_or(id));
                    let fallback = mapped_ref
                        .and_then(|id| line_rate.get(&id).copied())
                        .unwrap_or(last_rate);
                    let cost = remaining * fallback as f64;
                    layers.push(Layer {
                        qty: remaining,
                        cost,
                        source_item: None,
                        batch_no: restore_batch.clone(),
                        expiry_date: restore_expiry.clone(),
                    });
                    restored += cost;
                }
                if item.track_batches {
                    let acc = batch_acc.entry(acc_key).or_insert_with(|| BatchTotals {
                        batch_no: batch_no.clone(),
                        expiry_date: expiry_date.clone(),
                        opening_qty: 0.0,
                        in_qty: 0.0,
                        out_qty: 0.0,
                        closing_qty: 0.0,
                        closing_value: 0,
                    });
                    acc.in_qty += qty;
                }
                in_value += round_paise(restored);
            }
            "purchase_return" => {
                out_qty += qty;
                let mut remaining = qty;
                if let Some(raw_ref_id) = ref_item_id {
                    let ref_id = note_source.get(&raw_ref_id).copied().unwrap_or(raw_ref_id);
                    // Remove from the original purchase layer first.
                    for layer in layers.iter_mut() {
                        if remaining <= 1e-9 {
                            break;
                        }
                        if layer.source_item == Some(ref_id) && layer.qty > 1e-9 {
                            let take = remaining.min(layer.qty);
                            if layer.qty > 1e-12 {
                                layer.cost *= (layer.qty - take) / layer.qty;
                            }
                            layer.qty -= take;
                            remaining -= take;
                        }
                    }
                    if remaining > 1e-9 {
                        let orig_rate = line_rate.get(&ref_id).copied().unwrap_or(rate);
                        let _ = consume_layers(&mut layers, remaining, orig_rate, only);
                    }
                } else {
                    let _ = consume_layers(&mut layers, remaining, rate, only);
                }
                if item.track_batches {
                    let acc = batch_acc.entry(acc_key).or_insert_with(|| BatchTotals {
                        batch_no: batch_no.clone(),
                        expiry_date: expiry_date.clone(),
                        opening_qty: 0.0,
                        in_qty: 0.0,
                        out_qty: 0.0,
                        closing_qty: 0.0,
                        closing_value: 0,
                    });
                    acc.out_qty += qty;
                }
            }
            "delivery_note" => {
                out_qty += qty;
                let used = consume_layers(&mut layers, qty, last_rate, only);
                if item.track_batches {
                    let acc = batch_acc.entry(acc_key).or_insert_with(|| BatchTotals {
                        batch_no: batch_no.clone(),
                        expiry_date: expiry_date.clone(),
                        opening_qty: 0.0,
                        in_qty: 0.0,
                        out_qty: 0.0,
                        closing_qty: 0.0,
                        closing_value: 0,
                    });
                    acc.out_qty += qty;
                }
                sale_usage.insert(line_id, used);
            }
            "receipt_note" => {
                if qty > 0.0 {
                    layers.push(Layer {
                        qty,
                        cost: amount as f64,
                        source_item: Some(line_id),
                        batch_no: if item.track_batches { batch_no.clone() } else { String::new() },
                        expiry_date: if item.track_batches { expiry_date.clone() } else { String::new() },
                    });
                    last_rate = rate;
                    if item.track_batches {
                        let acc = batch_acc.entry(acc_key).or_insert_with(|| BatchTotals {
                            batch_no: batch_no.clone(),
                            expiry_date: expiry_date.clone(),
                            opening_qty: 0.0,
                            in_qty: 0.0,
                            out_qty: 0.0,
                            closing_qty: 0.0,
                            closing_value: 0,
                        });
                        acc.in_qty += qty;
                    }
                }
                in_qty += qty;
                in_value += amount;
            }
            "manufacturing_journal" => {
                if item_role == "consume" {
                    out_qty += qty;
                    let _ = consume_layers(&mut layers, qty, last_rate, only);
                    if item.track_batches {
                        let acc = batch_acc.entry(acc_key).or_insert_with(|| BatchTotals {
                            batch_no: batch_no.clone(),
                            expiry_date: expiry_date.clone(),
                            opening_qty: 0.0,
                            in_qty: 0.0,
                            out_qty: 0.0,
                            closing_qty: 0.0,
                            closing_value: 0,
                        });
                        acc.out_qty += qty;
                    }
                } else if item_role == "produce" && qty > 0.0 {
                    layers.push(Layer {
                        qty,
                        cost: amount as f64,
                        source_item: Some(line_id),
                        batch_no: if item.track_batches { batch_no.clone() } else { String::new() },
                        expiry_date: if item.track_batches { expiry_date.clone() } else { String::new() },
                    });
                    if qty > 1e-9 {
                        last_rate = round_paise(amount as f64 / qty);
                    }
                    if item.track_batches {
                        let acc = batch_acc.entry(acc_key).or_insert_with(|| BatchTotals {
                            batch_no: batch_no.clone(),
                            expiry_date: expiry_date.clone(),
                            opening_qty: 0.0,
                            in_qty: 0.0,
                            out_qty: 0.0,
                            closing_qty: 0.0,
                            closing_value: 0,
                        });
                        acc.in_qty += qty;
                    }
                    in_qty += qty;
                    in_value += amount;
                }
            }
            "stock_journal" => {
                let same_item = to_item_id.is_none() || to_item_id == Some(row_item_id);
                if same_item {
                    // Same item and batch move between godowns; item totals do not change.
                } else if row_item_id == item.id {
                    // Reclassification source: stock leaves at the FIFO cost.
                    out_qty += qty;
                    let _ = consume_layers(&mut layers, qty, rate, only);
                    if item.track_batches {
                        let acc = batch_acc.entry(acc_key).or_insert_with(|| BatchTotals {
                            batch_no: batch_no.clone(),
                            expiry_date: expiry_date.clone(),
                            opening_qty: 0.0,
                            in_qty: 0.0,
                            out_qty: 0.0,
                            closing_qty: 0.0,
                            closing_value: 0,
                        });
                        acc.out_qty += qty;
                    }
                } else if to_item_id == Some(item.id) {
                    // Reclassification destination: stock enters at the transfer cost.
                    if qty > 0.0 {
                        let dest_batch = if item.track_batches { to_batch_no.clone() } else { String::new() };
                        let dest_expiry = if item.track_batches { to_expiry_date.clone() } else { String::new() };
                        layers.push(Layer {
                            qty,
                            cost: amount as f64,
                            source_item: None,
                            batch_no: dest_batch.clone(),
                            expiry_date: dest_expiry.clone(),
                        });
                        last_rate = rate;
                        if item.track_batches {
                            let acc = batch_acc
                                .entry(batch_key(&dest_batch, &dest_expiry))
                                .or_insert_with(|| BatchTotals {
                                    batch_no: dest_batch.clone(),
                                    expiry_date: dest_expiry.clone(),
                                    opening_qty: 0.0,
                                    in_qty: 0.0,
                                    out_qty: 0.0,
                                    closing_qty: 0.0,
                                    closing_value: 0,
                                });
                            acc.in_qty += qty;
                        }
                    }
                    in_qty += qty;
                    in_value += amount;
                }
            }
            _ => {}
        }
    }
    let closing_qty = item.opening_qty + in_qty - out_qty;
    let closing_value = round_paise(layers.iter().map(|l| l.cost).sum::<f64>());
    let closing_rate = if closing_qty > 1e-9 {
        round_paise(closing_value as f64 / closing_qty)
    } else {
        last_rate
    };
    let out_value = opening_value + in_value - closing_value;
    let mut batches: Vec<BatchTotals> = Vec::new();
    if item.track_batches {
        for ((key_batch, key_expiry), acc) in batch_acc.iter_mut() {
            let q: f64 = layers
                .iter()
                .filter(|l| l.batch_no.to_lowercase() == key_batch.as_str() && l.expiry_date == key_expiry.as_str())
                .map(|l| l.qty)
                .sum();
            let v = round_paise(
                layers
                    .iter()
                    .filter(|l| l.batch_no.to_lowercase() == key_batch.as_str() && l.expiry_date == key_expiry.as_str())
                    .map(|l| l.cost)
                    .sum::<f64>(),
            );
            acc.closing_qty = q;
            acc.closing_value = v;
            if acc.opening_qty.abs() > 1e-9 || acc.in_qty.abs() > 1e-9 || acc.out_qty.abs() > 1e-9 {
                batches.push(BatchTotals {
                    batch_no: acc.batch_no.clone(),
                    expiry_date: acc.expiry_date.clone(),
                    opening_qty: acc.opening_qty,
                    in_qty: acc.in_qty,
                    out_qty: acc.out_qty,
                    closing_qty: q,
                    closing_value: v,
                });
            }
        }
    }
    Ok(FullValuation {
        layers,
        last_rate,
        valuation: Valuation {
            opening_value,
            in_qty,
            in_value,
            out_qty,
            out_value,
            closing_qty,
            closing_value,
            closing_rate,
        },
        batches,
    })
}

fn value_item(conn: &Connection, item: &ItemBase, as_on: &str) -> Result<Valuation, String> {
    Ok(value_item_full(conn, item, as_on, None)?.valuation)
}

pub fn closing_stock_value(conn: &Connection, company_id: i64, as_on: &str) -> Result<i64, String> {
    let items = stock_items_base(conn, company_id)?;
    let mut total = 0i64;
    for item in &items {
        total += value_item(conn, item, as_on)?.closing_value;
    }
    Ok(total)
}

pub fn stock_summary(conn: &Connection, company_id: i64, as_on: &str) -> Result<StockSummary, String> {
    if !valid_date(as_on) {
        return Err("Enter a valid date.".into());
    }
    let items = stock_items_base(conn, company_id)?;
    let mut rows = Vec::new();
    let mut t_open = 0i64;
    let mut t_in = 0i64;
    let mut t_out = 0i64;
    let mut t_close = 0i64;
    for item in &items {
        let v = value_item(conn, item, as_on)?;
        t_open += v.opening_value;
        t_in += v.in_value;
        t_out += v.out_value;
        t_close += v.closing_value;
        rows.push(StockSummaryRow {
            item_id: item.id,
            name: item.name.clone(),
            group_name: item.group_name.clone(),
            unit_name: item.unit_name.clone(),
            unit_decimals: item.unit_decimals,
            opening_qty: item.opening_qty,
            opening_value: v.opening_value,
            in_qty: v.in_qty,
            in_value: v.in_value,
            out_qty: v.out_qty,
            out_value: v.out_value,
            closing_qty: v.closing_qty,
            closing_value: v.closing_value,
            closing_rate: v.closing_rate,
            negative: v.closing_qty < -0.0000001,
        });
    }
    Ok(StockSummary {
        as_on: as_on.to_string(),
        rows,
        total_opening_value: t_open,
        total_in_value: t_in,
        total_out_value: t_out,
        total_closing_value: t_close,
    })
}

pub fn batch_summary(conn: &Connection, company_id: i64, as_on: &str) -> Result<BatchSummary, String> {
    if !valid_date(as_on) {
        return Err("Enter a valid date.".into());
    }
    let items = stock_items_base(conn, company_id)?;
    let mut rows: Vec<BatchSummaryRow> = Vec::new();
    let mut total = 0i64;
    for item in &items {
        if !item.track_batches {
            continue;
        }
        let full = value_item_full(conn, item, as_on, None)?;
        for b in full.batches {
            total += b.closing_value;
            rows.push(BatchSummaryRow {
                item_id: item.id,
                item_name: item.name.clone(),
                unit_name: item.unit_name.clone(),
                unit_decimals: item.unit_decimals,
                closing_rate: if b.closing_qty > 1e-9 {
                    round_paise(b.closing_value as f64 / b.closing_qty)
                } else {
                    0
                },
                expired: !b.expiry_date.is_empty() && b.expiry_date.as_str() < as_on && b.closing_qty > 1e-9,
                batch_no: b.batch_no,
                expiry_date: b.expiry_date,
                opening_qty: b.opening_qty,
                in_qty: b.in_qty,
                out_qty: b.out_qty,
                closing_qty: b.closing_qty,
                closing_value: b.closing_value,
            });
        }
    }
    rows.sort_by(|a, b| {
        a.item_name
            .to_lowercase()
            .cmp(&b.item_name.to_lowercase())
            .then_with(|| {
                let ea = if a.expiry_date.is_empty() { "9999-12-31" } else { a.expiry_date.as_str() };
                let eb = if b.expiry_date.is_empty() { "9999-12-31" } else { b.expiry_date.as_str() };
                ea.cmp(eb)
            })
            .then_with(|| a.batch_no.to_lowercase().cmp(&b.batch_no.to_lowercase()))
    });
    Ok(BatchSummary {
        as_on: as_on.to_string(),
        rows,
        total_closing_value: total,
    })
}

pub fn stock_reorder(conn: &Connection, company_id: i64, as_on: &str) -> Result<StockReorder, String> {
    if !valid_date(as_on) {
        return Err("Enter a valid date.".into());
    }
    let summary = stock_summary(conn, company_id, as_on)?;
    let mut levels: HashMap<i64, f64> = HashMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT id, reorder_level FROM stock_items WHERE company_id = ?1")
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![company_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?)))
            .map_err(db_err)?;
        for row in rows {
            let (id, level) = row.map_err(db_err)?;
            levels.insert(id, level);
        }
    }
    let mut rows = Vec::new();
    for r in summary.rows {
        let level = levels.get(&r.item_id).copied().unwrap_or(0.0);
        if level <= 0.0 {
            continue;
        }
        if r.closing_qty <= level + 1e-9 {
            rows.push(StockReorderRow {
                item_id: r.item_id,
                name: r.name,
                group_name: r.group_name,
                unit_name: r.unit_name,
                unit_decimals: r.unit_decimals,
                closing_qty: r.closing_qty,
                reorder_level: level,
                shortage: (level - r.closing_qty).max(0.0),
                closing_value: r.closing_value,
                negative: r.negative,
            });
        }
    }
    Ok(StockReorder {
        as_on: as_on.to_string(),
        rows,
    })
}

/// (group_name, effective_primary_key, nature, ledger_name, net_signed) for every ledger.
fn ledger_nets_as_on(
    conn: &Connection,
    company_id: i64,
    as_on: &str,
) -> Result<Vec<(String, Option<String>, String, String, i64)>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT g.name,
                    CASE WHEN g.is_primary = 1 THEN g.system_key ELSE pg.system_key END AS eff_key,
                    g.nature, l.name,
                    l.opening_balance + COALESCE((
                        SELECT SUM(e.amount) FROM voucher_entries e
                        JOIN vouchers v ON v.id = e.voucher_id
                        WHERE e.ledger_id = l.id AND v.date <= ?2
                    ), 0) AS net
             FROM ledgers l
             JOIN groups g ON g.id = l.group_id
             LEFT JOIN groups pg ON pg.id = g.primary_id
             WHERE l.company_id = ?1
             ORDER BY g.sort_order ASC, g.name COLLATE NOCASE, l.name COLLATE NOCASE",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, as_on], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(db_err)?);
    }
    Ok(out)
}

pub fn trial_balance(conn: &Connection, company_id: i64, as_on: &str) -> Result<TrialBalance, String> {
    if !valid_date(as_on) {
        return Err("Enter a valid date.".into());
    }
    let nets = ledger_nets_as_on(conn, company_id, as_on)?;
    let mut rows = Vec::new();
    let mut total_debit = 0i64;
    let mut total_credit = 0i64;
    for (group, _key, _nature, ledger, net) in nets {
        if net == 0 {
            continue;
        }
        if net > 0 {
            rows.push(TrialBalanceRow {
                group_name: group,
                ledger_name: ledger,
                debit: net,
                credit: 0,
            });
            total_debit += net;
        } else {
            rows.push(TrialBalanceRow {
                group_name: group,
                ledger_name: ledger,
                debit: 0,
                credit: -net,
            });
            total_credit += -net;
        }
    }
    // Ledger balances only (closing stock is a derived figure, shown in
    // Stock Summary / Balance Sheet). Any opening imbalance is plugged below.
    let diff = total_debit - total_credit;
    if diff != 0 {
        if diff > 0 {
            rows.push(TrialBalanceRow {
                group_name: "Difference in Opening Balances".into(),
                ledger_name: "Difference in Opening Balances".into(),
                debit: 0,
                credit: diff,
            });
            total_credit += diff;
        } else {
            rows.push(TrialBalanceRow {
                group_name: "Difference in Opening Balances".into(),
                ledger_name: "Difference in Opening Balances".into(),
                debit: -diff,
                credit: 0,
            });
            total_debit += -diff;
        }
    }
    Ok(TrialBalance {
        as_on: as_on.to_string(),
        rows,
        total_debit,
        total_credit,
    })
}

struct LedgerPeriod {
    group: String,
    ledger: String,
    eff_key: Option<String>,
    net: i64,
}

fn ledger_period_nets(
    conn: &Connection,
    company_id: i64,
    from: &str,
    to: &str,
) -> Result<Vec<LedgerPeriod>, String> {
    let books_from = company_books_from(conn, company_id)?;
    let include_opening = from <= books_from.as_str();
    let mut stmt = conn
        .prepare(
            "SELECT g.name, l.name,
                    CASE WHEN g.is_primary = 1 THEN g.system_key ELSE pg.system_key END AS eff_key,
                    l.opening_balance,
                    COALESCE((
                        SELECT SUM(e.amount) FROM voucher_entries e
                        JOIN vouchers v ON v.id = e.voucher_id
                        WHERE e.ledger_id = l.id AND v.date >= ?2 AND v.date <= ?3
                    ), 0) AS period
             FROM ledgers l
             JOIN groups g ON g.id = l.group_id
             LEFT JOIN groups pg ON pg.id = g.primary_id
             WHERE l.company_id = ?1
             ORDER BY g.sort_order ASC, g.name COLLATE NOCASE, l.name COLLATE NOCASE",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, from, to], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    for row in rows {
        let (group, ledger, eff_key, opening, period) = row.map_err(db_err)?;
        let net = period + if include_opening { opening } else { 0 };
        out.push(LedgerPeriod {
            group,
            ledger,
            eff_key,
            net,
        });
    }
    Ok(out)
}

pub fn profit_and_loss(conn: &Connection, company_id: i64, from: &str, to: &str) -> Result<ProfitAndLoss, String> {
    if !valid_date(from) || !valid_date(to) {
        return Err("Enter valid From and To dates.".into());
    }
    if from > to {
        return Err("From date must be on or before To date.".into());
    }
    let day_before = prev_day(conn, from);
    let opening_stock = closing_stock_value(conn, company_id, &day_before)?;
    let closing_stock = closing_stock_value(conn, company_id, to)?;
    let periods = ledger_period_nets(conn, company_id, from, to)?;

    let mut trading_debit: Vec<ReportLine> = vec![ReportLine {
        label: "Opening Stock".into(),
        amount: opening_stock,
    }];
    let mut trading_credit: Vec<ReportLine> = Vec::new();
    let mut pnl_debit: Vec<ReportLine> = Vec::new();
    let mut pnl_credit: Vec<ReportLine> = Vec::new();

    let mut sales = 0i64;
    let mut purchases = 0i64;
    let mut direct_incomes = 0i64;
    let mut direct_expenses = 0i64;
    let mut indirect_incomes = 0i64;
    let mut indirect_expenses = 0i64;

    for p in periods {
        if p.net == 0 {
            continue;
        }
        match p.eff_key.as_deref() {
            Some("sales_accounts") => {
                let credit = -p.net;
                trading_credit.push(ReportLine { label: p.ledger.clone(), amount: credit });
                sales += credit;
            }
            Some("purchase_accounts") => {
                trading_debit.push(ReportLine { label: p.ledger.clone(), amount: p.net });
                purchases += p.net;
            }
            Some("direct_expenses") => {
                trading_debit.push(ReportLine { label: p.ledger.clone(), amount: p.net });
                direct_expenses += p.net;
            }
            Some("direct_incomes") => {
                let credit = -p.net;
                trading_credit.push(ReportLine { label: p.ledger.clone(), amount: credit });
                direct_incomes += credit;
            }
            Some("indirect_expenses") => {
                pnl_debit.push(ReportLine { label: p.ledger.clone(), amount: p.net });
                indirect_expenses += p.net;
            }
            Some("indirect_incomes") => {
                let credit = -p.net;
                pnl_credit.push(ReportLine { label: p.ledger.clone(), amount: credit });
                indirect_incomes += credit;
            }
            _ => {}
        }
    }
    trading_credit.push(ReportLine {
        label: "Closing Stock".into(),
        amount: closing_stock,
    });

    let raw_debit: i64 = trading_debit.iter().map(|l| l.amount).sum();
    let raw_credit: i64 = trading_credit.iter().map(|l| l.amount).sum();
    let gross_profit = raw_credit - raw_debit;
    let (trading_debit_total, trading_credit_total);
    if gross_profit >= 0 {
        trading_debit.push(ReportLine { label: "Gross Profit c/d".into(), amount: gross_profit });
        trading_debit_total = raw_debit + gross_profit;
        trading_credit_total = raw_credit;
    } else {
        trading_credit.push(ReportLine { label: "Gross Loss c/d".into(), amount: -gross_profit });
        trading_debit_total = raw_debit;
        trading_credit_total = raw_credit - gross_profit;
    }

    if gross_profit >= 0 {
        pnl_credit.push(ReportLine { label: "Gross Profit b/d".into(), amount: gross_profit });
    } else {
        pnl_debit.push(ReportLine { label: "Gross Loss b/d".into(), amount: -gross_profit });
    }
    let raw_p_debit: i64 = pnl_debit.iter().map(|l| l.amount).sum();
    let raw_p_credit: i64 = pnl_credit.iter().map(|l| l.amount).sum();
    let net_profit = raw_p_credit - raw_p_debit;
    let (pnl_debit_total, pnl_credit_total);
    if net_profit >= 0 {
        pnl_debit.push(ReportLine { label: "Net Profit".into(), amount: net_profit });
        pnl_debit_total = raw_p_debit + net_profit;
        pnl_credit_total = raw_p_credit;
    } else {
        pnl_credit.push(ReportLine { label: "Net Loss".into(), amount: -net_profit });
        pnl_debit_total = raw_p_debit;
        pnl_credit_total = raw_p_credit - net_profit;
    }

    Ok(ProfitAndLoss {
        from: from.to_string(),
        to: to.to_string(),
        trading: PLSide {
            debit: trading_debit,
            credit: trading_credit,
            debit_total: trading_debit_total,
            credit_total: trading_credit_total,
        },
        pnl: PLSide {
            debit: pnl_debit,
            credit: pnl_credit,
            debit_total: pnl_debit_total,
            credit_total: pnl_credit_total,
        },
        gross_profit,
        net_profit,
        opening_stock,
        closing_stock,
        sales,
        purchases,
        direct_incomes,
        direct_expenses,
        indirect_incomes,
        indirect_expenses,
    })
}

struct GroupAcc {
    name: String,
    lines: Vec<ReportLine>,
    total: i64,
}

fn push_group_line(groups: &mut Vec<GroupAcc>, group: &str, label: &str, amount: i64) {
    if amount == 0 {
        return;
    }
    if let Some(g) = groups.iter_mut().find(|g| g.name == group) {
        g.total += amount;
        g.lines.push(ReportLine { label: label.to_string(), amount });
    } else {
        groups.push(GroupAcc {
            name: group.to_string(),
            lines: vec![ReportLine { label: label.to_string(), amount }],
            total: amount,
        });
    }
}

const PNL_KEYS: &[&str] = &[
    "sales_accounts",
    "purchase_accounts",
    "direct_expenses",
    "direct_incomes",
    "indirect_expenses",
    "indirect_incomes",
];

pub fn balance_sheet(conn: &Connection, company_id: i64, as_on: &str) -> Result<BalanceSheet, String> {
    if !valid_date(as_on) {
        return Err("Enter a valid date.".into());
    }
    let books_from = company_books_from(conn, company_id)?;
    let pl = profit_and_loss(conn, company_id, &books_from, as_on)?;
    let net_profit = pl.net_profit;
    let nets = ledger_nets_as_on(conn, company_id, as_on)?;

    let mut assets: Vec<GroupAcc> = Vec::new();
    let mut liabilities: Vec<GroupAcc> = Vec::new();
    for (group, eff_key, nature, ledger, net) in nets {
        if net == 0 {
            continue;
        }
        if let Some(key) = eff_key.as_deref() {
            if PNL_KEYS.contains(&key) {
                continue;
            }
        }
        if nature == "asset" {
            if net > 0 {
                push_group_line(&mut assets, &group, &ledger, net);
            } else {
                push_group_line(&mut liabilities, &group, &ledger, -net);
            }
        } else {
            // liability / equity: credit balances are negative in signed paise
            if net < 0 {
                push_group_line(&mut liabilities, &group, &ledger, -net);
            } else {
                push_group_line(&mut assets, &group, &ledger, net);
            }
        }
    }
    // Current-period profit goes to Capital Account (signed: loss reduces it).
    if net_profit != 0 {
        if let Some(g) = liabilities.iter_mut().find(|g| g.name == "Capital Account") {
            g.total += net_profit;
            g.lines.push(ReportLine { label: "Profit & Loss A/c".into(), amount: net_profit });
        } else {
            liabilities.insert(
                0,
                GroupAcc {
                    name: "Capital Account".into(),
                    lines: vec![ReportLine { label: "Profit & Loss A/c".into(), amount: net_profit }],
                    total: net_profit,
                },
            );
        }
    }
    let closing_stock = pl.closing_stock;
    if closing_stock != 0 {
        push_group_line(&mut assets, "Stock-in-Hand", "Closing Stock", closing_stock);
    }
    let mut total_assets: i64 = assets.iter().map(|g| g.total).sum();
    let mut total_liabilities: i64 = liabilities.iter().map(|g| g.total).sum();
    let diff = total_assets - total_liabilities;
    if diff > 0 {
        push_group_line(
            &mut liabilities,
            "Difference in Opening Balances",
            "Difference in Opening Balances",
            diff,
        );
    } else if diff < 0 {
        push_group_line(
            &mut assets,
            "Difference in Opening Balances",
            "Difference in Opening Balances",
            -diff,
        );
    }
    total_assets = assets.iter().map(|g| g.total).sum();
    total_liabilities = liabilities.iter().map(|g| g.total).sum();
    let to_bs = |groups: Vec<GroupAcc>| -> Vec<BSGroup> {
        groups
            .into_iter()
            .filter(|g| !g.lines.is_empty())
            .map(|g| BSGroup {
                group_name: g.name,
                lines: g.lines,
                total: g.total,
            })
            .collect()
    };
    Ok(BalanceSheet {
        as_on: as_on.to_string(),
        assets: to_bs(assets),
        liabilities: to_bs(liabilities),
        total_assets,
        total_liabilities,
        net_profit,
    })
}

pub fn ledger_report(
    conn: &Connection,
    company_id: i64,
    ledger_id: i64,
    from: &str,
    to: &str,
) -> Result<LedgerReport, String> {
    if !valid_date(from) || !valid_date(to) {
        return Err("Enter valid From and To dates.".into());
    }
    if from > to {
        return Err("From date must be on or before To date.".into());
    }
    let ledger: Option<(String, i64, String, Option<String>, i64)> = conn
        .query_row(
            "SELECT l.name, l.company_id, g.name,
                    CASE WHEN g.is_primary = 1 THEN g.system_key ELSE pg.system_key END,
                    l.opening_balance
             FROM ledgers l JOIN groups g ON g.id = l.group_id LEFT JOIN groups pg ON pg.id = g.primary_id
             WHERE l.id = ?1",
            params![ledger_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .ok();
    let (ledger_name, lc, group_name, _key, opening_balance) =
        ledger.ok_or_else(|| "Ledger not found.".to_string())?;
    if lc != company_id {
        return Err("Ledger does not belong to this company.".into());
    }
    let prior: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(e.amount), 0) FROM voucher_entries e JOIN vouchers v ON v.id = e.voucher_id
             WHERE e.ledger_id = ?1 AND v.company_id = ?2 AND v.date < ?3",
            params![ledger_id, company_id, from],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    let opening = opening_balance + prior;

    let mut stmt = conn
        .prepare(
            "SELECT v.id, v.date, v.voucher_type, v.voucher_no, v.narration, e.amount
             FROM voucher_entries e JOIN vouchers v ON v.id = e.voucher_id
             WHERE e.ledger_id = ?1 AND v.company_id = ?2 AND v.date >= ?3 AND v.date <= ?4
             ORDER BY v.date ASC, v.id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![ledger_id, company_id, from, to], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })
        .map_err(db_err)?;
    let mut running = opening;
    let mut out_rows = Vec::new();
    for row in rows {
        let (vid, date, vtype, vno, narration, amount) = row.map_err(db_err)?;
        running += amount;
        let particulars = if narration.trim().is_empty() {
            format!("{} #{}", crate::core::voucher_type_title(&vtype), vno)
        } else {
            narration
        };
        out_rows.push(LedgerReportRow {
            date,
            voucher_type: vtype,
            voucher_no: vno,
            voucher_id: vid,
            particulars,
            narration: String::new(),
            amount,
            balance: running,
        });
    }
    Ok(LedgerReport {
        ledger_id,
        ledger_name,
        group_name,
        from: from.to_string(),
        to: to.to_string(),
        opening_balance: opening,
        closing_balance: running,
        rows: out_rows,
    })
}

pub fn day_book(
    conn: &Connection,
    company_id: i64,
    from: &str,
    to: &str,
) -> Result<Vec<VoucherDetail>, String> {
    list_vouchers_range(conn, company_id, from, to)
}

// ---------------- GST reports ----------------

fn check_range(from: &str, to: &str) -> Result<(), String> {
    if !valid_date(from) || !valid_date(to) {
        return Err("Enter valid From and To dates.".into());
    }
    if from > to {
        return Err("From date must be on or before To date.".into());
    }
    Ok(())
}

fn gst_voucher_type(kind: &str) -> Result<&'static str, String> {
    match kind {
        "sales" => Ok("sales"),
        "purchase" => Ok("purchase"),
        "credit_note" | "sales_return" => Ok("sales_return"),
        "debit_note" | "purchase_return" => Ok("purchase_return"),
        _ => Err("GST report kind must be 'sales', 'purchase', 'credit_note' or 'debit_note'.".into()),
    }
}

fn net_bracket(gross: GstBracket, returns: GstBracket) -> GstBracket {
    GstBracket {
        invoices: gross.invoices,
        taxable: gross.taxable - returns.taxable,
        cgst: gross.cgst - returns.cgst,
        sgst: gross.sgst - returns.sgst,
        igst: gross.igst - returns.igst,
    }
}

pub fn gst_summary(conn: &Connection, company_id: i64, from: &str, to: &str) -> Result<GstSummary, String> {
    check_range(from, to)?;
    let exists: i64 = conn
        .query_row("SELECT COUNT(*) FROM companies WHERE id = ?1", params![company_id], |r| r.get(0))
        .map_err(db_err)?;
    if exists == 0 {
        return Err("Company not found.".into());
    }
    let bracket = |vtype: &str| -> Result<GstBracket, String> {
        conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(taxable_value), 0), COALESCE(SUM(cgst_amount), 0),
                    COALESCE(SUM(sgst_amount), 0), COALESCE(SUM(igst_amount), 0)
             FROM vouchers WHERE company_id = ?1 AND voucher_type = ?2 AND date >= ?3 AND date <= ?4",
            params![company_id, vtype, from, to],
            |r| {
                Ok(GstBracket {
                    invoices: r.get(0)?,
                    taxable: r.get(1)?,
                    cgst: r.get(2)?,
                    sgst: r.get(3)?,
                    igst: r.get(4)?,
                })
            },
        )
        .map_err(db_err)
    };
    let sales = bracket("sales")?;
    let sales_returns = bracket("sales_return")?;
    let purchases = bracket("purchase")?;
    let purchase_returns = bracket("purchase_return")?;
    let outward = net_bracket(sales, sales_returns);
    let inward = net_bracket(purchases, purchase_returns);
    let rate_rows = |normal: &str, ret: &str| -> Result<Vec<GstRateRow>, String> {
        let mut stmt = conn
            .prepare(
                "SELECT vi.gst_rate,
                        COALESCE(SUM(CASE WHEN v.voucher_type = ?2 THEN vi.amount ELSE -vi.amount END), 0),
                        COALESCE(SUM(CASE WHEN v.voucher_type = ?2 THEN vi.cgst_amount ELSE -vi.cgst_amount END), 0),
                        COALESCE(SUM(CASE WHEN v.voucher_type = ?2 THEN vi.sgst_amount ELSE -vi.sgst_amount END), 0),
                        COALESCE(SUM(CASE WHEN v.voucher_type = ?2 THEN vi.igst_amount ELSE -vi.igst_amount END), 0)
                 FROM voucher_items vi JOIN vouchers v ON v.id = vi.voucher_id
                 WHERE v.company_id = ?1 AND v.voucher_type IN (?2, ?3)
                   AND v.date >= ?4 AND v.date <= ?5
                 GROUP BY vi.gst_rate ORDER BY vi.gst_rate ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![company_id, normal, ret, from, to], |r| {
                Ok(GstRateRow {
                    gst_rate: r.get(0)?,
                    taxable: r.get(1)?,
                    cgst: r.get(2)?,
                    sgst: r.get(3)?,
                    igst: r.get(4)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(db_err)?);
        }
        Ok(out)
    };
    Ok(GstSummary {
        from: from.to_string(),
        to: to.to_string(),
        net_cgst: outward.cgst - inward.cgst,
        net_sgst: outward.sgst - inward.sgst,
        net_igst: outward.igst - inward.igst,
        outward_rates: rate_rows("sales", "sales_return")?,
        inward_rates: rate_rows("purchase", "purchase_return")?,
        outward,
        inward,
        outward_returns: sales_returns,
        inward_returns: purchase_returns,
    })
}

pub fn gst_register(
    conn: &Connection,
    company_id: i64,
    from: &str,
    to: &str,
    kind: &str,
) -> Result<GstRegister, String> {
    check_range(from, to)?;
    let vtype = gst_voucher_type(kind)?;
    let mut stmt = conn
        .prepare(
            "SELECT v.id, v.voucher_type, v.voucher_no, v.date, COALESCE(l.name, ''),
                    COALESCE(l.gstin, ''),
                    CASE WHEN COALESCE(l.state, '') = '' THEN COALESCE(c.state, '') ELSE l.state END,
                    v.is_interstate, v.taxable_value, v.cgst_amount, v.sgst_amount, v.igst_amount
             FROM vouchers v
             LEFT JOIN ledgers l ON l.id = v.party_ledger_id
             JOIN companies c ON c.id = v.company_id
             WHERE v.company_id = ?1 AND v.voucher_type = ?2 AND v.date >= ?3 AND v.date <= ?4
             ORDER BY v.date ASC, v.id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![company_id, vtype, from, to], |r| {
            let interstate: i64 = r.get(7)?;
            let taxable: i64 = r.get(8)?;
            let cgst: i64 = r.get(9)?;
            let sgst: i64 = r.get(10)?;
            let igst: i64 = r.get(11)?;
            Ok(GstRegisterRow {
                voucher_id: r.get(0)?,
                voucher_type: r.get(1)?,
                voucher_no: r.get(2)?,
                date: r.get(3)?,
                party_name: r.get(4)?,
                party_gstin: r.get(5)?,
                place_of_supply: r.get(6)?,
                interstate: interstate != 0,
                taxable,
                cgst,
                sgst,
                igst,
                total: taxable + cgst + sgst + igst,
            })
        })
        .map_err(db_err)?;
    let mut out = Vec::new();
    let mut t_taxable = 0i64;
    let mut t_cgst = 0i64;
    let mut t_sgst = 0i64;
    let mut t_igst = 0i64;
    let mut t_invoice = 0i64;
    for row in rows {
        let row = row.map_err(db_err)?;
        t_taxable += row.taxable;
        t_cgst += row.cgst;
        t_sgst += row.sgst;
        t_igst += row.igst;
        t_invoice += row.total;
        out.push(row);
    }
    Ok(GstRegister {
        kind: kind.to_string(),
        from: from.to_string(),
        to: to.to_string(),
        rows: out,
        total_taxable: t_taxable,
        total_cgst: t_cgst,
        total_sgst: t_sgst,
        total_igst: t_igst,
        total_invoice: t_invoice,
    })
}

pub fn hsn_summary(
    conn: &Connection,
    company_id: i64,
    from: &str,
    to: &str,
    kind: &str,
) -> Result<HsnSummary, String> {
    check_range(from, to)?;
    let vtype = gst_voucher_type(kind)?;
    let only_returns = matches!(kind, "credit_note" | "debit_note" | "sales_return" | "purchase_return");
    let mut out: Vec<HsnRow> = Vec::new();
    let mut t_taxable = 0i64;
    let mut t_cgst = 0i64;
    let mut t_sgst = 0i64;
    let mut t_igst = 0i64;
    if only_returns {
        let mut stmt = conn
            .prepare(
                "SELECT COALESCE(vi.hsn, ''), vi.gst_rate, COALESCE(u.name, ''),
                        COALESCE(SUM(vi.qty), 0), COALESCE(SUM(vi.amount), 0),
                        COALESCE(SUM(vi.cgst_amount), 0), COALESCE(SUM(vi.sgst_amount), 0),
                        COALESCE(SUM(vi.igst_amount), 0)
                 FROM voucher_items vi
                 JOIN vouchers v ON v.id = vi.voucher_id
                 JOIN stock_items si ON si.id = vi.item_id
                 JOIN units u ON u.id = si.unit_id
                 WHERE v.company_id = ?1 AND v.voucher_type = ?2 AND v.date >= ?3 AND v.date <= ?4
                 GROUP BY vi.hsn, vi.gst_rate, u.name
                 ORDER BY vi.hsn ASC, vi.gst_rate ASC, u.name ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![company_id, vtype, from, to], |r| {
                Ok(HsnRow {
                    hsn: r.get(0)?,
                    gst_rate: r.get(1)?,
                    unit: r.get(2)?,
                    qty: r.get(3)?,
                    taxable: r.get(4)?,
                    cgst: r.get(5)?,
                    sgst: r.get(6)?,
                    igst: r.get(7)?,
                })
            })
            .map_err(db_err)?;
        for row in rows {
            let row = row.map_err(db_err)?;
            t_taxable += row.taxable;
            t_cgst += row.cgst;
            t_sgst += row.sgst;
            t_igst += row.igst;
            out.push(row);
        }
    } else {
        let return_type = if vtype == "sales" { "sales_return" } else { "purchase_return" };
        let mut stmt = conn
            .prepare(
                "SELECT COALESCE(vi.hsn, ''), vi.gst_rate, COALESCE(u.name, ''),
                        COALESCE(SUM(CASE WHEN v.voucher_type = ?2 THEN vi.qty ELSE -vi.qty END), 0),
                        COALESCE(SUM(CASE WHEN v.voucher_type = ?2 THEN vi.amount ELSE -vi.amount END), 0),
                        COALESCE(SUM(CASE WHEN v.voucher_type = ?2 THEN vi.cgst_amount ELSE -vi.cgst_amount END), 0),
                        COALESCE(SUM(CASE WHEN v.voucher_type = ?2 THEN vi.sgst_amount ELSE -vi.sgst_amount END), 0),
                        COALESCE(SUM(CASE WHEN v.voucher_type = ?2 THEN vi.igst_amount ELSE -vi.igst_amount END), 0)
                 FROM voucher_items vi
                 JOIN vouchers v ON v.id = vi.voucher_id
                 JOIN stock_items si ON si.id = vi.item_id
                 JOIN units u ON u.id = si.unit_id
                 WHERE v.company_id = ?1 AND v.voucher_type IN (?2, ?3) AND v.date >= ?4 AND v.date <= ?5
                 GROUP BY vi.hsn, vi.gst_rate, u.name
                 ORDER BY vi.hsn ASC, vi.gst_rate ASC, u.name ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![company_id, vtype, return_type, from, to], |r| {
                Ok(HsnRow {
                    hsn: r.get(0)?,
                    gst_rate: r.get(1)?,
                    unit: r.get(2)?,
                    qty: r.get(3)?,
                    taxable: r.get(4)?,
                    cgst: r.get(5)?,
                    sgst: r.get(6)?,
                    igst: r.get(7)?,
                })
            })
            .map_err(db_err)?;
        for row in rows {
            let row = row.map_err(db_err)?;
            t_taxable += row.taxable;
            t_cgst += row.cgst;
            t_sgst += row.sgst;
            t_igst += row.igst;
            out.push(row);
        }
    }
    Ok(HsnSummary {
        kind: kind.to_string(),
        from: from.to_string(),
        to: to.to_string(),
        rows: out,
        total_taxable: t_taxable,
        total_cgst: t_cgst,
        total_sgst: t_sgst,
        total_igst: t_igst,
    })
}

// ---------------- Outstanding and ageing ----------------

/// Days since 1970-01-01 for a valid YYYY-MM-DD date.
/// Used for bill ageing so large reports do not run one SQL date query per bill.
fn date_ordinal(date: &str) -> Option<i64> {
    if !valid_date(date) {
        return None;
    }
    let y: i64 = date[0..4].parse().ok()?;
    let m: i64 = date[5..7].parse().ok()?;
    let d: i64 = date[8..10].parse().ok()?;
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

fn days_between(from: &str, to: &str) -> i64 {
    match (date_ordinal(from), date_ordinal(to)) {
        (Some(a), Some(b)) => b - a,
        _ => 0,
    }
}

pub fn outstanding(
    conn: &Connection,
    company_id: i64,
    as_on: &str,
    kind: &str,
) -> Result<OutstandingReport, String> {
    if !valid_date(as_on) {
        return Err("Enter a valid date (YYYY-MM-DD).".into());
    }
    let bill_type = match kind {
        "receivable" => "sales",
        "payable" => "purchase",
        _ => return Err("Unknown outstanding kind.".into()),
    };
    let mut stmt = conn
        .prepare(
            "SELECT v.id, v.voucher_type, v.voucher_no, v.date, v.party_ledger_id, COALESCE(l.name, ''), v.due_date, COALESCE(l.interest_rate, 0), COALESCE(l.interest_grace_days, 0)
             FROM vouchers v LEFT JOIN ledgers l ON l.id = v.party_ledger_id
             WHERE v.company_id = ?1 AND v.voucher_type = ?2
               AND v.party_ledger_id IS NOT NULL AND v.date <= ?3
             ORDER BY l.name COLLATE NOCASE, v.date ASC, v.voucher_no ASC",
        )
        .map_err(db_err)?;
    let bills = stmt
        .query_map(params![company_id, bill_type, as_on], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, i64>(8)?,
            ))
        })
        .map_err(db_err)?;
    let mut heads: Vec<(i64, String, i64, String, i64, String, String, i64, i64)> = Vec::new();
    for b in bills {
        heads.push(b.map_err(db_err)?);
    }
    let mut rows = Vec::new();
    let mut total_out: i64 = 0;
    let mut total_interest: i64 = 0;
    // Load the bill amounts, returns and allocations in bulk instead of 3 queries per bill.
    let mut bill_totals: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT e.voucher_id, COALESCE(SUM(e.amount), 0)
                 FROM vouchers v CROSS JOIN voucher_entries e INDEXED BY idx_entries_voucher ON e.voucher_id = v.id
                 WHERE v.company_id = ?1 AND v.voucher_type = ?2
                   AND v.party_ledger_id IS NOT NULL AND v.date <= ?3
                   AND e.ledger_id = v.party_ledger_id
                 GROUP BY e.voucher_id",
            )
            .map_err(db_err)?;
        let raw = stmt
            .query_map(params![company_id, bill_type, as_on], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
            })
            .map_err(db_err)?;
        for row in raw {
            let (id, total) = row.map_err(db_err)?;
            bill_totals.insert(id, total.abs());
        }
    }
    let mut bill_returns: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT v.ref_voucher_id, COALESCE(SUM(ABS(e.amount)), 0)
                 FROM vouchers v
                 CROSS JOIN vouchers b ON b.id = v.ref_voucher_id
                 CROSS JOIN voucher_entries e INDEXED BY idx_entries_voucher ON e.voucher_id = v.id
                 WHERE v.ref_voucher_id IS NOT NULL
                   AND b.company_id = ?1 AND b.voucher_type = ?2
                   AND b.party_ledger_id IS NOT NULL AND v.date <= ?3
                   AND e.ledger_id = b.party_ledger_id
                 GROUP BY v.ref_voucher_id",
            )
            .map_err(db_err)?;
        let raw = stmt
            .query_map(params![company_id, bill_type, as_on], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
            })
            .map_err(db_err)?;
        for row in raw {
            let (id, amount) = row.map_err(db_err)?;
            bill_returns.insert(id, amount);
        }
    }
    let mut bill_allocated: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT ba.bill_voucher_id, COALESCE(SUM(ba.amount), 0)
                 FROM bill_allocations ba JOIN vouchers v ON v.id = ba.voucher_id
                 WHERE v.date <= ?1
                 GROUP BY ba.bill_voucher_id",
            )
            .map_err(db_err)?;
        let raw = stmt
            .query_map(params![as_on], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
            .map_err(db_err)?;
        for row in raw {
            let (id, amount) = row.map_err(db_err)?;
            bill_allocated.insert(id, amount);
        }
    }
    for (bill_id, voucher_type, voucher_no, bill_date, party_id, party_name, raw_due, rate, grace_days) in heads {
        let due_date = if raw_due.is_empty() {
            bill_date.clone()
        } else {
            raw_due
        };
        let total = bill_totals.get(&bill_id).copied().unwrap_or(0);
        let returns = bill_returns.get(&bill_id).copied().unwrap_or(0);
        let allocated = bill_allocated.get(&bill_id).copied().unwrap_or(0);
        let outstanding = total - returns - allocated;
        if outstanding <= 0 {
            continue;
        }
        let days: i64 = days_between(&bill_date, as_on);
        let bucket = if days <= 30 {
            "0-30"
        } else if days <= 60 {
            "31-60"
        } else if days <= 90 {
            "61-90"
        } else {
            ">90"
        };
        let overdue_raw: i64 = days_between(&due_date, as_on);
        let overdue_days = overdue_raw.max(0);
        // Interest starts after the grace days. Simple interest, 365-day year.
        let interest_days = (overdue_days - grace_days).max(0);
        let interest = if interest_days > 0 && rate > 0 && outstanding > 0 {
            ((outstanding as i128 * rate as i128 * interest_days as i128 + 1_825_000) / 3_650_000) as i64
        } else {
            0
        };
        total_out += outstanding;
        total_interest += interest;
        rows.push(OutstandingRow {
            party_ledger_id: party_id,
            party_name,
            bill_voucher_id: bill_id,
            bill_voucher_type: voucher_type,
            bill_voucher_no: voucher_no,
            bill_date,
            due_date,
            total,
            returns,
            allocated,
            outstanding,
            days,
            bucket: bucket.to_string(),
            overdue_days,
            interest_rate: rate,
            interest,
        });
    }
    Ok(OutstandingReport {
        kind: kind.to_string(),
        as_on: as_on.to_string(),
        rows,
        total: total_out,
        total_interest,
    })
}

// ---------------- Bank reconciliation ----------------

pub fn bank_reconciliation(
    conn: &Connection,
    company_id: i64,
    ledger_id: i64,
    as_on: &str,
) -> Result<BankReconReport, String> {
    if !valid_date(as_on) {
        return Err("Enter a valid date (YYYY-MM-DD).".into());
    }
    let led = core::get_ledger(conn, ledger_id)
        .map_err(|_| "Ledger not found in this company.".to_string())?;
    if led.company_id != company_id {
        return Err("Ledger not found in this company.".into());
    }
    if !led.is_bank {
        return Err("Select a bank ledger.".into());
    }
    let mut stmt = conn
        .prepare(
            "SELECT e.id, v.id, v.voucher_type, v.voucher_no, v.date, v.narration, e.amount, e.reconciled, e.cleared_date
             FROM voucher_entries e JOIN vouchers v ON v.id = e.voucher_id
             WHERE v.company_id = ?1 AND e.ledger_id = ?2 AND v.date <= ?3
             ORDER BY v.date ASC, v.id ASC, e.position ASC, e.id ASC",
        )
        .map_err(db_err)?;
    let raw = stmt
        .query_map(params![company_id, ledger_id, as_on], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, String>(8)?,
            ))
        })
        .map_err(db_err)?;
    let mut bases = Vec::new();
    for row in raw {
        bases.push(row.map_err(db_err)?);
    }
    let mut pstmt = conn
        .prepare(
            "SELECT l.name FROM voucher_entries e JOIN ledgers l ON l.id = e.ledger_id
             WHERE e.voucher_id = ?1 AND e.ledger_id <> ?2 ORDER BY e.position ASC, e.id ASC",
        )
        .map_err(db_err)?;
    let mut rows = Vec::new();
    let mut book = led.opening_balance;
    let mut cleared_sum = led.opening_balance;
    for (entry_id, voucher_id, voucher_type, voucher_no, date, narration, amount, reconciled, cleared_date) in bases {
        let names: Vec<String> = pstmt
            .query_map(params![voucher_id, ledger_id], |r| r.get::<_, String>(0))
            .map_err(db_err)?
            .collect::<rusqlite::Result<Vec<String>>>()
            .map_err(db_err)?;
        let particulars = names.join(", ");
        book += amount;
        let rec = reconciled != 0 && !cleared_date.is_empty();
        if rec && cleared_date.as_str() <= as_on {
            cleared_sum += amount;
        }
        rows.push(BankReconRow {
            entry_id,
            voucher_id,
            voucher_type,
            voucher_no,
            date,
            particulars,
            narration,
            amount,
            reconciled: rec,
            cleared_date: if rec { cleared_date } else { String::new() },
        });
    }
    Ok(BankReconReport {
        ledger_id,
        ledger_name: led.name,
        as_on: as_on.to_string(),
        opening_balance: led.opening_balance,
        book_balance: book,
        cleared_balance: cleared_sum,
        uncleared_total: book - cleared_sum,
        rows,
    })
}

// ---------------- Party statement and outstanding summary ----------------

pub fn party_statement(
    conn: &Connection,
    company_id: i64,
    ledger_id: i64,
    from: &str,
    to: &str,
) -> Result<PartyStatement, String> {
    if !valid_date(from) || !valid_date(to) {
        return Err("Enter valid From and To dates.".into());
    }
    if from > to {
        return Err("From date must be on or before To date.".into());
    }
    let ledger: Option<(String, i64, String, i64, String, String, String)> = conn
        .query_row(
            "SELECT l.name, l.company_id, g.name, l.opening_balance, l.address, l.gstin, l.state
             FROM ledgers l JOIN groups g ON g.id = l.group_id WHERE l.id = ?1",
            params![ledger_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .optional()
        .map_err(db_err)?;
    let (ledger_name, lc, group_name, opening_balance, address, gstin, state) =
        ledger.ok_or_else(|| "Ledger not found.".to_string())?;
    if lc != company_id {
        return Err("Ledger does not belong to this company.".into());
    }
    let prior: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(e.amount), 0) FROM voucher_entries e JOIN vouchers v ON v.id = e.voucher_id
             WHERE e.ledger_id = ?1 AND v.company_id = ?2 AND v.date < ?3",
            params![ledger_id, company_id, from],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    let opening = opening_balance + prior;
    let mut stmt = conn
        .prepare(
            "SELECT v.id, v.date, v.voucher_type, v.voucher_no, e.amount
             FROM voucher_entries e JOIN vouchers v ON v.id = e.voucher_id
             WHERE e.ledger_id = ?1 AND v.company_id = ?2 AND v.date >= ?3 AND v.date <= ?4
             ORDER BY v.date ASC, v.id ASC, e.position ASC, e.id ASC",
        )
        .map_err(db_err)?;
    let rows = stmt
        .query_map(params![ledger_id, company_id, from, to], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })
        .map_err(db_err)?;
    let mut running = opening;
    let mut out_rows = Vec::new();
    for row in rows {
        let (vid, date, vtype, vno, amount) = row.map_err(db_err)?;
        running += amount;
        let mut names: Vec<String> = Vec::new();
        {
            let mut stmt2 = conn
                .prepare(
                    "SELECT l.name FROM voucher_entries e JOIN ledgers l ON l.id = e.ledger_id
                     WHERE e.voucher_id = ?1 AND e.ledger_id <> ?2
                     ORDER BY e.position ASC, e.id ASC",
                )
                .map_err(db_err)?;
            let other = stmt2
                .query_map(params![vid, ledger_id], |r| r.get::<_, String>(0))
                .map_err(db_err)?;
            for n in other {
                names.push(n.map_err(db_err)?);
            }
        }
        let particulars = if names.is_empty() {
            format!("{} #{}", crate::core::voucher_type_title(&vtype), vno)
        } else {
            names.join(", ")
        };
        out_rows.push(PartyStatementRow {
            date,
            voucher_type: vtype,
            voucher_no: vno,
            voucher_id: vid,
            particulars,
            amount,
            balance: running,
        });
    }
    Ok(PartyStatement {
        ledger_id,
        ledger_name,
        group_name,
        address,
        gstin,
        state,
        from: from.to_string(),
        to: to.to_string(),
        opening_balance: opening,
        closing_balance: running,
        rows: out_rows,
    })
}

pub fn outstanding_summary(
    conn: &Connection,
    company_id: i64,
    as_on: &str,
    kind: &str,
) -> Result<OutstandingSummary, String> {
    let report = outstanding(conn, company_id, as_on, kind)?;
    let mut rows: Vec<OutstandingSummaryRow> = Vec::new();
    for bill in &report.rows {
        let overdue = if bill.overdue_days > 0 {
            bill.outstanding
        } else {
            0
        };
        if let Some(existing) = rows.iter_mut().find(|r| r.party_ledger_id == bill.party_ledger_id) {
            existing.bills += 1;
            existing.total_outstanding += bill.outstanding;
            existing.overdue_amount += overdue;
            existing.interest += bill.interest;
        } else {
            rows.push(OutstandingSummaryRow {
                party_ledger_id: bill.party_ledger_id,
                party_name: bill.party_name.clone(),
                bills: 1,
                total_outstanding: bill.outstanding,
                overdue_amount: overdue,
                interest: bill.interest,
            });
        }
    }
    let total_outstanding = rows.iter().map(|r| r.total_outstanding).sum();
    let total_overdue = rows.iter().map(|r| r.overdue_amount).sum();
    let total_interest = rows.iter().map(|r| r.interest).sum();
    Ok(OutstandingSummary {
        kind: kind.to_string(),
        as_on: as_on.to_string(),
        rows,
        total_outstanding,
        total_overdue,
        total_interest,
    })
}


/// Cost of consuming `qty` from the closing layers of one item up to `as_on`.
/// Used when a manufacturing journal is saved, so the produced stock carries
/// the component cost.
pub fn preview_consume_cost(
    conn: &Connection,
    company_id: i64,
    item_id: i64,
    as_on: &str,
    exclude_voucher_id: Option<i64>,
    qty: f64,
    batch_no: Option<&str>,
) -> Result<i64, String> {
    let base = stock_items_base(conn, company_id)?
        .into_iter()
        .find(|i| i.id == item_id)
        .ok_or_else(|| "Select a stock item of this company.".to_string())?;
    let mut full = value_item_full(conn, &base, as_on, exclude_voucher_id)?;
    let only = if base.track_batches {
        batch_no.filter(|b| !b.is_empty())
    } else {
        None
    };
    let used = consume_layers(&mut full.layers, qty, full.last_rate, only);
    Ok(round_paise(used.iter().map(|(_, c)| *c).sum()))
}

// ---------------- Phase 7: GST working files and exceptions ----------------

fn rupees(p: i64) -> f64 {
    (p as f64) / 100.0
}

pub fn gstr1_working_file(
    conn: &Connection,
    company_id: i64,
    from: &str,
    to: &str,
) -> Result<Gstr1Report, String> {
    check_range(from, to)?;
    let company = core::get_company(conn, company_id)?;
    let summary = gst_summary(conn, company_id, from, to)?;

    let mut b2b: Vec<Gstr1Invoice> = Vec::new();
    let mut b2c_map: std::collections::BTreeMap<(String, i64), Gstr1B2cRow> =
        std::collections::BTreeMap::new();

    let mut stmt = conn
        .prepare(
            "SELECT v.id, v.voucher_no,
                    COALESCE((SELECT prefix FROM voucher_prefixes vp WHERE vp.company_id = v.company_id AND vp.voucher_type = v.voucher_type), ''),
                    v.date, COALESCE(l.name, ''), COALESCE(l.gstin, ''),
                    CASE WHEN COALESCE(l.state, '') = '' THEN COALESCE(c.state, '') ELSE l.state END,
                    v.taxable_value, v.cgst_amount, v.sgst_amount, v.igst_amount,
                    COALESCE((SELECT SUM(e.amount) FROM voucher_entries e WHERE e.voucher_id = v.id AND e.amount > 0), 0)
             FROM vouchers v
             LEFT JOIN ledgers l ON l.id = v.party_ledger_id
             JOIN companies c ON c.id = v.company_id
             WHERE v.company_id = ?1 AND v.voucher_type = 'sales' AND v.date >= ?2 AND v.date <= ?3
             ORDER BY v.date ASC, v.id ASC",
        )
        .map_err(db_err)?;
    let sales_rows: Vec<(i64, i64, String, String, String, String, String, i64, i64, i64, i64, i64)> = stmt
        .query_map(params![company_id, from, to], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
                r.get(10)?,
                r.get(11)?,
            ))
        })
        .map_err(db_err)?
        .filter_map(|r| r.ok())
        .collect();

    for (vid, vno, prefix, date, party, gstin, pos, taxable, cgst, sgst, igst, total) in sales_rows {
        let invoice_no = format!("{}{}", prefix, vno);
        if gstin.trim().is_empty() {
            // B2C: aggregate item lines by place of supply and GST rate.
            let mut ist = conn
                .prepare(
                    "SELECT vi.gst_rate, vi.amount, vi.cgst_amount, vi.sgst_amount, vi.igst_amount
                     FROM voucher_items vi WHERE vi.voucher_id = ?1 ORDER BY vi.position, vi.id",
                )
                .map_err(db_err)?;
            let item_rows: Vec<(f64, i64, i64, i64, i64)> = ist
                .query_map(params![vid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
                .map_err(db_err)?
                .filter_map(|r| r.ok())
                .collect();
            if item_rows.is_empty() {
                let key = (pos.clone(), -1);
                let row = b2c_map.entry(key).or_insert_with(|| Gstr1B2cRow {
                    place_of_supply: pos.clone(),
                    gst_rate: 0.0,
                    taxable_value: 0,
                    cgst: 0,
                    sgst: 0,
                    igst: 0,
                });
                row.taxable_value += taxable;
                row.cgst += cgst;
                row.sgst += sgst;
                row.igst += igst;
            } else {
                for (rate, amount, c, s, i) in item_rows {
                    let key = (pos.clone(), (rate * 100.0).round() as i64);
                    let row = b2c_map.entry(key).or_insert_with(|| Gstr1B2cRow {
                        place_of_supply: pos.clone(),
                        gst_rate: rate,
                        taxable_value: 0,
                        cgst: 0,
                        sgst: 0,
                        igst: 0,
                    });
                    row.taxable_value += amount;
                    row.cgst += c;
                    row.sgst += s;
                    row.igst += i;
                }
            }
            continue;
        }
        let mut ist = conn
            .prepare(
                "SELECT COALESCE(vi.hsn, ''), si.name, vi.qty, COALESCE(u.name, ''), vi.rate, vi.gst_rate,
                        vi.amount, vi.cgst_amount, vi.sgst_amount, vi.igst_amount
                 FROM voucher_items vi
                 JOIN stock_items si ON si.id = vi.item_id
                 JOIN units u ON u.id = si.unit_id
                 WHERE vi.voucher_id = ?1 ORDER BY vi.position, vi.id",
            )
            .map_err(db_err)?;
        let items: Vec<Gstr1Item> = ist
            .query_map(params![vid], |r| {
                Ok(Gstr1Item {
                    hsn: r.get(0)?,
                    item_name: r.get(1)?,
                    qty: r.get(2)?,
                    unit: r.get(3)?,
                    rate: r.get(4)?,
                    gst_rate: r.get(5)?,
                    taxable_value: r.get(6)?,
                    cgst: r.get(7)?,
                    sgst: r.get(8)?,
                    igst: r.get(9)?,
                })
            })
            .map_err(db_err)?
            .filter_map(|r| r.ok())
            .collect();
        b2b.push(Gstr1Invoice {
            voucher_id: vid,
            voucher_type: "sales".into(),
            invoice_no,
            invoice_date: date,
            party_gstin: gstin,
            party_name: party,
            place_of_supply: pos,
            taxable_value: taxable,
            cgst,
            sgst,
            igst,
            total,
            items,
        });
    }
    let b2c: Vec<Gstr1B2cRow> = b2c_map.into_values().collect();

    let mut notes_stmt = conn
        .prepare(
            "SELECT v.id, v.voucher_type,
                    COALESCE((SELECT prefix FROM voucher_prefixes vp WHERE vp.company_id = v.company_id AND vp.voucher_type = v.voucher_type), ''),
                    v.voucher_no, v.date,
                    COALESCE(l.name, ''), COALESCE(l.gstin, ''),
                    CASE WHEN COALESCE(l.state, '') = '' THEN COALESCE(c.state, '') ELSE l.state END,
                    v.taxable_value, v.cgst_amount, v.sgst_amount, v.igst_amount,
                    COALESCE((SELECT SUM(e.amount) FROM voucher_entries e WHERE e.voucher_id = v.id AND e.amount > 0), 0),
                    COALESCE((SELECT prefix FROM voucher_prefixes vp WHERE vp.company_id = rv.company_id AND vp.voucher_type = rv.voucher_type), '')
                        || COALESCE(CAST(rv.voucher_no AS TEXT), '')
             FROM vouchers v
             LEFT JOIN ledgers l ON l.id = v.party_ledger_id
             JOIN companies c ON c.id = v.company_id
             LEFT JOIN vouchers rv ON rv.id = v.ref_voucher_id
             WHERE v.company_id = ?1 AND v.voucher_type IN ('sales_return', 'purchase_return')
               AND v.date >= ?2 AND v.date <= ?3
             ORDER BY v.date ASC, v.id ASC",
        )
        .map_err(db_err)?;
    let mut credit_notes: Vec<Gstr1NoteRow> = Vec::new();
    let mut debit_notes: Vec<Gstr1NoteRow> = Vec::new();
    let note_rows = notes_stmt
        .query_map(params![company_id, from, to], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, i64>(8)?,
                r.get::<_, i64>(9)?,
                r.get::<_, i64>(10)?,
                r.get::<_, i64>(11)?,
                r.get::<_, i64>(12)?,
                r.get::<_, String>(13)?,
            ))
        })
        .map_err(db_err)?;
    for row in note_rows {
        let row = row.map_err(db_err)?;
        let is_credit = row.1 == "sales_return";
        let note = Gstr1NoteRow {
            voucher_id: row.0,
            note_type: if is_credit { "credit".into() } else { "debit".into() },
            note_no: format!("{}{}", row.2, row.3),
            note_date: row.4,
            party_name: row.5,
            party_gstin: row.6,
            place_of_supply: row.7,
            taxable_value: row.8,
            cgst: row.9,
            sgst: row.10,
            igst: row.11,
            total: row.12,
            original_invoice_no: row.13,
        };
        if is_credit {
            credit_notes.push(note);
        } else {
            debit_notes.push(note);
        }
    }

    let hsn_src = hsn_summary(conn, company_id, from, to, "sales")?;
    let hsn: Vec<Gstr1HsnRow> = hsn_src
        .rows
        .into_iter()
        .map(|h| Gstr1HsnRow {
            hsn: h.hsn,
            unit: h.unit,
            qty: h.qty,
            gst_rate: h.gst_rate,
            taxable_value: h.taxable,
            cgst: h.cgst,
            sgst: h.sgst,
            igst: h.igst,
        })
        .collect();

    let gross_taxable = summary.outward.taxable + summary.outward_returns.taxable;
    let gross_cgst = summary.outward.cgst + summary.outward_returns.cgst;
    let gross_sgst = summary.outward.sgst + summary.outward_returns.sgst;
    let gross_igst = summary.outward.igst + summary.outward_returns.igst;
    Ok(Gstr1Report {
        company_name: company.name,
        gstin: company.gstin,
        from: from.to_string(),
        to: to.to_string(),
        b2b,
        b2c,
        credit_notes,
        debit_notes,
        hsn,
        gross_taxable,
        gross_cgst,
        gross_sgst,
        gross_igst,
        returns_taxable: summary.outward_returns.taxable,
        returns_cgst: summary.outward_returns.cgst,
        returns_sgst: summary.outward_returns.sgst,
        returns_igst: summary.outward_returns.igst,
        net_taxable: summary.outward.taxable,
        net_cgst: summary.outward.cgst,
        net_sgst: summary.outward.sgst,
        net_igst: summary.outward.igst,
    })
}

pub fn gstr1_json(report: &Gstr1Report) -> String {
    let b2b: Vec<serde_json::Value> = report
        .b2b
        .iter()
        .map(|inv| {
            let items: Vec<serde_json::Value> = inv
                .items
                .iter()
                .map(|it| {
                    serde_json::json!({
                        "hsn": it.hsn,
                        "description": it.item_name,
                        "qty": it.qty,
                        "unit": it.unit,
                        "rate": rupees(it.rate),
                        "gst_rate": it.gst_rate,
                        "taxable_value": rupees(it.taxable_value),
                        "cgst": rupees(it.cgst),
                        "sgst": rupees(it.sgst),
                        "igst": rupees(it.igst)
                    })
                })
                .collect();
            serde_json::json!({
                "invoice_no": inv.invoice_no,
                "invoice_date": inv.invoice_date,
                "recipient_gstin": inv.party_gstin,
                "recipient_name": inv.party_name,
                "place_of_supply": inv.place_of_supply,
                "taxable_value": rupees(inv.taxable_value),
                "cgst": rupees(inv.cgst),
                "sgst": rupees(inv.sgst),
                "igst": rupees(inv.igst),
                "invoice_value": rupees(inv.total),
                "items": items
            })
        })
        .collect();
    let b2c: Vec<serde_json::Value> = report
        .b2c
        .iter()
        .map(|r| {
            serde_json::json!({
                "place_of_supply": r.place_of_supply,
                "gst_rate": r.gst_rate,
                "taxable_value": rupees(r.taxable_value),
                "cgst": rupees(r.cgst),
                "sgst": rupees(r.sgst),
                "igst": rupees(r.igst)
            })
        })
        .collect();
    let notes: Vec<serde_json::Value> = report
        .credit_notes
        .iter()
        .chain(report.debit_notes.iter())
        .map(|n| {
            serde_json::json!({
                "note_type": n.note_type,
                "note_no": n.note_no,
                "note_date": n.note_date,
                "party_gstin": n.party_gstin,
                "party_name": n.party_name,
                "original_invoice_no": n.original_invoice_no,
                "place_of_supply": n.place_of_supply,
                "taxable_value": rupees(n.taxable_value),
                "cgst": rupees(n.cgst),
                "sgst": rupees(n.sgst),
                "igst": rupees(n.igst),
                "total": rupees(n.total)
            })
        })
        .collect();
    let hsn: Vec<serde_json::Value> = report
        .hsn
        .iter()
        .map(|h| {
            serde_json::json!({
                "hsn": h.hsn,
                "unit": h.unit,
                "qty": h.qty,
                "gst_rate": h.gst_rate,
                "taxable_value": rupees(h.taxable_value),
                "cgst": rupees(h.cgst),
                "sgst": rupees(h.sgst),
                "igst": rupees(h.igst)
            })
        })
        .collect();
    let doc = serde_json::json!({
        "file_type": "GSTR-1 working file",
        "gstin": report.gstin,
        "legal_name": report.company_name,
        "period": { "from": report.from, "to": report.to },
        "b2b": b2b,
        "b2c": b2c,
        "credit_debit_notes": notes,
        "hsn": hsn,
        "summary": {
            "gross_taxable": rupees(report.gross_taxable),
            "gross_cgst": rupees(report.gross_cgst),
            "gross_sgst": rupees(report.gross_sgst),
            "gross_igst": rupees(report.gross_igst),
            "returns_taxable": rupees(report.returns_taxable),
            "returns_cgst": rupees(report.returns_cgst),
            "returns_sgst": rupees(report.returns_sgst),
            "returns_igst": rupees(report.returns_igst),
            "net_taxable": rupees(report.net_taxable),
            "net_cgst": rupees(report.net_cgst),
            "net_sgst": rupees(report.net_sgst),
            "net_igst": rupees(report.net_igst)
        }
    });
    serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".to_string())
}

pub fn gstr3b_summary(
    conn: &Connection,
    company_id: i64,
    from: &str,
    to: &str,
) -> Result<Gstr3bSummary, String> {
    check_range(from, to)?;
    let g = gst_summary(conn, company_id, from, to)?;
    let net_cgst = g.net_cgst;
    let net_sgst = g.net_sgst;
    let net_igst = g.net_igst;
    let net_payable = net_cgst.max(0) + net_sgst.max(0) + net_igst.max(0);
    Ok(Gstr3bSummary {
        from: from.to_string(),
        to: to.to_string(),
        outward_taxable: g.outward.taxable,
        outward_cgst: g.outward.cgst,
        outward_sgst: g.outward.sgst,
        outward_igst: g.outward.igst,
        inward_taxable: g.inward.taxable,
        inward_cgst: g.inward.cgst,
        inward_sgst: g.inward.sgst,
        inward_igst: g.inward.igst,
        net_cgst,
        net_sgst,
        net_igst,
        net_payable,
    })
}

pub fn einvoice_file(
    conn: &Connection,
    company_id: i64,
    voucher_id: i64,
    kind: &str,
) -> Result<EInvoiceFile, String> {
    if kind != "einvoice" && kind != "ewaybill" {
        return Err("File kind must be 'einvoice' or 'ewaybill'.".into());
    }
    let company = core::get_company(conn, company_id)?;
    let voucher = core::get_voucher(conn, voucher_id)?;
    if voucher.company_id != company_id {
        return Err("Voucher not found for this company.".into());
    }
    if voucher.voucher_type != "sales" {
        return Ok(EInvoiceFile {
            kind: kind.to_string(),
            valid: false,
            errors: vec!["Select a sales invoice to create this file.".into()],
            json: String::new(),
        });
    }
    let mut errors: Vec<String> = Vec::new();
    if company.gstin.trim().is_empty() {
        errors.push("Company GSTIN is missing. Create the company with a GSTIN.".into());
    }
    if company.state.trim().is_empty() {
        errors.push("Company state is missing. Create the company with a state.".into());
    }
    if voucher.party_name.as_deref().unwrap_or("").trim().is_empty() {
        errors.push("Party ledger is missing.".into());
    }
    if voucher.party_gstin.as_deref().unwrap_or("").trim().is_empty() {
        errors.push("Party GSTIN is missing. Add it on the party ledger.".into());
    }
    if voucher.party_state.as_deref().unwrap_or("").trim().is_empty() {
        errors.push("Party state is missing. Add it on the party ledger.".into());
    }
    if voucher.items.is_empty() {
        errors.push("The invoice has no stock item lines.".into());
    }
    for it in &voucher.items {
        let no = format!("{}{}", voucher.voucher_prefix, voucher.voucher_no);
        if it.hsn.trim().is_empty() {
            errors.push(format!("Invoice {}: item '{}' is missing HSN.", no, it.item_name));
        }
        if it.qty <= 0.0 {
            errors.push(format!("Invoice {}: item '{}' has quantity zero or less.", no, it.item_name));
        }
        if it.unit_name.trim().is_empty() {
            errors.push(format!("Invoice {}: item '{}' is missing a unit.", no, it.item_name));
        }
    }
    if voucher.total <= 0 {
        errors.push("Invoice value must be greater than zero.".into());
    }
    let valid = errors.is_empty();
    let json = if valid {
        let invoice_no = format!("{}{}", voucher.voucher_prefix, voucher.voucher_no);
        let pos = voucher
            .party_state
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&company.state)
            .to_string();
        let items: Vec<serde_json::Value> = voucher
            .items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                serde_json::json!({
                    "sl_no": i + 1,
                    "description": it.item_name,
                    "hsn": it.hsn,
                    "qty": it.qty,
                    "unit": it.unit_name,
                    "unit_price": rupees(it.rate),
                    "gst_rate": it.gst_rate,
                    "taxable_value": rupees(it.amount),
                    "cgst": rupees(it.cgst_amount),
                    "sgst": rupees(it.sgst_amount),
                    "igst": rupees(it.igst_amount),
                    "line_total": rupees(it.amount + it.cgst_amount + it.sgst_amount + it.igst_amount)
                })
            })
            .collect();
        let doc = serde_json::json!({
            "file_type": if kind == "einvoice" { "e-Invoice working file" } else { "e-Way bill working file" },
            "version": "1.0",
            "kind": kind,
            "seller": {
                "gstin": company.gstin,
                "legal_name": company.name,
                "state": company.state,
                "address": company.address
            },
            "buyer": {
                "gstin": voucher.party_gstin,
                "legal_name": voucher.party_name,
                "state": voucher.party_state
            },
            "invoice": {
                "invoice_no": invoice_no,
                "invoice_date": voucher.date,
                "place_of_supply": pos,
                "supply_type": if voucher.is_interstate { "Inter-State" } else { "Intra-State" },
                "taxable_value": rupees(voucher.taxable_value),
                "cgst": rupees(voucher.cgst_amount),
                "sgst": rupees(voucher.sgst_amount),
                "igst": rupees(voucher.igst_amount),
                "invoice_value": rupees(voucher.total)
            },
            "items": items
        });
        serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".to_string())
    } else {
        String::new()
    };
    Ok(EInvoiceFile {
        kind: kind.to_string(),
        valid,
        errors,
        json,
    })
}

pub fn exception_report(
    conn: &Connection,
    company_id: i64,
    as_on: &str,
) -> Result<ExceptionReport, String> {
    if !valid_date(as_on) {
        return Err("Enter a valid As on date (YYYY-MM-DD).".into());
    }
    core::get_company(conn, company_id)?;
    let mut rows: Vec<ExceptionRow> = Vec::new();
    let mut negative_stock_count = 0i64;
    let mut missing_gstin_count = 0i64;
    let mut missing_hsn_count = 0i64;
    let mut tax_mismatch_count = 0i64;

    // 1. Negative stock.
    let stock = stock_summary(conn, company_id, as_on)?;
    for r in stock.rows.iter().filter(|r| r.negative) {
        negative_stock_count += 1;
        rows.push(ExceptionRow {
            kind: "negative_stock".into(),
            date: as_on.to_string(),
            voucher_id: None,
            voucher_type: String::new(),
            voucher_no: 0,
            party_name: String::new(),
            item_name: r.name.clone(),
            detail: format!(
                "Closing stock is below zero ({:.4} {}).",
                r.closing_qty, r.unit_name
            ),
            amount: r.closing_value,
        });
    }

    // 2. Missing party GSTIN where the party has a state (B2B-style party).
    {
        let mut stmt = conn
            .prepare(
                "SELECT v.date, v.id, v.voucher_type, v.voucher_no, COALESCE(l.name, ''),
                        COALESCE((SELECT SUM(e.amount) FROM voucher_entries e WHERE e.voucher_id = v.id AND e.amount > 0), 0)
                 FROM vouchers v JOIN ledgers l ON l.id = v.party_ledger_id
                 WHERE v.company_id = ?1 AND v.voucher_type IN ('sales', 'purchase') AND v.date <= ?2
                   AND TRIM(COALESCE(l.gstin, '')) = '' AND TRIM(COALESCE(l.state, '')) <> ''
                 ORDER BY v.date ASC, v.id ASC",
            )
            .map_err(db_err)?;
        let list = stmt
            .query_map(params![company_id, as_on], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            })
            .map_err(db_err)?;
        for row in list {
            let (date, vid, vt, vno, party, total) = row.map_err(db_err)?;
            missing_gstin_count += 1;
            rows.push(ExceptionRow {
                kind: "missing_gstin".into(),
                date,
                voucher_id: Some(vid),
                voucher_type: vt,
                voucher_no: vno,
                party_name: party.clone(),
                item_name: String::new(),
                detail: format!("Party '{}' has a state but no GSTIN.", party),
                amount: total,
            });
        }
    }

    // 3. Missing HSN on stock lines.
    {
        let mut stmt = conn
            .prepare(
                "SELECT v.date, v.id, v.voucher_type, v.voucher_no, COALESCE(l.name, ''),
                        si.name, vi.id, vi.amount
                 FROM voucher_items vi
                 JOIN vouchers v ON v.id = vi.voucher_id
                 JOIN stock_items si ON si.id = vi.item_id
                 LEFT JOIN ledgers l ON l.id = v.party_ledger_id
                 WHERE v.company_id = ?1 AND v.date <= ?2
                   AND v.voucher_type IN ('sales', 'purchase', 'sales_return', 'purchase_return')
                   AND TRIM(COALESCE(vi.hsn, '')) = ''
                 ORDER BY v.date ASC, v.id ASC, vi.position ASC",
            )
            .map_err(db_err)?;
        let list = stmt
            .query_map(params![company_id, as_on], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                ))
            })
            .map_err(db_err)?;
        for row in list {
            let (date, vid, vt, vno, party, item, _line, amount) = row.map_err(db_err)?;
            missing_hsn_count += 1;
            rows.push(ExceptionRow {
                kind: "missing_hsn".into(),
                date,
                voucher_id: Some(vid),
                voucher_type: vt,
                voucher_no: vno,
                party_name: party,
                item_name: item.clone(),
                detail: format!("Item '{}' has no HSN on the invoice line.", item),
                amount,
            });
        }
    }

    // 4. Tax ledger mismatch against GST Summary for the period.
    {
        let company = core::get_company(conn, company_id)?;
        let g = gst_summary(conn, company_id, &company.books_from, as_on)?;
        let expected = [
            ("cgst", g.net_cgst),
            ("sgst", g.net_sgst),
            ("igst", g.net_igst),
        ];
        for (gst_type, net) in expected {
            let actual: i64 = conn
                .query_row(
                    "SELECT COALESCE(SUM(e.amount), 0) FROM voucher_entries e
                     JOIN vouchers v ON v.id = e.voucher_id
                     JOIN ledgers l ON l.id = e.ledger_id
                     WHERE l.company_id = ?1 AND l.gst_type = ?2 AND v.date >= ?3 AND v.date <= ?4",
                    params![company_id, gst_type, company.books_from, as_on],
                    |r| r.get(0),
                )
                .map_err(db_err)?;
            let expected_ledger_net = -net;
            let diff = actual - expected_ledger_net;
            if diff != 0 {
                tax_mismatch_count += 1;
                rows.push(ExceptionRow {
                    kind: "tax_mismatch".into(),
                    date: as_on.to_string(),
                    voucher_id: None,
                    voucher_type: String::new(),
                    voucher_no: 0,
                    party_name: String::new(),
                    item_name: String::new(),
                    detail: format!(
                        "{} ledger net {} does not match GST Summary net {} (difference {}).",
                        gst_type.to_uppercase(),
                        format_paise_simple(actual),
                        format_paise_simple(net),
                        format_paise_simple(diff)
                    ),
                    amount: diff,
                });
            }
        }
    }

    rows.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.date.cmp(&b.date)).then(a.voucher_no.cmp(&b.voucher_no)));
    Ok(ExceptionReport {
        as_on: as_on.to_string(),
        rows,
        negative_stock_count,
        missing_gstin_count,
        missing_hsn_count,
        tax_mismatch_count,
    })
}

fn format_paise_simple(p: i64) -> String {
    format!("{:.2}", p as f64 / 100.0)
}

fn push_health_check(
    checks: &mut Vec<HealthCheckRow>,
    score: &mut i64,
    critical_count: &mut i64,
    warning_count: &mut i64,
    key: &str,
    title: &str,
    severity: &str,
    count: i64,
    amount: i64,
    detail: String,
    weight: i64,
) {
    if count > 0 {
        *score -= weight;
        if severity == "critical" {
            *critical_count += 1;
        } else {
            *warning_count += 1;
        }
        checks.push(HealthCheckRow {
            key: key.to_string(),
            title: title.to_string(),
            severity: severity.to_string(),
            count,
            amount,
            detail,
        });
    } else {
        checks.push(HealthCheckRow {
            key: key.to_string(),
            title: title.to_string(),
            severity: "ok".to_string(),
            count: 0,
            amount: 0,
            detail: String::new(),
        });
    }
}

pub fn health_check(
    conn: &Connection,
    company_id: i64,
    as_on: &str,
) -> Result<HealthCheckReport, String> {
    if !valid_date(as_on) {
        return Err("Enter a valid As on date (YYYY-MM-DD).".into());
    }
    core::get_company(conn, company_id)?;
    let mut checks: Vec<HealthCheckRow> = Vec::new();
    let mut score = 100i64;
    let mut critical_count = 0i64;
    let mut warning_count = 0i64;

    // 1. Voucher data integrity.
    let unbalanced: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM (
                 SELECT e.voucher_id
                 FROM voucher_entries e JOIN vouchers v ON v.id = e.voucher_id
                 WHERE v.company_id = ?1 AND v.date <= ?2
                 GROUP BY e.voucher_id
                 HAVING SUM(e.amount) <> 0
             )",
            params![company_id, as_on],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    let no_entries: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM vouchers v
             WHERE v.company_id = ?1 AND v.date <= ?2
               AND NOT EXISTS (SELECT 1 FROM voucher_entries e WHERE e.voucher_id = v.id)",
            params![company_id, as_on],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    push_health_check(
        &mut checks,
        &mut score,
        &mut critical_count,
        &mut warning_count,
        "integrity",
        "Voucher data",
        "critical",
        unbalanced + no_entries,
        0,
        format!(
            "{} unbalanced vouchers; {} vouchers with no entries. Run Verify Database and restore a backup if needed.",
            unbalanced, no_entries
        ),
        35,
    );

    // 2. Negative cash and bank balances.
    let nets = ledger_nets_as_on(conn, company_id, as_on)?;
    let mut cash_neg: Vec<(String, i64)> = Vec::new();
    for (_group, key, _nature, ledger, net) in nets {
        if matches!(key.as_deref(), Some("cash") | Some("bank")) && net < 0 {
            cash_neg.push((ledger, -net));
        }
    }
    let cash_count = cash_neg.len() as i64;
    let cash_amount: i64 = cash_neg.iter().map(|(_, amt)| *amt).sum();
    let mut cash_names: Vec<String> = cash_neg
        .iter()
        .take(3)
        .map(|(name, amt)| format!("'{}' by {}", name, format_paise_simple(*amt)))
        .collect();
    if cash_neg.len() > 3 {
        cash_names.push(format!("and {} more", cash_neg.len() - 3));
    }
    push_health_check(
        &mut checks,
        &mut score,
        &mut critical_count,
        &mut warning_count,
        "cash_bank",
        "Cash and bank balances",
        "high",
        cash_count,
        cash_amount,
        if cash_count > 0 {
            format!(
                "Credit balance (overdrawn) in: {}. Check missing receipts or wrong payments.",
                cash_names.join(", ")
            )
        } else {
            String::new()
        },
        10,
    );

    // 3. GST and stock checks from the exception report.
    let exc = exception_report(conn, company_id, as_on)?;
    let exc_sum = |kind: &str| -> i64 {
        exc.rows
            .iter()
            .filter(|r| r.kind == kind)
            .map(|r| r.amount.abs())
            .sum()
    };
    push_health_check(
        &mut checks,
        &mut score,
        &mut critical_count,
        &mut warning_count,
        "negative_stock",
        "Negative stock",
        "high",
        exc.negative_stock_count,
        exc_sum("negative_stock"),
        if exc.negative_stock_count > 0 {
            format!(
                "{} stock items have closing stock below zero. Check missing purchases or stock journals.",
                exc.negative_stock_count
            )
        } else {
            String::new()
        },
        15,
    );
    push_health_check(
        &mut checks,
        &mut score,
        &mut critical_count,
        &mut warning_count,
        "tax_mismatch",
        "GST tax ledger match",
        "high",
        exc.tax_mismatch_count,
        exc_sum("tax_mismatch"),
        if exc.tax_mismatch_count > 0 {
            format!(
                "GST ledgers do not match the GST Summary in {} tax heads.",
                exc.tax_mismatch_count
            )
        } else {
            String::new()
        },
        15,
    );
    push_health_check(
        &mut checks,
        &mut score,
        &mut critical_count,
        &mut warning_count,
        "missing_gstin",
        "Party GSTIN",
        "medium",
        exc.missing_gstin_count,
        exc_sum("missing_gstin"),
        if exc.missing_gstin_count > 0 {
            format!(
                "{} sales or purchase vouchers have a party with a state but no GSTIN.",
                exc.missing_gstin_count
            )
        } else {
            String::new()
        },
        10,
    );
    push_health_check(
        &mut checks,
        &mut score,
        &mut critical_count,
        &mut warning_count,
        "missing_hsn",
        "HSN on stock lines",
        "medium",
        exc.missing_hsn_count,
        exc_sum("missing_hsn"),
        if exc.missing_hsn_count > 0 {
            format!(
                "{} stock lines on invoices have no HSN.",
                exc.missing_hsn_count
            )
        } else {
            String::new()
        },
        8,
    );

    // 4. Old bills over 90 days.
    for (kind, key, title, action) in [
        (
            "receivable",
            "overdue_receivables",
            "Receivables over 90 days",
            "Open Receivables to review these bills.",
        ),
        (
            "payable",
            "overdue_payables",
            "Payables over 90 days",
            "Open Payables to review these bills.",
        ),
    ] {
        let report = outstanding(conn, company_id, as_on, kind)?;
        let old: Vec<&OutstandingRow> = report
            .rows
            .iter()
            .filter(|r| r.outstanding > 0 && r.days > 90)
            .collect();
        let count = old.len() as i64;
        let amount: i64 = old.iter().map(|r| r.outstanding).sum();
        push_health_check(
            &mut checks,
            &mut score,
            &mut critical_count,
            &mut warning_count,
            key,
            title,
            "medium",
            count,
            amount,
            if count > 0 {
                format!("{} bills are more than 90 days old. {}", count, action)
            } else {
                String::new()
            },
            8,
        );
    }

    // 5. Large cash payments (Income Tax section 40A(3) risk).
    let (large_cash_count, large_cash_amount): (i64, i64) = conn
        .query_row(
            "SELECT COUNT(DISTINCT v.id), COALESCE(SUM(-e.amount), 0)
             FROM voucher_entries e
             JOIN vouchers v ON v.id = e.voucher_id
             JOIN ledgers l ON l.id = e.ledger_id
             JOIN groups g ON g.id = l.group_id
             LEFT JOIN groups pg ON pg.id = g.primary_id
             WHERE v.company_id = ?1 AND v.voucher_type = 'payment' AND v.date <= ?2
               AND COALESCE(pg.system_key, g.system_key) = 'cash'
               AND e.amount <= -1000000",
            params![company_id, as_on],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(db_err)?;
    push_health_check(
        &mut checks,
        &mut score,
        &mut critical_count,
        &mut warning_count,
        "large_cash",
        "Cash payments of INR 10,000 or more",
        "medium",
        large_cash_count,
        large_cash_amount,
        if large_cash_count > 0 {
            format!(
                "{} payment vouchers paid INR 10,000 or more in cash. Section 40A(3) may disallow this expense.",
                large_cash_count
            )
        } else {
            String::new()
        },
        5,
    );

    // 6. Future-dated vouchers.
    let future_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM vouchers WHERE company_id = ?1 AND date > ?2",
            params![company_id, as_on],
            |r| r.get(0),
        )
        .map_err(db_err)?;
    push_health_check(
        &mut checks,
        &mut score,
        &mut critical_count,
        &mut warning_count,
        "future_dated",
        "Future-dated vouchers",
        "low",
        future_count,
        0,
        if future_count > 0 {
            format!(
                "{} vouchers are dated after the As on date. Check the voucher dates.",
                future_count
            )
        } else {
            String::new()
        },
        2,
    );

    if score < 0 {
        score = 0;
    }
    Ok(HealthCheckReport {
        as_on: as_on.to_string(),
        score,
        critical_count,
        warning_count,
        checks,
    })
}
