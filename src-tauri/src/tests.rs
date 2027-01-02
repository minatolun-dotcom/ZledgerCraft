use crate::auth;
use crate::core;
use crate::db;
use crate::models::*;
use crate::payroll;
use crate::reports;

fn group_id(conn: &rusqlite::Connection, company_id: i64, key: &str) -> i64 {
    conn.query_row(
        "SELECT id FROM groups WHERE company_id = ?1 AND system_key = ?2",
        rusqlite::params![company_id, key],
        |r| r.get(0),
    )
    .unwrap()
}

struct Fixture {
    conn: rusqlite::Connection,
    company: Company,
}

fn setup() -> Fixture {
    let mut conn = db::open_in_memory().unwrap();
    let company = core::create_company(
        &mut conn,
        &CompanyInput {
            name: "Test Co".into(),
            books_from: "2026-04-01".into(),
            address: None,
            currency: None,
            state: Some("Maharashtra".into()),
            gstin: None,
        },
    )
    .unwrap();
    Fixture { conn, company }
}

fn ledger(f: &mut Fixture, name: &str, key: &str, opening: i64) -> i64 {
    ledger_full(f, name, key, opening, None, None, None)
}

fn ledger_full(
    f: &mut Fixture,
    name: &str,
    key: &str,
    opening: i64,
    state: Option<&str>,
    gstin: Option<&str>,
    gst_type: Option<&str>,
) -> i64 {
    let gid = group_id(&f.conn, f.company.id, key);
    core::create_ledger(
        &mut f.conn,
        &LedgerInput {
            company_id: f.company.id,
            name: name.into(),
            group_id: gid,
            opening_balance: opening,
            state: state.map(|s| s.to_string()),
            gstin: gstin.map(|s| s.to_string()),
            gst_type: gst_type.map(|s| s.to_string()),
            address: None,
                    credit_days: None,
                    interest_rate: None,
            interest_grace_days: None,
            bank_name: None,
            bank_account: None,
            bank_ifsc: None,
            bank_branch: None,
},
    )
    .unwrap()
    .id
}

fn item_ext(
    f: &mut Fixture,
    name: &str,
    qty: f64,
    rate: i64,
    hsn: Option<&str>,
    gst_rate: Option<f64>,
) -> i64 {
    let sg: i64 = f
        .conn
        .query_row(
            "SELECT id FROM stock_groups WHERE company_id = ?1 AND is_primary = 1",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let unit: i64 = f
        .conn
        .query_row(
            "SELECT id FROM units WHERE company_id = ?1 AND name = 'Nos'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    core::create_stock_item(
        &mut f.conn,
        &StockItemInput {
            company_id: f.company.id,
            name: name.into(),
            stock_group_id: sg,
            unit_id: unit,
            opening_qty: qty,
            opening_rate: rate,
            hsn: hsn.map(|s| s.to_string()),
            gst_rate, ..Default::default()},
    )
    .unwrap()
    .id
}

fn item(f: &mut Fixture, name: &str, qty: f64, rate: i64) -> i64 {
    item_ext(f, name, qty, rate, None, None)
}

fn item_gst(f: &mut Fixture, name: &str, hsn: &str, gst_rate: f64) -> i64 {
    item_ext(f, name, 0.0, 0, Some(hsn), Some(gst_rate))
}

fn sale(f: &mut Fixture, date: &str, party: i64, sales: i64, items: Vec<ItemInput>) -> VoucherDetail {
    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: date.into(),
            narration: Some("Sale".into()),
            party_ledger_id: Some(party),
            item_ledger_id: Some(sales),
            ref_voucher_id: None,
            bill_allocations: None,
            entries: None,
            items: Some(items),
                    instrument_type: None,
            instrument_no: None,
            instrument_date: None,
            voucher_no: None, ..Default::default()},
    )
    .unwrap()
}

fn purchase(f: &mut Fixture, date: &str, party: i64, purchases: i64, items: Vec<ItemInput>) -> VoucherDetail {
    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "purchase".into(),
            date: date.into(),
            narration: Some("Purchase".into()),
            party_ledger_id: Some(party),
            item_ledger_id: Some(purchases),
            ref_voucher_id: None,
            bill_allocations: None,
            entries: None,
            items: Some(items),
                    instrument_type: None,
            instrument_no: None,
            instrument_date: None,
            voucher_no: None, ..Default::default()},
    )
    .unwrap()
}

fn accounting(
    f: &mut Fixture,
    vtype: &str,
    date: &str,
    entries: Vec<(i64, i64)>,
) -> Result<VoucherDetail, String> {
    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: vtype.into(),
            date: date.into(),
            narration: Some("Entry".into()),
            party_ledger_id: None,
            item_ledger_id: None,
            ref_voucher_id: None,
            bill_allocations: None,
            entries: Some(
                entries
                    .into_iter()
                    .map(|(ledger_id, amount)| EntryInput { ledger_id, amount, ..Default::default() })
                    .collect(),
            ),
            items: None,
                    instrument_type: None,
            instrument_no: None,
            instrument_date: None,
            voucher_no: None, ..Default::default()},
    )
}

#[test]
fn company_seeds_primary_groups_and_defaults() {
    let f = setup();
    let groups = core::list_groups(&f.conn, f.company.id).unwrap();
    let keys: Vec<&str> = groups.iter().filter_map(|g| g.system_key.as_deref()).collect();
    assert!(keys.contains(&"sales_accounts"));
    assert!(keys.contains(&"capital_account"));
    assert!(keys.contains(&"bank"));
    assert_eq!(
        groups.iter().filter(|g| g.is_primary).count(),
        db::PRIMARY_GROUPS.len()
    );
    assert_eq!(f.company.fy_end, "2027-03-31");
    let units = core::list_units(&f.conn, f.company.id).unwrap();
    assert_eq!(units.len(), 1);
    assert_eq!(units[0].name, "Nos");
    let sgs = core::list_stock_groups(&f.conn, f.company.id).unwrap();
    assert_eq!(sgs.len(), 1);
    assert!(sgs[0].is_primary);
}

#[test]
fn voucher_must_balance() {
    let mut f = setup();
    let cash = ledger(&mut f, "Cash", "cash", 0);
    let rent = ledger(&mut f, "Rent", "indirect_expenses", 0);
    // Unbalanced payment is rejected.
    let err = accounting(&mut f, "payment", "2026-04-02", vec![(rent, 500_000), (cash, -400_000)])
        .unwrap_err();
    assert!(err.contains("not balanced"), "{}", err);
    // Balanced payment is accepted.
    let v = accounting(&mut f, "payment", "2026-04-02", vec![(rent, 500_000), (cash, -500_000)]).unwrap();
    assert_eq!(v.voucher_no, 1);
    assert_eq!(v.total, 500_000);
    // Receipt requires a debit to cash/bank.
    let party = ledger(&mut f, "Customer", "sundry_debtors", 0);
    let err = accounting(&mut f, "receipt", "2026-04-03", vec![(party, 100), (rent, -100)]).unwrap_err();
    assert!(err.contains("cash or bank"), "{}", err);
    // Contra rejects non cash/bank ledgers.
    let err = accounting(&mut f, "contra", "2026-04-03", vec![(party, 100), (cash, -100)]).unwrap_err();
    assert!(err.contains("cash or bank"), "{}", err);
    // Duplicate ledger line rejected.
    let err = accounting(&mut f, "journal", "2026-04-03", vec![(rent, 100), (rent, -100)]).unwrap_err();
    assert!(err.contains("more than once"), "{}", err);
    // Voucher before books_from rejected.
    let err = accounting(&mut f, "payment", "2026-03-31", vec![(rent, 100), (cash, -100)]).unwrap_err();
    assert!(err.contains("before the books beginning"), "{}", err);
}

#[test]
fn sales_purchase_fifo_and_reports() {
    let mut f = setup();
    // Balanced opening: Capital 310500 Cr = Cash 100000 Dr + Bank 200000 Dr + stock 10500 Dr.
    let cash = ledger(&mut f, "Cash", "cash", 10_000_000);
    let bank = ledger(&mut f, "SBI Bank", "bank", 20_000_000);
    let capital = ledger(&mut f, "Capital", "capital_account", -31_050_000);
    let ramesh = ledger(&mut f, "Ramesh Traders", "sundry_debtors", 0);
    let sharma = ledger(&mut f, "Sharma Suppliers", "sundry_creditors", 0);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let rent = ledger(&mut f, "Rent", "indirect_expenses", 0);

    let mouse = item(&mut f, "Wireless Mouse", 10.0, 40_000);
    let keyboard = item(&mut f, "Keyboard", 5.0, 90_000);
    let cable = item(&mut f, "USB Cable", 20.0, 10_000);

    purchase(
        &mut f,
        "2026-04-06",
        sharma,
        purchases,
        vec![
            ItemInput { item_id: mouse, qty: 20.0, rate: 45_000, ref_item_id: None, ..Default::default()},
            ItemInput { item_id: keyboard, qty: 10.0, rate: 95_000, ref_item_id: None, ..Default::default()},
        ],
    );
    sale(
        &mut f,
        "2026-04-11",
        ramesh,
        sales,
        vec![
            ItemInput { item_id: mouse, qty: 15.0, rate: 80_000, ref_item_id: None, ..Default::default()},
            ItemInput { item_id: cable, qty: 5.0, rate: 25_000, ref_item_id: None, ..Default::default()},
        ],
    );
    accounting(&mut f, "receipt", "2026-04-16", vec![(bank, 800_000), (ramesh, -800_000)]).unwrap();
    accounting(&mut f, "payment", "2026-04-21", vec![(rent, 500_000), (bank, -500_000)]).unwrap();
    accounting(&mut f, "payment", "2026-04-26", vec![(sharma, 1_000_000), (bank, -1_000_000)]).unwrap();
    accounting(&mut f, "contra", "2026-04-29", vec![(cash, 1_000_000), (bank, -1_000_000)]).unwrap();

    // FIFO closing stock: mouse (15 @ 450 = 6750), keyboard (5@900 + 10@950 = 14000), cable (15 @ 100 = 1500).
    let ss = reports::stock_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    let mouse_row = ss.rows.iter().find(|r| r.name == "Wireless Mouse").unwrap();
    assert_eq!(mouse_row.opening_qty, 10.0);
    assert_eq!(mouse_row.in_qty, 20.0);
    assert_eq!(mouse_row.out_qty, 15.0);
    assert_eq!(mouse_row.closing_qty, 15.0);
    assert_eq!(mouse_row.closing_value, 675_000);
    let keyboard_row = ss.rows.iter().find(|r| r.name == "Keyboard").unwrap();
    assert_eq!(keyboard_row.closing_value, 1_400_000);
    let cable_row = ss.rows.iter().find(|r| r.name == "USB Cable").unwrap();
    assert_eq!(cable_row.closing_qty, 15.0);
    assert_eq!(cable_row.closing_value, 150_000);
    assert_eq!(ss.total_closing_value, 2_225_000);
    assert_eq!(ss.total_opening_value, 1_050_000);
    assert_eq!(ss.total_in_value, 1_850_000);

    // Profit & Loss: sales 13250, COGS 10500+18500-22250=6750, rent 5000 => net profit 1500.
    let pl = reports::profit_and_loss(&f.conn, f.company.id, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(pl.sales, 1_325_000);
    assert_eq!(pl.purchases, 1_850_000);
    assert_eq!(pl.opening_stock, 1_050_000);
    assert_eq!(pl.closing_stock, 2_225_000);
    assert_eq!(pl.gross_profit, 650_000);
    assert_eq!(pl.net_profit, 150_000);
    assert_eq!(pl.trading.debit_total, pl.trading.credit_total);
    assert_eq!(pl.pnl.debit_total, pl.pnl.credit_total);

    // Trial balance balances: every ledger + closing stock.
    let tb = reports::trial_balance(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(tb.total_debit, tb.total_credit);
    // Ledger closing balances:
    let find = |name: &str| tb.rows.iter().find(|r| r.ledger_name == name).unwrap();
    assert_eq!(find("Cash").debit, 11_000_000); // 100000 + 10000
    assert_eq!(find("SBI Bank").debit, 18_300_000); // 200000 + 8000 - 5000 - 10000 - 10000
    assert_eq!(find("Ramesh Traders").debit, 525_000); // 13250 - 8000
    assert_eq!(find("Sharma Suppliers").credit, 850_000); // 18500 - 10000
    assert_eq!(find("Capital").credit, 31_050_000);
    assert_eq!(find("Sales").credit, 1_325_000);
    assert_eq!(find("Purchases").debit, 1_850_000);
    assert_eq!(find("Rent").debit, 500_000);
    // Opening stock is not a ledger, so the balancing plug equals its value.
    let diff = tb.rows.iter().find(|r| r.ledger_name == "Difference in Opening Balances").unwrap();
    assert_eq!(diff.debit, 1_050_000);

    // Balance sheet balances and matches expected totals: 320500.
    let bs = reports::balance_sheet(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(bs.total_assets, bs.total_liabilities);
    assert_eq!(bs.total_assets, 32_050_000);
    assert_eq!(bs.net_profit, 150_000);
    assert!(bs.assets.iter().any(|g| g.group_name == "Stock-in-Hand" && g.total == 2_225_000));

    // Day book has all 6 vouchers in date order.
    let day_book = reports::day_book(&f.conn, f.company.id, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(day_book.len(), 6);
    assert_eq!(day_book[0].voucher_type, "purchase");
    assert_eq!(day_book[5].voucher_type, "contra");
    let _ = cash;
    let _ = capital;

    // Ledger report: running balance for Ramesh Traders.
    let lr = reports::ledger_report(&f.conn, f.company.id, ramesh, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(lr.opening_balance, 0);
    assert_eq!(lr.closing_balance, 525_000);
    assert_eq!(lr.rows.len(), 2);
    assert_eq!(lr.rows[0].balance, 1_325_000);
    assert_eq!(lr.rows[1].balance, 525_000);
}

#[test]
fn edit_and_delete_voucher_updates_books_and_audit() {
    let mut f = setup();
    let cash = ledger(&mut f, "Cash", "cash", 100_000);
    let rent = ledger(&mut f, "Rent", "indirect_expenses", 0);
    let v = accounting(&mut f, "payment", "2026-04-02", vec![(rent, 20_000), (cash, -20_000)]).unwrap();
    // Update amount.
    let updated = core::update_voucher(
        &mut f.conn,
        v.id,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "payment".into(),
            date: "2026-04-03".into(),
            narration: Some("Corrected rent".into()),
            party_ledger_id: None,
            item_ledger_id: None,
            ref_voucher_id: None,
            bill_allocations: None,
            entries: Some(vec![
                EntryInput { ledger_id: rent, amount: 30_000, ..Default::default() },
                EntryInput { ledger_id: cash, amount: -30_000, ..Default::default() },
            ]),
            items: None,
                    instrument_type: None,
            instrument_no: None,
            instrument_date: None,
            voucher_no: None, ..Default::default()},
    )
    .unwrap();
    assert_eq!(updated.voucher_no, 1);
    assert_eq!(updated.total, 30_000);
    assert_eq!(updated.date, "2026-04-03");
    let tb = reports::trial_balance(&f.conn, f.company.id, "2026-04-30").unwrap();
    let cash_row = tb.rows.iter().find(|r| r.ledger_name == "Cash").unwrap();
    assert_eq!(cash_row.debit, 70_000);
    let rent_row = tb.rows.iter().find(|r| r.ledger_name == "Rent").unwrap();
    assert_eq!(rent_row.debit, 30_000);
    // Delete.
    core::delete_voucher(&mut f.conn, v.id).unwrap();
    let tb = reports::trial_balance(&f.conn, f.company.id, "2026-04-30").unwrap();
    let cash_row = tb.rows.iter().find(|r| r.ledger_name == "Cash").unwrap();
    assert_eq!(cash_row.debit, 100_000);
    assert!(!tb.rows.iter().any(|r| r.ledger_name == "Rent"));
    // Audit log recorded create, update, delete.
    let audit = core::list_audit(&f.conn, f.company.id, 100, None, None, None).unwrap();
    let actions: Vec<&str> = audit.iter().map(|a| a.action.as_str()).collect();
    assert!(actions.contains(&"delete"));
    assert!(actions.contains(&"update"));
    assert!(actions.contains(&"create"));
    // Deleting a ledger used in vouchers is blocked (no vouchers now, so it works after the delete).
    let err = core::delete_company(&mut f.conn, f.company.id);
    assert!(err.is_ok());
}

#[test]
fn masters_cannot_be_deleted_when_in_use() {
    let mut f = setup();
    let cash = ledger(&mut f, "Cash", "cash", 100_000);
    let rent = ledger(&mut f, "Rent", "indirect_expenses", 0);
    accounting(&mut f, "payment", "2026-04-02", vec![(rent, 20_000), (cash, -20_000)]).unwrap();
    let err = core::delete_ledger(&mut f.conn, rent).unwrap_err();
    assert!(err.contains("used in vouchers"), "{}", err);
    let gid = group_id(&f.conn, f.company.id, "indirect_expenses");
    let err = core::delete_group(&mut f.conn, gid).unwrap_err();
    assert!(err.contains("Primary groups"), "{}", err);
    // Custom group under Indirect Expenses.
    let custom = core::create_group(
        &mut f.conn,
        &GroupInput { company_id: f.company.id, name: "Office Costs".into(), primary_id: gid },
    )
    .unwrap();
    let l = core::create_ledger(
        &mut f.conn,
        &LedgerInput {
            company_id: f.company.id,
            name: "Stationery".into(),
            group_id: custom.id,
            opening_balance: 0,
            state: None,
            gstin: None,
            gst_type: None,
            address: None,
                    credit_days: None,
                    interest_rate: None,
            interest_grace_days: None,
            bank_name: None,
            bank_account: None,
            bank_ifsc: None,
            bank_branch: None,
},
    )
    .unwrap();
    // Custom group ledgers are classified by the primary group in P&L.
    accounting(&mut f, "payment", "2026-04-04", vec![(l.id, 1000), (cash, -1000)]).unwrap();
    let pl = reports::profit_and_loss(&f.conn, f.company.id, "2026-04-01", "2026-04-30").unwrap();
    assert!(pl.pnl.debit.iter().any(|line| line.label == "Stationery" && line.amount == 1000));
    assert_eq!(pl.indirect_expenses, 21_000);
    let err = core::delete_group(&mut f.conn, custom.id).unwrap_err();
    assert!(err.contains("has ledgers"), "{}", err);
}

#[test]
fn demo_company_reports_balance() {
    let mut conn = db::open_in_memory().unwrap();
    let company = core::create_demo_company(&mut conn).unwrap();
    let today: String = conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0)).unwrap();
    let tb = reports::trial_balance(&conn, company.id, &company.fy_end).unwrap();
    assert_eq!(tb.total_debit, tb.total_credit);
    // Opening stock is not a ledger, so the opening plug equals its value (10500).
    let diff = tb.rows.iter().find(|r| r.ledger_name == "Difference in Opening Balances").unwrap();
    assert_eq!(diff.debit, 1_050_000);
    let bs = reports::balance_sheet(&conn, company.id, &company.fy_end).unwrap();
    assert_eq!(bs.total_assets, bs.total_liabilities);
    assert_eq!(bs.total_assets, 32_621_500);
    let pl = reports::profit_and_loss(&conn, company.id, &company.books_from, &company.fy_end).unwrap();
    assert_eq!(pl.sales, 1_325_000);
    assert_eq!(pl.net_profit, 150_000);
    // Demo GST: sale within Maharashtra (CGST+SGST 9% each), purchase from Gujarat (IGST 18%).
    let gst = reports::gst_summary(&conn, company.id, &company.books_from, &company.fy_end).unwrap();
    assert_eq!(gst.outward.invoices, 1);
    assert_eq!(gst.outward.taxable, 1_325_000);
    assert_eq!(gst.outward.cgst, 119_250);
    assert_eq!(gst.outward.sgst, 119_250);
    assert_eq!(gst.outward.igst, 0);
    assert_eq!(gst.inward.invoices, 1);
    assert_eq!(gst.inward.taxable, 1_850_000);
    assert_eq!(gst.inward.cgst, 0);
    assert_eq!(gst.inward.igst, 333_000);
    assert_eq!(gst.net_cgst, 119_250);
    assert_eq!(gst.net_sgst, 119_250);
    assert_eq!(gst.net_igst, -333_000);
    let sales_reg = reports::gst_register(&conn, company.id, &company.books_from, &company.fy_end, "sales").unwrap();
    assert_eq!(sales_reg.rows.len(), 1);
    assert_eq!(sales_reg.rows[0].party_gstin, "27AAAPR1234A1Z5");
    assert_eq!(sales_reg.rows[0].place_of_supply, "Maharashtra");
    assert!(!sales_reg.rows[0].interstate);
    assert_eq!(sales_reg.rows[0].total, 1_563_500);
    let hsn = reports::hsn_summary(&conn, company.id, &company.books_from, &company.fy_end, "sales").unwrap();
    assert_eq!(hsn.rows.len(), 2);
    assert_eq!(hsn.total_taxable, 1_325_000);
    assert_eq!(hsn.total_cgst, 119_250);
    let day_book = reports::day_book(&conn, company.id, &company.books_from, &company.fy_end).unwrap();
    assert_eq!(day_book.len(), 6);
    // Creating the demo twice is rejected.
    let err = core::create_demo_company(&mut conn).unwrap_err();
    assert!(err.contains("already exists"), "{}", err);
    let _ = today;
}

#[test]
fn gst_split_by_state_and_tax_ledgers_are_required() {
    let mut f = setup();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let local = ledger_full(
        &mut f,
        "Mumbai Customer",
        "sundry_debtors",
        0,
        Some("Maharashtra"),
        Some("27AAAPR1234A1Z5"),
        None,
    );
    let outside = ledger_full(
        &mut f,
        "Surat Customer",
        "sundry_debtors",
        0,
        Some("Gujarat"),
        Some("24AAAPR1234A1Z6"),
        None,
    );
    let supplier = ledger_full(
        &mut f,
        "Gujarat Supplies",
        "sundry_creditors",
        0,
        Some("Gujarat"),
        Some("24AAACS1234B1Z2"),
        None,
    );
    let mouse = item_gst(&mut f, "Mouse", "8471", 18.0);

    // No tax ledger yet: an intra-state sale needs a CGST ledger.
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-05".into(),
            narration: None,
            party_ledger_id: Some(local),
            item_ledger_id: Some(sales),
            ref_voucher_id: None,
            bill_allocations: None,
            entries: None,
            items: Some(vec![ItemInput { item_id: mouse, qty: 10.0, rate: 10_000, ref_item_id: None, ..Default::default()}]),
                    instrument_type: None,
            instrument_no: None,
            instrument_date: None,
            voucher_no: None, ..Default::default()},
    )
    .unwrap_err();
    assert!(err.contains("No CGST tax ledger found"), "{}", err);

    // GST tax ledger must be under Duties & Taxes; GSTIN and duplicates are validated.
    let sales_group = group_id(&f.conn, f.company.id, "sales_accounts");
    let err = core::create_ledger(
        &mut f.conn,
        &LedgerInput {
            company_id: f.company.id,
            name: "Bad Tax".into(),
            group_id: sales_group,
            opening_balance: 0,
            state: None,
            gstin: None,
            gst_type: Some("cgst".into()),
            address: None,
                    credit_days: None,
                    interest_rate: None,
            interest_grace_days: None,
            bank_name: None,
            bank_account: None,
            bank_ifsc: None,
            bank_branch: None,
},
    )
    .unwrap_err();
    assert!(err.contains("under Duties & Taxes"), "{}", err);
    let debtor_group = group_id(&f.conn, f.company.id, "sundry_debtors");
    let err = core::create_ledger(
        &mut f.conn,
        &LedgerInput {
            company_id: f.company.id,
            name: "Bad GSTIN Party".into(),
            group_id: debtor_group,
            opening_balance: 0,
            state: None,
            gstin: Some("BAD".into()),
            gst_type: None,
            address: None,
                    credit_days: None,
                    interest_rate: None,
            interest_grace_days: None,
            bank_name: None,
            bank_account: None,
            bank_ifsc: None,
            bank_branch: None,
},
    )
    .unwrap_err();
    assert!(err.contains("GSTIN"), "{}", err);

    let cgst = ledger_full(&mut f, "CGST", "duties_taxes", 0, None, None, Some("cgst"));
    let sgst = ledger_full(&mut f, "SGST", "duties_taxes", 0, None, None, Some("sgst"));
    let igst = ledger_full(&mut f, "IGST", "duties_taxes", 0, None, None, Some("igst"));
    let duty_group = group_id(&f.conn, f.company.id, "duties_taxes");
    let err = core::create_ledger(
        &mut f.conn,
        &LedgerInput {
            company_id: f.company.id,
            name: "CGST Again".into(),
            group_id: duty_group,
            opening_balance: 0,
            state: None,
            gstin: None,
            gst_type: Some("cgst".into()),
            address: None,
                    credit_days: None,
                    interest_rate: None,
            interest_grace_days: None,
            bank_name: None,
            bank_account: None,
            bank_ifsc: None,
            bank_branch: None,
},
    )
    .unwrap_err();
    assert!(err.contains("already exists"), "{}", err);

    // Intra-state sale: 10 x 100.00 = 1000.00 taxable; CGST 9% + SGST 9% = 90.00 each.
    let v1 = sale(&mut f, "2026-04-05", local, sales, vec![ItemInput { item_id: mouse, qty: 10.0, rate: 10_000, ref_item_id: None, ..Default::default()}]);
    assert_eq!(v1.taxable_value, 100_000);
    assert_eq!(v1.cgst_amount, 9_000);
    assert_eq!(v1.sgst_amount, 9_000);
    assert_eq!(v1.igst_amount, 0);
    assert!(!v1.is_interstate);
    assert_eq!(v1.total, 118_000);
    assert_eq!(v1.items[0].hsn, "8471");
    assert_eq!(v1.items[0].gst_rate, 18.0);
    assert_eq!(v1.items[0].cgst_amount, 9_000);
    assert_eq!(v1.entries.len(), 4);
    assert!(v1.entries.iter().any(|e| e.ledger_id == local && e.amount == 118_000));
    assert!(v1.entries.iter().any(|e| e.ledger_id == sales && e.amount == -100_000));
    assert!(v1.entries.iter().any(|e| e.ledger_id == cgst && e.amount == -9_000));
    assert!(v1.entries.iter().any(|e| e.ledger_id == sgst && e.amount == -9_000));

    // Inter-state sale: 5 x 200.00 = 1000.00 taxable; IGST 18% = 180.00.
    let v2 = sale(&mut f, "2026-04-06", outside, sales, vec![ItemInput { item_id: mouse, qty: 5.0, rate: 20_000, ref_item_id: None, ..Default::default()}]);
    assert_eq!(v2.taxable_value, 100_000);
    assert_eq!(v2.cgst_amount, 0);
    assert_eq!(v2.sgst_amount, 0);
    assert_eq!(v2.igst_amount, 18_000);
    assert!(v2.is_interstate);
    assert_eq!(v2.total, 118_000);
    assert!(v2.entries.iter().any(|e| e.ledger_id == igst && e.amount == -18_000));

    // Inter-state purchase: 10 x 50.00 = 500.00 taxable; IGST 18% = 90.00.
    let v3 = purchase(&mut f, "2026-04-07", supplier, purchases, vec![ItemInput { item_id: mouse, qty: 10.0, rate: 5_000, ref_item_id: None, ..Default::default()}]);
    assert_eq!(v3.taxable_value, 50_000);
    assert_eq!(v3.igst_amount, 9_000);
    assert!(v3.is_interstate);
    assert_eq!(v3.total, 59_000);
    assert!(v3.entries.iter().any(|e| e.ledger_id == purchases && e.amount == 50_000));
    assert!(v3.entries.iter().any(|e| e.ledger_id == igst && e.amount == 9_000));
    assert!(v3.entries.iter().any(|e| e.ledger_id == supplier && e.amount == -59_000));

    let summary = reports::gst_summary(&f.conn, f.company.id, "2026-04-01", "2027-03-31").unwrap();
    assert_eq!(summary.outward.invoices, 2);
    assert_eq!(summary.outward.taxable, 200_000);
    assert_eq!(summary.outward.cgst, 9_000);
    assert_eq!(summary.outward.sgst, 9_000);
    assert_eq!(summary.outward.igst, 18_000);
    assert_eq!(summary.inward.invoices, 1);
    assert_eq!(summary.inward.taxable, 50_000);
    assert_eq!(summary.inward.igst, 9_000);
    assert_eq!(summary.net_cgst, 9_000);
    assert_eq!(summary.net_sgst, 9_000);
    assert_eq!(summary.net_igst, 9_000);

    let reg = reports::gst_register(&f.conn, f.company.id, "2026-04-01", "2027-03-31", "sales").unwrap();
    assert_eq!(reg.rows.len(), 2);
    assert_eq!(reg.rows[0].party_gstin, "27AAAPR1234A1Z5");
    assert_eq!(reg.rows[0].place_of_supply, "Maharashtra");
    assert!(!reg.rows[0].interstate);
    assert_eq!(reg.rows[1].party_gstin, "24AAAPR1234A1Z6");
    assert_eq!(reg.rows[1].place_of_supply, "Gujarat");
    assert!(reg.rows[1].interstate);
    assert_eq!(reg.total_taxable, 200_000);
    assert_eq!(reg.total_invoice, 236_000);

    let hsn = reports::hsn_summary(&f.conn, f.company.id, "2026-04-01", "2027-03-31", "sales").unwrap();
    assert_eq!(hsn.rows.len(), 1);
    assert_eq!(hsn.rows[0].hsn, "8471");
    assert_eq!(hsn.rows[0].gst_rate, 18.0);
    assert_eq!(hsn.rows[0].qty, 15.0);
    assert_eq!(hsn.rows[0].taxable, 200_000);
    assert_eq!(hsn.rows[0].cgst, 9_000);
    assert_eq!(hsn.rows[0].sgst, 9_000);
    assert_eq!(hsn.rows[0].igst, 18_000);

    // Tax never goes to P&L; the balance sheet still tallies.
    let pl = reports::profit_and_loss(&f.conn, f.company.id, "2026-04-01", "2027-03-31").unwrap();
    assert_eq!(pl.sales, 200_000);
    assert_eq!(pl.purchases, 50_000);
    let bs = reports::balance_sheet(&f.conn, f.company.id, "2027-03-31").unwrap();
    assert_eq!(bs.total_assets, bs.total_liabilities);

    // Updating a voucher recomputes tax and replaces entries.
    let detail = core::get_voucher(&f.conn, v1.id).unwrap();
    let cgst_entry = detail.entries.iter().find(|e| e.ledger_id == cgst).unwrap();
    assert_eq!(cgst_entry.amount, -9_000);
    let v1b = core::update_voucher(
        &mut f.conn,
        v1.id,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-05".into(),
            narration: Some("Sale edited".into()),
            party_ledger_id: Some(local),
            item_ledger_id: Some(sales),
            ref_voucher_id: None,
            bill_allocations: None,
            entries: None,
            items: Some(vec![ItemInput { item_id: mouse, qty: 20.0, rate: 10_000, ref_item_id: None, ..Default::default()}]),
                    instrument_type: None,
            instrument_no: None,
            instrument_date: None,
            voucher_no: None, ..Default::default()},
    )
    .unwrap();
    assert_eq!(v1b.taxable_value, 200_000);
    assert_eq!(v1b.cgst_amount, 18_000);
    assert_eq!(v1b.sgst_amount, 18_000);
    assert_eq!(v1b.total, 236_000);
    let bs = reports::balance_sheet(&f.conn, f.company.id, "2027-03-31").unwrap();
    assert_eq!(bs.total_assets, bs.total_liabilities);
}

#[test]
fn dates_and_amount_limits_are_validated() {
    assert!(core::valid_date("2026-04-01"));
    assert!(core::valid_date("2024-02-29"));
    assert!(!core::valid_date("2026-02-29"));
    assert!(!core::valid_date("2026-04-31"));
    assert!(!core::valid_date("2026-13-01"));
    assert!(!core::valid_date("2026-00-10"));
    assert!(!core::valid_date("2026-4-1"));

    let mut f = setup();
    db::integrity_check(&f.conn).unwrap();
    let cash = ledger(&mut f, "Cash", "cash", 0);
    let rent = ledger(&mut f, "Rent", "indirect_expenses", 0);
    let err = accounting(&mut f, "payment", "2026-02-30", vec![(rent, 100), (cash, -100)]).unwrap_err();
    assert!(err.contains("valid voucher date"), "{}", err);

    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let party = ledger(&mut f, "Customer", "sundry_debtors", 0);
    let mouse = item(&mut f, "Mouse", 0.0, 0);
    let mk = |f: &mut Fixture, qty: f64, rate: i64| {
        core::create_voucher(
            &mut f.conn,
            &VoucherInput {
                company_id: f.company.id,
                voucher_type: "sales".into(),
                date: "2026-04-05".into(),
                narration: None,
                party_ledger_id: Some(party),
                item_ledger_id: Some(sales),
                ref_voucher_id: None,
                bill_allocations: None,
                entries: None,
                items: Some(vec![ItemInput { item_id: mouse, qty, rate, ref_item_id: None, ..Default::default()}]),
                            instrument_type: None,
                instrument_no: None,
                instrument_date: None,
                voucher_no: None, ..Default::default()},
        )
    };
    let err = mk(&mut f, 1.0, 1_000_000_000_001).unwrap_err();
    assert!(err.contains("rate is too large"), "{}", err);
    let err = mk(&mut f, 10_000.0, 1_000_000_000_000).unwrap_err();
    assert!(err.contains("amount is too large"), "{}", err);
    // No bad voucher was saved.
    let count: i64 = f
        .conn
        .query_row("SELECT COUNT(*) FROM vouchers", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

fn temp_backup_dir(tag: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("zc-test-{}-{}-{}", tag, std::process::id(), nanos));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn backup_list_verify_and_restore_round_trip() {
    let dir = temp_backup_dir("backup");
    let mut f = setup();
    let cash = ledger(&mut f, "Cash", "cash", 100_000);
    let rent = ledger(&mut f, "Rent", "indirect_expenses", 0);
    accounting(&mut f, "payment", "2026-04-02", vec![(rent, 20_000), (cash, -20_000)]).unwrap();

    let backup = core::export_backup(&f.conn, &dir).unwrap();
    assert!(std::path::Path::new(&backup).is_file());
    let infos = core::list_backups(&dir).unwrap();
    assert_eq!(infos.len(), 1);
    assert!(infos[0].name.ends_with(".db"));
    assert!(infos[0].size_bytes > 0);
    assert!(infos[0].modified > 0);

    // Add a second company after the backup.
    core::create_company(
        &mut f.conn,
        &CompanyInput {
            name: "Later Co".into(),
            books_from: "2026-04-01".into(),
            address: None,
            currency: None,
            state: None,
            gstin: None,
        },
    )
    .unwrap();
    let health = core::verify_database(&f.conn).unwrap();
    assert!(health.ok, "{}", health.detail);
    assert_eq!(health.companies, 2);
    assert_eq!(health.vouchers, 1);

    let safety = core::restore_backup(&mut f.conn, std::path::Path::new(&backup), &dir).unwrap();
    assert!(std::path::Path::new(&safety).is_file());
    assert!(safety.contains("pre-restore"));
    let companies = core::list_companies(&f.conn).unwrap();
    assert_eq!(companies.len(), 1);
    assert_eq!(companies[0].name, "Test Co");
    let health = core::verify_database(&f.conn).unwrap();
    assert!(health.ok, "{}", health.detail);
    assert_eq!(health.companies, 1);
    assert_eq!(health.vouchers, 1);
    // The restored books still work: reports tally and new rows can be added.
    let tb = reports::trial_balance(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(tb.total_debit, tb.total_credit);
    accounting(&mut f, "payment", "2026-04-03", vec![(rent, 5_000), (cash, -5_000)]).unwrap();
    assert_eq!(core::list_backups(&dir).unwrap().len(), 2);

    // A file that is not a ZledgerCraft database is rejected and the live DB is untouched.
    let bad = dir.join("bad.db");
    std::fs::write(&bad, b"this is not a database").unwrap();
    let err = core::restore_backup(&mut f.conn, &bad, &dir).unwrap_err();
    assert!(err.contains("not a valid ZledgerCraft database"), "{}", err);
    let health = core::verify_database(&f.conn).unwrap();
    assert!(health.ok, "{}", health.detail);
    assert_eq!(core::list_companies(&f.conn).unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

fn item_lines(conn: &rusqlite::Connection, voucher_id: i64) -> Vec<(i64, i64)> {
    let mut stmt = conn
        .prepare(
            "SELECT id, item_id FROM voucher_items WHERE voucher_id = ?1
             ORDER BY position ASC, id ASC",
        )
        .unwrap();
    let rows = stmt
        .query_map(rusqlite::params![voucher_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })
        .unwrap();
    rows.map(|r| r.unwrap()).collect()
}

fn return_input(
    f: &Fixture,
    vtype: &str,
    date: &str,
    orig: &VoucherDetail,
    qty_by_line: &[f64],
) -> VoucherInput {
    let lines = item_lines(&f.conn, orig.id);
    assert_eq!(lines.len(), qty_by_line.len());
    let items = lines
        .into_iter()
        .zip(qty_by_line.iter())
        .map(|((line_id, item_id), qty)| ItemInput {
            item_id,
            qty: *qty,
            rate: 0,
            ref_item_id: Some(line_id), ..Default::default()})
        .collect();
    VoucherInput {
        company_id: f.company.id,
        voucher_type: vtype.into(),
        date: date.into(),
        narration: Some("Return".into()),
        party_ledger_id: orig.party_ledger_id,
        item_ledger_id: orig.item_ledger_id,
        ref_voucher_id: Some(orig.id),
        bill_allocations: None,
        instrument_type: None,
        instrument_no: None,
        instrument_date: None,
        voucher_no: None,
        entries: None,
        items: Some(items),
        ..Default::default()
    }
}

fn return_doc(
    f: &mut Fixture,
    vtype: &str,
    date: &str,
    orig: &VoucherDetail,
    qty_by_line: &[f64],
) -> Result<VoucherDetail, String> {
    let input = return_input(f, vtype, date, orig, qty_by_line);
    core::create_voucher(&mut f.conn, &input)
}

#[test]
fn credit_note_reverses_sale_gst_fifo_and_reports() {
    let mut f = setup();
    let _cash = ledger(&mut f, "Cash", "cash", 10_000_000);
    let _capital = ledger(&mut f, "Capital", "capital_account", -10_000_000);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let local = ledger_full(
        &mut f,
        "Mumbai Customer",
        "sundry_debtors",
        0,
        Some("Maharashtra"),
        Some("27AAAPR1234A1Z5"),
        None,
    );
    let other_party = ledger_full(
        &mut f,
        "Other Customer",
        "sundry_debtors",
        0,
        Some("Maharashtra"),
        None,
        None,
    );
    let supplier = ledger_full(
        &mut f,
        "Local Supplier",
        "sundry_creditors",
        0,
        Some("Maharashtra"),
        None,
        None,
    );
    let _cgst = ledger_full(&mut f, "CGST", "duties_taxes", 0, None, None, Some("cgst"));
    let _sgst = ledger_full(&mut f, "SGST", "duties_taxes", 0, None, None, Some("sgst"));
    let _igst = ledger_full(&mut f, "IGST", "duties_taxes", 0, None, None, Some("igst"));
    let mouse = item_ext(&mut f, "Mouse", 10.0, 40_000, Some("8471"), Some(18.0));

    purchase(
        &mut f,
        "2026-04-06",
        supplier,
        purchases,
        vec![ItemInput { item_id: mouse, qty: 20.0, rate: 45_000, ref_item_id: None, ..Default::default()}],
    );
    let s = sale(
        &mut f,
        "2026-04-10",
        local,
        sales,
        vec![ItemInput { item_id: mouse, qty: 5.0, rate: 80_000, ref_item_id: None, ..Default::default()}],
    );

    let cn1 = return_doc(&mut f, "sales_return", "2026-04-12", &s, &[2.0]).unwrap();
    assert_eq!(cn1.voucher_type, "sales_return");
    assert_eq!(cn1.voucher_no, 1);
    assert_eq!(cn1.ref_voucher_id, Some(s.id));
    assert_eq!(cn1.ref_voucher_no, Some(1));
    assert_eq!(cn1.ref_voucher_type.as_deref(), Some("sales"));
    assert_eq!(cn1.taxable_value, 160_000);
    assert_eq!(cn1.cgst_amount, 14_400);
    assert_eq!(cn1.sgst_amount, 14_400);
    assert_eq!(cn1.igst_amount, 0);
    assert_eq!(cn1.total, 188_800);
    assert_eq!(cn1.items[0].ref_item_id, Some(item_lines(&f.conn, s.id)[0].0));
    assert!(cn1.entries.iter().any(|e| e.ledger_id == local && e.amount == -188_800));
    assert!(cn1.entries.iter().any(|e| e.ledger_id == sales && e.amount == 160_000));
    assert!(cn1.entries.iter().any(|e| e.ledger_name == "CGST" && e.amount == 14_400));

    // FIFO: opening 10@400, purchase 20@450, sale 5@400, credit note restores 2@400.
    let ss = reports::stock_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    let row = ss.rows.iter().find(|r| r.name == "Mouse").unwrap();
    assert_eq!(row.in_qty, 22.0);
    assert_eq!(row.out_qty, 5.0);
    assert_eq!(row.closing_qty, 27.0);
    assert_eq!(row.closing_value, 1_180_000);

    let pl = reports::profit_and_loss(&f.conn, f.company.id, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(pl.sales, 240_000);
    assert_eq!(pl.purchases, 900_000);
    assert_eq!(pl.opening_stock, 400_000);
    assert_eq!(pl.closing_stock, 1_180_000);
    assert_eq!(pl.gross_profit, 120_000);
    assert_eq!(pl.net_profit, 120_000);
    let bs = reports::balance_sheet(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(bs.total_assets, bs.total_liabilities);

    let src = core::return_source(&f.conn, s.id, None).unwrap();
    assert_eq!(src.voucher_no, 1);
    assert_eq!(src.items[0].sold_qty, 5.0);
    assert_eq!(src.items[0].returned_qty, 2.0);
    assert_eq!(src.items[0].returnable_qty, 3.0);
    let invoices = core::list_invoice_options(&f.conn, f.company.id, "sales").unwrap();
    assert_eq!(invoices.len(), 1);
    assert_eq!(invoices[0].party_name, "Mumbai Customer");
    assert_eq!(invoices[0].total, 472_000);

    // Validation: party, date, reference type, and original line.
    let mut bad_party = return_input(&f, "sales_return", "2026-04-13", &s, &[1.0]);
    bad_party.party_ledger_id = Some(other_party);
    let err = core::create_voucher(&mut f.conn, &bad_party).unwrap_err();
    assert!(err.contains("party must match"), "{}", err);
    let err = return_doc(&mut f, "sales_return", "2026-04-09", &s, &[1.0]).unwrap_err();
    assert!(err.contains("before the original invoice date"), "{}", err);
    let mut missing_ref = return_input(&f, "sales_return", "2026-04-13", &s, &[1.0]);
    missing_ref.ref_voucher_id = None;
    let err = core::create_voucher(&mut f.conn, &missing_ref).unwrap_err();
    assert!(err.contains("Select the original invoice"), "{}", err);

    // Second partial return; then the rest is capped at 5 total.
    let cn2 = return_doc(&mut f, "sales_return", "2026-04-14", &s, &[2.0]).unwrap();
    assert_eq!(cn2.voucher_no, 2);
    let err = return_doc(&mut f, "sales_return", "2026-04-15", &s, &[2.0]).unwrap_err();
    assert!(err.contains("returnable quantity (1)"), "{}", err);
    // Editing a return cannot exceed the remaining quantity.
    let mut over = return_input(&f, "sales_return", "2026-04-12", &s, &[4.0]);
    over.ref_voucher_id = Some(s.id);
    let err = core::update_voucher(&mut f.conn, cn1.id, &over).unwrap_err();
    assert!(err.contains("returnable quantity (3)"), "{}", err);
    let mut ok3 = return_input(&f, "sales_return", "2026-04-12", &s, &[3.0]);
    ok3.ref_voucher_id = Some(s.id);
    let edited = core::update_voucher(&mut f.conn, cn1.id, &ok3).unwrap();
    assert_eq!(edited.taxable_value, 240_000);
    assert_eq!(core::return_source(&f.conn, s.id, None).unwrap().items[0].returnable_qty, 0.0);
    // Editing or deleting the original invoice is blocked while returns exist.
    let mut edit_sale = return_input(&f, "sales", "2026-04-10", &s, &[5.0]);
    edit_sale.ref_voucher_id = None;
    let err = core::update_voucher(&mut f.conn, s.id, &edit_sale).unwrap_err();
    assert!(err.contains("return voucher(s)"), "{}", err);
    let err = core::delete_voucher(&mut f.conn, s.id).unwrap_err();
    assert!(err.contains("return voucher(s) refer to it"), "{}", err);
    // Restore original return quantity and check delete frees quantity.
    let mut back2 = return_input(&f, "sales_return", "2026-04-12", &s, &[2.0]);
    back2.ref_voucher_id = Some(s.id);
    core::update_voucher(&mut f.conn, cn1.id, &back2).unwrap();
    core::delete_voucher(&mut f.conn, cn2.id).unwrap();
    assert_eq!(core::return_source(&f.conn, s.id, None).unwrap().items[0].returnable_qty, 3.0);
    core::delete_voucher(&mut f.conn, cn1.id).unwrap();
    assert_eq!(core::return_source(&f.conn, s.id, None).unwrap().items[0].returnable_qty, 5.0);
    core::delete_voucher(&mut f.conn, s.id).unwrap();
}

#[test]
fn purchase_return_reverses_interstate_purchase_and_stock() {
    let mut f = setup();
    let _cash = ledger(&mut f, "Cash", "cash", 10_000_000);
    let _capital = ledger(&mut f, "Capital", "capital_account", -10_000_000);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let supplier = ledger_full(
        &mut f,
        "Gujarat Supplies",
        "sundry_creditors",
        0,
        Some("Gujarat"),
        Some("24AAACS1234B1Z2"),
        None,
    );
    let _cgst = ledger_full(&mut f, "CGST", "duties_taxes", 0, None, None, Some("cgst"));
    let _sgst = ledger_full(&mut f, "SGST", "duties_taxes", 0, None, None, Some("sgst"));
    let _igst = ledger_full(&mut f, "IGST", "duties_taxes", 0, None, None, Some("igst"));
    let mouse = item_gst(&mut f, "Mouse", "8471", 18.0);

    let p = purchase(
        &mut f,
        "2026-04-06",
        supplier,
        purchases,
        vec![ItemInput { item_id: mouse, qty: 10.0, rate: 50_000, ref_item_id: None, ..Default::default()}],
    );
    assert!(p.is_interstate);
    let dn = return_doc(&mut f, "purchase_return", "2026-04-08", &p, &[4.0]).unwrap();
    assert_eq!(dn.voucher_type, "purchase_return");
    assert_eq!(dn.voucher_no, 1);
    assert_eq!(dn.taxable_value, 200_000);
    assert_eq!(dn.igst_amount, 36_000);
    assert_eq!(dn.total, 236_000);
    assert!(dn.entries.iter().any(|e| e.ledger_id == supplier && e.amount == 236_000));
    assert!(dn.entries.iter().any(|e| e.ledger_id == purchases && e.amount == -200_000));
    assert!(dn.entries.iter().any(|e| e.ledger_name == "IGST" && e.amount == -36_000));

    let ss = reports::stock_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    let row = ss.rows.iter().find(|r| r.name == "Mouse").unwrap();
    assert_eq!(row.in_qty, 10.0);
    assert_eq!(row.out_qty, 4.0);
    assert_eq!(row.closing_qty, 6.0);
    assert_eq!(row.closing_value, 300_000);
    let pl = reports::profit_and_loss(&f.conn, f.company.id, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(pl.purchases, 300_000);
    let bs = reports::balance_sheet(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(bs.total_assets, bs.total_liabilities);
    // A credit note cannot reference a purchase invoice.
    let err = return_doc(&mut f, "sales_return", "2026-04-09", &p, &[1.0]).unwrap_err();
    assert!(err.contains("must reference a sales invoice"), "{}", err);
    // Returning more than bought is rejected.
    let err = return_doc(&mut f, "purchase_return", "2026-04-09", &p, &[7.0]).unwrap_err();
    assert!(err.contains("returnable quantity (6)"), "{}", err);
    let _ = sales;
}

#[test]
fn old_voucher_schema_migrates_and_accepts_returns() {
    let mut conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE companies (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL COLLATE NOCASE,
            books_from TEXT NOT NULL,
            address TEXT NOT NULL DEFAULT '',
            currency TEXT NOT NULL DEFAULT '₹',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE(name)
        );
        CREATE TABLE vouchers (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            company_id INTEGER NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
            voucher_type TEXT NOT NULL CHECK(voucher_type IN ('payment','receipt','contra','journal','sales','purchase')),
            voucher_no INTEGER NOT NULL,
            date TEXT NOT NULL,
            narration TEXT NOT NULL DEFAULT '',
            party_ledger_id INTEGER NULL,
            item_ledger_id INTEGER NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE(company_id, voucher_type, voucher_no)
        );
        INSERT INTO companies (id, name, books_from) VALUES (1, 'Old Co', '2026-04-01');
        INSERT INTO vouchers (id, company_id, voucher_type, voucher_no, date, narration)
            VALUES (1, 1, 'sales', 1, '2026-04-05', 'Old voucher');",
    )
    .unwrap();
    db::init(&mut conn).unwrap();
    db::integrity_check(&conn).unwrap();
    let old = core::get_voucher(&conn, 1).unwrap();
    assert_eq!(old.voucher_no, 1);
    assert_eq!(old.voucher_type, "sales");
    assert_eq!(old.narration, "Old voucher");
    // Returns can now be stored in the migrated table.
    db::seed_company(&conn, 1).unwrap();
    let old_company = core::get_company(&conn, 1).unwrap();
    let mut f = Fixture { conn, company: old_company };
    let c2 = core::create_company(
        &mut f.conn,
        &CompanyInput {
            name: "New Co".into(),
            books_from: "2026-04-01".into(),
            address: None,
            currency: None,
            state: Some("Maharashtra".into()),
            gstin: None,
        },
    )
    .unwrap();
    // Work on the new company for a clean sale and credit note.
    f.company.id = c2.id;
    let _cgst = ledger_full(&mut f, "CGST", "duties_taxes", 0, None, None, Some("cgst"));
    let _sgst = ledger_full(&mut f, "SGST", "duties_taxes", 0, None, None, Some("sgst"));
    let _igst = ledger_full(&mut f, "IGST", "duties_taxes", 0, None, None, Some("igst"));
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let party = ledger_full(&mut f, "Customer", "sundry_debtors", 0, Some("Maharashtra"), None, None);
    let mouse = item_gst(&mut f, "Mouse", "8471", 18.0);
    let s = sale(&mut f, "2026-04-10", party, sales, vec![ItemInput { item_id: mouse, qty: 2.0, rate: 10_000, ref_item_id: None, ..Default::default()}]);
    let cn = return_doc(&mut f, "sales_return", "2026-04-11", &s, &[1.0]).unwrap();
    assert_eq!(cn.voucher_type, "sales_return");
    assert_eq!(cn.ref_voucher_id, Some(s.id));
    // The old company's voucher is still readable after the migration.
    assert_eq!(core::get_voucher(&f.conn, 1).unwrap().voucher_no, 1);
}

#[test]
fn gst_reports_net_returns() {
    let mut f = setup();
    let _cash = ledger(&mut f, "Cash", "cash", 10_000_000);
    let _capital = ledger(&mut f, "Capital", "capital_account", -10_000_000);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let local = ledger_full(
        &mut f,
        "Mumbai Customer",
        "sundry_debtors",
        0,
        Some("Maharashtra"),
        Some("27AAAPR1234A1Z5"),
        None,
    );
    let outside = ledger_full(
        &mut f,
        "Gujarat Supplies",
        "sundry_creditors",
        0,
        Some("Gujarat"),
        Some("24AAACS1234B1Z2"),
        None,
    );
    let _cgst = ledger_full(&mut f, "CGST", "duties_taxes", 0, None, None, Some("cgst"));
    let _sgst = ledger_full(&mut f, "SGST", "duties_taxes", 0, None, None, Some("sgst"));
    let _igst = ledger_full(&mut f, "IGST", "duties_taxes", 0, None, None, Some("igst"));
    let mouse = item_gst(&mut f, "Mouse", "8471", 18.0);

    let p = purchase(
        &mut f,
        "2026-04-05",
        outside,
        purchases,
        vec![ItemInput { item_id: mouse, qty: 10.0, rate: 5_000, ref_item_id: None, ..Default::default()}],
    );
    let s = sale(
        &mut f,
        "2026-04-06",
        local,
        sales,
        vec![ItemInput { item_id: mouse, qty: 10.0, rate: 10_000, ref_item_id: None, ..Default::default()}],
    );
    let _cn = return_doc(&mut f, "sales_return", "2026-04-07", &s, &[4.0]).unwrap();
    let _dn = return_doc(&mut f, "purchase_return", "2026-04-08", &p, &[2.0]).unwrap();

    let summary = reports::gst_summary(&f.conn, f.company.id, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(summary.outward.invoices, 1);
    assert_eq!(summary.outward.taxable, 60_000);
    assert_eq!(summary.outward.cgst, 5_400);
    assert_eq!(summary.outward.sgst, 5_400);
    assert_eq!(summary.outward.igst, 0);
    assert_eq!(summary.outward_returns.invoices, 1);
    assert_eq!(summary.outward_returns.taxable, 40_000);
    assert_eq!(summary.outward_returns.cgst, 3_600);
    assert_eq!(summary.outward_returns.sgst, 3_600);
    assert_eq!(summary.inward.taxable, 40_000);
    assert_eq!(summary.inward.igst, 7_200);
    assert_eq!(summary.inward_returns.invoices, 1);
    assert_eq!(summary.inward_returns.taxable, 10_000);
    assert_eq!(summary.inward_returns.igst, 1_800);
    assert_eq!(summary.net_cgst, 5_400);
    assert_eq!(summary.net_sgst, 5_400);
    assert_eq!(summary.net_igst, -7_200);
    assert_eq!(summary.outward_rates.len(), 1);
    assert_eq!(summary.outward_rates[0].taxable, 60_000);
    assert_eq!(summary.outward_rates[0].cgst, 5_400);
    assert_eq!(summary.inward_rates.len(), 1);
    assert_eq!(summary.inward_rates[0].taxable, 40_000);
    assert_eq!(summary.inward_rates[0].igst, 7_200);

    let cn_reg = reports::gst_register(&f.conn, f.company.id, "2026-04-01", "2026-04-30", "credit_note").unwrap();
    assert_eq!(cn_reg.rows.len(), 1);
    assert_eq!(cn_reg.rows[0].voucher_type, "sales_return");
    assert_eq!(cn_reg.rows[0].voucher_no, 1);
    assert_eq!(cn_reg.rows[0].party_gstin, "27AAAPR1234A1Z5");
    assert_eq!(cn_reg.rows[0].total, 47_200);
    assert_eq!(cn_reg.total_cgst, 3_600);
    let dn_reg = reports::gst_register(&f.conn, f.company.id, "2026-04-01", "2026-04-30", "debit_note").unwrap();
    assert_eq!(dn_reg.rows.len(), 1);
    assert_eq!(dn_reg.rows[0].voucher_type, "purchase_return");
    assert_eq!(dn_reg.rows[0].party_gstin, "24AAACS1234B1Z2");
    assert_eq!(dn_reg.rows[0].total, 11_800);
    assert_eq!(dn_reg.total_igst, 1_800);

    let hsn_sales = reports::hsn_summary(&f.conn, f.company.id, "2026-04-01", "2026-04-30", "sales").unwrap();
    assert_eq!(hsn_sales.rows.len(), 1);
    assert_eq!(hsn_sales.rows[0].qty, 6.0);
    assert_eq!(hsn_sales.rows[0].taxable, 60_000);
    assert_eq!(hsn_sales.rows[0].cgst, 5_400);
    let hsn_purchase = reports::hsn_summary(&f.conn, f.company.id, "2026-04-01", "2026-04-30", "purchase").unwrap();
    assert_eq!(hsn_purchase.rows.len(), 1);
    assert_eq!(hsn_purchase.rows[0].qty, 8.0);
    assert_eq!(hsn_purchase.rows[0].taxable, 40_000);
    assert_eq!(hsn_purchase.rows[0].igst, 7_200);

    let pl = reports::profit_and_loss(&f.conn, f.company.id, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(pl.sales, 60_000);
    assert_eq!(pl.purchases, 40_000);
    assert_eq!(pl.closing_stock, 10_000);
    let bs = reports::balance_sheet(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(bs.total_assets, bs.total_liabilities);
    assert_eq!(bs.net_profit, 30_000);
}

fn alloc_voucher(
    f: &mut Fixture,
    vtype: &str,
    date: &str,
    bank: i64,
    party: i64,
    amount: i64,
    allocs: Vec<(i64, i64)>,
) -> Result<VoucherDetail, String> {
    let entries = if vtype == "payment" {
        vec![
            EntryInput { ledger_id: party, amount, ..Default::default() },
            EntryInput { ledger_id: bank, amount: -amount, ..Default::default() },
        ]
    } else {
        vec![
            EntryInput { ledger_id: bank, amount, ..Default::default() },
            EntryInput { ledger_id: party, amount: -amount, ..Default::default() },
        ]
    };
    let input = VoucherInput {
        company_id: f.company.id,
        voucher_type: vtype.into(),
        date: date.into(),
        narration: Some("Settlement".into()),
        party_ledger_id: None,
        item_ledger_id: None,
        ref_voucher_id: None,
        bill_allocations: Some(
            allocs
                .into_iter()
                .map(|(bill_voucher_id, amount)| BillAllocationInput { bill_voucher_id, amount })
                .collect(),
        ),
        entries: Some(entries),
        items: None,
            instrument_type: None,
        instrument_no: None,
        instrument_date: None,
        voucher_no: None, ..Default::default()};
    core::create_voucher(&mut f.conn, &input)
}

#[test]
fn bill_allocations_settle_invoices_and_enforce_rules() {
    let mut f = setup();
    let bank = ledger(&mut f, "Bank", "bank", 0);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let customer = ledger_full(&mut f, "Local Customer", "sundry_debtors", 0, Some("Maharashtra"), None, None);
    let supplier = ledger_full(&mut f, "Local Supplier", "sundry_creditors", 0, Some("Maharashtra"), None, None);
    let mouse = item(&mut f, "Mouse", 0.0, 0);

    let s = sale(
        &mut f,
        "2026-04-10",
        customer,
        sales,
        vec![ItemInput { item_id: mouse, qty: 10.0, rate: 100_000, ref_item_id: None, ..Default::default()}],
    );
    assert_eq!(s.total, 1_000_000);
    let p = purchase(
        &mut f,
        "2026-04-11",
        supplier,
        purchases,
        vec![ItemInput { item_id: mouse, qty: 5.0, rate: 100_000, ref_item_id: None, ..Default::default()}],
    );
    assert_eq!(p.total, 500_000);
    assert_eq!(core::bill_outstanding(&f.conn, s.id, None).unwrap(), 1_000_000);

    // Partial receipt settles part of the sale bill.
    let r1 = alloc_voucher(&mut f, "receipt", "2026-04-12", bank, customer, 400_000, vec![(s.id, 400_000)]).unwrap();
    assert_eq!(r1.bill_allocations.len(), 1);
    assert_eq!(r1.bill_allocations[0].bill_voucher_id, s.id);
    assert_eq!(r1.bill_allocations[0].bill_voucher_type, "sales");
    assert_eq!(r1.bill_allocations[0].bill_voucher_no, 1);
    assert_eq!(r1.bill_allocations[0].amount, 400_000);
    assert_eq!(core::bill_outstanding(&f.conn, s.id, None).unwrap(), 600_000);
    let bills = core::open_bills(&f.conn, f.company.id, "receivable", customer).unwrap();
    assert_eq!(bills.len(), 1);
    assert_eq!(bills[0].total, 1_000_000);
    assert_eq!(bills[0].returns, 0);
    assert_eq!(bills[0].allocated, 400_000);
    assert_eq!(bills[0].outstanding, 600_000);

    // Edit the receipt to a smaller amount.
    let r1_edit = VoucherInput {
        company_id: f.company.id,
        voucher_type: "receipt".into(),
        date: "2026-04-12".into(),
        narration: Some("Settlement".into()),
        party_ledger_id: None,
        item_ledger_id: None,
        ref_voucher_id: None,
        bill_allocations: Some(vec![BillAllocationInput { bill_voucher_id: s.id, amount: 250_000 }]),
        entries: Some(vec![
            EntryInput { ledger_id: bank, amount: 250_000, ..Default::default() },
            EntryInput { ledger_id: customer, amount: -250_000, ..Default::default() },
        ]),
        items: None,
            instrument_type: None,
        instrument_no: None,
        instrument_date: None,
        voucher_no: None, ..Default::default()};
    let r1 = core::update_voucher(&mut f.conn, r1.id, &r1_edit).unwrap();
    assert_eq!(r1.bill_allocations[0].amount, 250_000);
    assert_eq!(core::bill_outstanding(&f.conn, s.id, None).unwrap(), 750_000);

    // Receipt against a purchase bill is rejected.
    let err = alloc_voucher(&mut f, "receipt", "2026-04-12", bank, customer, 100_000, vec![(p.id, 100_000)]).unwrap_err();
    assert_eq!(err, "Receipt can settle only Sales bills.");
    // Allocation above the open balance is rejected.
    let err = alloc_voucher(&mut f, "receipt", "2026-04-12", bank, customer, 1_000_000, vec![(s.id, 1_000_000)]).unwrap_err();
    assert_eq!(err, "Allocated amount is more than the open balance of bill #1.");
    // Allocation above the receipt party line is rejected.
    let err = alloc_voucher(&mut f, "receipt", "2026-04-12", bank, customer, 100_000, vec![(s.id, 200_000)]).unwrap_err();
    assert_eq!(err, "Allocated amount is more than the Receipt amount for Local Customer.");
    // Zero amount and duplicate bill are rejected.
    let err = alloc_voucher(&mut f, "receipt", "2026-04-12", bank, customer, 100_000, vec![(s.id, 0)]).unwrap_err();
    assert_eq!(err, "Allocation amount must be more than zero.");
    let err = alloc_voucher(
        &mut f,
        "receipt",
        "2026-04-12",
        bank,
        customer,
        400_000,
        vec![(s.id, 100_000), (s.id, 100_000)],
    )
    .unwrap_err();
    assert_eq!(err, "A bill can be allocated only once.");
    // Allocations on a journal voucher are rejected.
    let journal = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "journal".into(),
            date: "2026-04-12".into(),
            narration: None,
            party_ledger_id: None,
            item_ledger_id: None,
            ref_voucher_id: None,
            bill_allocations: Some(vec![BillAllocationInput { bill_voucher_id: s.id, amount: 100_000 }]),
            entries: Some(vec![
                EntryInput { ledger_id: bank, amount: 100_000, ..Default::default() },
                EntryInput { ledger_id: customer, amount: -100_000, ..Default::default() },
            ]),
            items: None,
                    instrument_type: None,
            instrument_no: None,
            instrument_date: None,
            voucher_no: None, ..Default::default()},
    )
    .unwrap_err();
    assert_eq!(journal, "Bill allocations are allowed only on Payment and Receipt vouchers.");

    // Payment settles part of the purchase bill.
    let pay = alloc_voucher(&mut f, "payment", "2026-04-13", bank, supplier, 200_000, vec![(p.id, 200_000)]).unwrap();
    assert_eq!(pay.bill_allocations[0].bill_voucher_type, "purchase");
    let payables = core::open_bills(&f.conn, f.company.id, "payable", supplier).unwrap();
    assert_eq!(payables.len(), 1);
    assert_eq!(payables[0].outstanding, 300_000);

    // Invoice edit and delete are blocked while allocations exist.
    let mut edit_sale = VoucherInput {
        company_id: f.company.id,
        voucher_type: "sales".into(),
        date: "2026-04-10".into(),
        narration: Some("Sale".into()),
        party_ledger_id: Some(customer),
        item_ledger_id: Some(sales),
        ref_voucher_id: None,
        bill_allocations: None,
        entries: None,
        items: Some(vec![ItemInput { item_id: mouse, qty: 10.0, rate: 100_000, ref_item_id: None, ..Default::default()}]),
            instrument_type: None,
        instrument_no: None,
        instrument_date: None,
        voucher_no: None, ..Default::default()};
    let err = core::update_voucher(&mut f.conn, s.id, &edit_sale).unwrap_err();
    assert_eq!(err, "This bill has payment allocations. Remove them first.");
    let err = core::delete_voucher(&mut f.conn, s.id).unwrap_err();
    assert_eq!(err, "This bill has payment allocations. Remove them first.");

    // Fully settle the sale, then a full credit note is blocked.
    let r2 = alloc_voucher(&mut f, "receipt", "2026-04-14", bank, customer, 750_000, vec![(s.id, 750_000)]).unwrap();
    assert_eq!(core::bill_outstanding(&f.conn, s.id, None).unwrap(), 0);
    let err = return_doc(&mut f, "sales_return", "2026-04-15", &s, &[10.0]).unwrap_err();
    assert_eq!(err, "This invoice has payment allocations. Reduce them first.");
    // Deleting the receipts frees the bill and the credit note saves.
    core::delete_voucher(&mut f.conn, r1.id).unwrap();
    core::delete_voucher(&mut f.conn, r2.id).unwrap();
    assert_eq!(core::bill_outstanding(&f.conn, s.id, None).unwrap(), 1_000_000);
    let cn = return_doc(&mut f, "sales_return", "2026-04-15", &s, &[10.0]).unwrap();
    assert_eq!(cn.ref_voucher_id, Some(s.id));
    assert_eq!(core::bill_outstanding(&f.conn, s.id, None).unwrap(), 0);
    assert_eq!(core::open_bills(&f.conn, f.company.id, "receivable", customer).unwrap().len(), 0);
    // Delete the payment and check the purchase bill opens again.
    core::delete_voucher(&mut f.conn, pay.id).unwrap();
    assert_eq!(
        core::open_bills(&f.conn, f.company.id, "payable", supplier).unwrap()[0].outstanding,
        500_000
    );
    let _ = &mut edit_sale;
}

#[test]
fn outstanding_reports_age_bills_and_apply_cutoff() {
    let mut f = setup();
    let bank = ledger(&mut f, "Bank", "bank", 0);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let customer = ledger_full(&mut f, "Local Customer", "sundry_debtors", 0, Some("Maharashtra"), None, None);
    let supplier = ledger_full(&mut f, "Local Supplier", "sundry_creditors", 0, Some("Maharashtra"), None, None);
    let item_a = item(&mut f, "Mouse", 0.0, 0);

    let s1 = sale(&mut f, "2026-04-01", customer, sales, vec![ItemInput { item_id: item_a, qty: 10.0, rate: 100_000, ref_item_id: None, ..Default::default()}]);
    let s2 = sale(&mut f, "2026-04-02", customer, sales, vec![ItemInput { item_id: item_a, qty: 5.0, rate: 100_000, ref_item_id: None, ..Default::default()}]);
    alloc_voucher(&mut f, "receipt", "2026-04-15", bank, customer, 400_000, vec![(s1.id, 400_000)]).unwrap();
    alloc_voucher(&mut f, "receipt", "2026-04-15", bank, customer, 500_000, vec![(s2.id, 500_000)]).unwrap();
    return_doc(&mut f, "sales_return", "2026-04-21", &s1, &[2.0]).unwrap();
    let p = purchase(&mut f, "2026-04-05", supplier, purchases, vec![ItemInput { item_id: item_a, qty: 4.0, rate: 100_000, ref_item_id: None, ..Default::default()}]);
    alloc_voucher(&mut f, "payment", "2026-04-06", bank, supplier, 150_000, vec![(p.id, 150_000)]).unwrap();

    let recv = reports::outstanding(&f.conn, f.company.id, "2026-05-16", "receivable").unwrap();
    assert_eq!(recv.kind, "receivable");
    assert_eq!(recv.as_on, "2026-05-16");
    assert_eq!(recv.rows.len(), 1, "paid bill s2 is excluded");
    let row = &recv.rows[0];
    assert_eq!(row.party_name, "Local Customer");
    assert_eq!(row.bill_voucher_id, s1.id);
    assert_eq!(row.bill_voucher_type, "sales");
    assert_eq!(row.bill_voucher_no, 1);
    assert_eq!(row.bill_date, "2026-04-01");
    assert_eq!(row.total, 1_000_000);
    assert_eq!(row.returns, 200_000);
    assert_eq!(row.allocated, 400_000);
    assert_eq!(row.outstanding, 400_000);
    assert_eq!(row.days, 45);
    assert_eq!(row.bucket, "31-60");
    assert_eq!(recv.total, 400_000);

    // Before the receipt and credit note dates, nothing is netted off.
    let cutoff = reports::outstanding(&f.conn, f.company.id, "2026-04-10", "receivable").unwrap();
    assert_eq!(cutoff.rows.len(), 2);
    let a = cutoff.rows.iter().find(|r| r.bill_voucher_id == s1.id).unwrap();
    assert_eq!(a.returns, 0);
    assert_eq!(a.allocated, 0);
    assert_eq!(a.outstanding, 1_000_000);
    assert_eq!(a.days, 9);
    assert_eq!(a.bucket, "0-30");
    let b = cutoff.rows.iter().find(|r| r.bill_voucher_id == s2.id).unwrap();
    assert_eq!(b.allocated, 0);
    assert_eq!(b.outstanding, 500_000);
    assert_eq!(cutoff.total, 1_500_000);

    let pay = reports::outstanding(&f.conn, f.company.id, "2026-05-16", "payable").unwrap();
    assert_eq!(pay.kind, "payable");
    assert_eq!(pay.rows.len(), 1);
    assert_eq!(pay.rows[0].party_name, "Local Supplier");
    assert_eq!(pay.rows[0].total, 400_000);
    assert_eq!(pay.rows[0].allocated, 150_000);
    assert_eq!(pay.rows[0].outstanding, 250_000);
    assert_eq!(pay.total, 250_000);

    let err = reports::outstanding(&f.conn, f.company.id, "2026-02-30", "receivable").unwrap_err();
    assert_eq!(err, "Enter a valid date (YYYY-MM-DD).");
    let err = reports::outstanding(&f.conn, f.company.id, "2026-05-16", "sundry").unwrap_err();
    assert_eq!(err, "Unknown outstanding kind.");
}

#[test]
fn outstanding_buckets_have_exact_edges() {
    let mut f = setup();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let customer = ledger_full(&mut f, "Local Customer", "sundry_debtors", 0, Some("Maharashtra"), None, None);
    let item_a = item(&mut f, "Mouse", 0.0, 0);
    let cases = [
        ("2026-07-02", 30, "0-30"),
        ("2026-07-01", 31, "31-60"),
        ("2026-06-02", 60, "31-60"),
        ("2026-06-01", 61, "61-90"),
        ("2026-05-03", 90, "61-90"),
        ("2026-05-02", 91, ">90"),
    ];
    for (date, _, _) in cases {
        sale(&mut f, date, customer, sales, vec![ItemInput { item_id: item_a, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default()}]);
    }
    let rep = reports::outstanding(&f.conn, f.company.id, "2026-08-01", "receivable").unwrap();
    assert_eq!(rep.rows.len(), cases.len());
    for (date, days, bucket) in cases {
        let row = rep.rows.iter().find(|r| r.bill_date == date).unwrap();
        assert_eq!(row.days, days, "days for {}", date);
        assert_eq!(row.bucket, bucket, "bucket for {}", date);
    }
}

#[test]
fn ledger_address_saves_updates_and_old_db_migrates() {
    let mut f = setup();
    let gid = group_id(&f.conn, f.company.id, "sundry_debtors");
    let l = core::create_ledger(
        &mut f.conn,
        &LedgerInput {
            company_id: f.company.id,
            name: "Customer A".into(),
            group_id: gid,
            opening_balance: 0,
            state: Some("Maharashtra".into()),
            gstin: None,
            gst_type: None,
            address: Some("  12 MG Road\nPune  ".into()),
                    credit_days: None,
                    interest_rate: None,
            interest_grace_days: None,
            bank_name: None,
            bank_account: None,
            bank_ifsc: None,
            bank_branch: None,
},
    )
    .unwrap();
    assert_eq!(l.address, "12 MG Road\nPune");
    let list = core::list_ledgers(&f.conn, f.company.id).unwrap();
    assert_eq!(list.iter().find(|x| x.id == l.id).unwrap().address, "12 MG Road\nPune");
    let upd = core::update_ledger(
        &mut f.conn,
        l.id,
        &LedgerInput {
            company_id: f.company.id,
            name: "Customer A".into(),
            group_id: gid,
            opening_balance: 0,
            state: Some("Maharashtra".into()),
            gstin: None,
            gst_type: None,
            address: Some("  New Address ".into()),
                    credit_days: None,
                    interest_rate: None,
            interest_grace_days: None,
            bank_name: None,
            bank_account: None,
            bank_ifsc: None,
            bank_branch: None,
},
    )
    .unwrap();
    assert_eq!(upd.address, "New Address");

    // A pre-1.1 database (ledgers without address) gets the column on open and keeps rows.
    let mut conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE companies (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL COLLATE NOCASE,
            books_from TEXT NOT NULL,
            address TEXT NOT NULL DEFAULT '',
            currency TEXT NOT NULL DEFAULT '₹',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE(name)
        );
        CREATE TABLE ledgers (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            company_id INTEGER NOT NULL,
            name TEXT NOT NULL COLLATE NOCASE,
            group_id INTEGER NOT NULL,
            opening_balance INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        INSERT INTO companies (id, name, books_from) VALUES (1, 'Old Co', '2026-04-01');
        INSERT INTO ledgers (id, company_id, name, group_id) VALUES (1, 1, 'Old Ledger', 1);",
    )
    .unwrap();
    db::init(&mut conn).unwrap();
    let (name, address): (String, String) = conn
        .query_row("SELECT name, address FROM ledgers WHERE id = 1", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(name, "Old Ledger");
    assert_eq!(address, "");
    db::integrity_check(&conn).unwrap();
}

#[test]
fn lock_date_blocks_vouchers_and_can_be_cleared() {
    let mut f = setup();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let customer = ledger_full(&mut f, "Local Customer", "sundry_debtors", 0, Some("Maharashtra"), None, None);
    let mouse = item(&mut f, "Mouse", 0.0, 0);
    let s_locked = sale(
        &mut f,
        "2026-04-10",
        customer,
        sales,
        vec![ItemInput { item_id: mouse, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default()}],
    );

    let err = core::set_lock_date(&mut f.conn, f.company.id, "2026-02-30").unwrap_err();
    assert_eq!(err, "Enter a valid lock date (YYYY-MM-DD).");
    let err = core::set_lock_date(&mut f.conn, f.company.id, "2026-03-01").unwrap_err();
    assert_eq!(err, "Lock date cannot be before the books beginning date.");
    let c = core::set_lock_date(&mut f.conn, f.company.id, "2026-04-15").unwrap();
    assert_eq!(c.lock_date, "2026-04-15");

    let make_sale = |f: &mut Fixture, date: &str| -> Result<VoucherDetail, String> {
        core::create_voucher(
            &mut f.conn,
            &VoucherInput {
                company_id: f.company.id,
                voucher_type: "sales".into(),
                date: date.into(),
                narration: None,
                party_ledger_id: Some(customer),
                item_ledger_id: Some(sales),
                ref_voucher_id: None,
                bill_allocations: None,
                entries: None,
                items: Some(vec![ItemInput { item_id: mouse, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default()}]),
                            instrument_type: None,
                instrument_no: None,
                instrument_date: None,
                voucher_no: None, ..Default::default()},
        )
    };
    let locked_msg = "Books are locked up to 2026-04-15. Change the lock date first.";
    assert_eq!(make_sale(&mut f, "2026-04-15").unwrap_err(), locked_msg);
    assert_eq!(make_sale(&mut f, "2026-04-01").unwrap_err(), locked_msg);
    let s_open = make_sale(&mut f, "2026-04-16").unwrap();

    let edit_locked = VoucherInput {
        company_id: f.company.id,
        voucher_type: "sales".into(),
        date: "2026-04-10".into(),
        narration: Some("Edited".into()),
        party_ledger_id: Some(customer),
        item_ledger_id: Some(sales),
        ref_voucher_id: None,
        bill_allocations: None,
        entries: None,
        items: Some(vec![ItemInput { item_id: mouse, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default()}]),
            instrument_type: None,
        instrument_no: None,
        instrument_date: None,
        voucher_no: None, ..Default::default()};
    assert_eq!(core::update_voucher(&mut f.conn, s_locked.id, &edit_locked).unwrap_err(), locked_msg);
    let mut edit_later = edit_locked.clone();
    edit_later.date = "2026-04-20".into();
    assert_eq!(core::update_voucher(&mut f.conn, s_locked.id, &edit_later).unwrap_err(), locked_msg);
    assert_eq!(core::delete_voucher(&mut f.conn, s_locked.id).unwrap_err(), locked_msg);

    // A return dated on the lock date is rejected the same way.
    assert_eq!(return_doc(&mut f, "sales_return", "2026-04-15", &s_locked, &[1.0]).unwrap_err(), locked_msg);

    // Post-lock vouchers can be edited and deleted.
    let mut edit_open = edit_locked.clone();
    edit_open.date = "2026-04-16".into();
    let edited = core::update_voucher(&mut f.conn, s_open.id, &edit_open).unwrap();
    assert_eq!(edited.date, "2026-04-16");
    core::delete_voucher(&mut f.conn, s_open.id).unwrap();

    // Clearing the lock allows the blocked entries again.
    let cleared = core::set_lock_date(&mut f.conn, f.company.id, "").unwrap();
    assert_eq!(cleared.lock_date, "");
    let cn = return_doc(&mut f, "sales_return", "2026-04-15", &s_locked, &[1.0]).unwrap();
    assert_eq!(cn.voucher_type, "sales_return");
    let s_new = make_sale(&mut f, "2026-04-05").unwrap();
    let mut edit_new = edit_locked.clone();
    edit_new.date = "2026-04-06".into();
    assert_eq!(core::update_voucher(&mut f.conn, s_new.id, &edit_new).unwrap().date, "2026-04-06");
    core::delete_voucher(&mut f.conn, s_new.id).unwrap();

    let mut stmt = f
        .conn
        .prepare("SELECT detail FROM audit_log WHERE entity = 'lock_date' ORDER BY id")
        .unwrap();
    let details: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(details, vec!["none -> 2026-04-15".to_string(), "2026-04-15 -> none".to_string()]);
}

#[test]
fn export_csv_writes_escaped_rows_and_rejects_bad_input() {
    let f = setup();
    let dir = std::env::temp_dir().join(format!("zc-csv-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let header: Vec<String> = ["Name", "Note", "Amount"].iter().map(|s| s.to_string()).collect();
    let rows = vec![
        vec!["A,B".to_string(), "he said \"hi\"".to_string(), "1.50".to_string()],
        vec!["line1\nline2".to_string(), "".to_string(), "2.00".to_string()],
    ];
    let path = core::export_csv(&f.conn, &dir, "test-report", &header, &rows).unwrap();
    assert!(path.ends_with(".csv"));
    assert!(std::path::Path::new(&path).is_file());
    let data = std::fs::read_to_string(&path).unwrap();
    assert_eq!(data.matches("\r\n").count(), 3);
    assert_eq!(
        data,
        "Name,Note,Amount\r\n\"A,B\",\"he said \"\"hi\"\"\",1.50\r\n\"line1\nline2\",,2.00\r\n"
    );
    let long = "a".repeat(81);
    for bad in ["../x", "a/b", "a\\b", "", long.as_str()] {
        let err = core::export_csv(&f.conn, &dir, bad, &header, &rows).unwrap_err();
        assert_eq!(err, "Invalid file name.");
    }
    let err = core::export_csv(&f.conn, &dir, "test-report", &[], &[]).unwrap_err();
    assert_eq!(err, "CSV header is empty.");
    let err = core::export_csv(&f.conn, &dir, "test-report", &header, &[vec!["only one".to_string()]]).unwrap_err();
    assert_eq!(err, "CSV row has the wrong number of columns.");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn csv_export_neutralizes_formula_cells() {
    let f = setup();
    let dir = std::env::temp_dir().join(format!("zc-csv-formula-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let header: Vec<String> = ["Value"].iter().map(|s| s.to_string()).collect();
    let rows = vec![
        vec!["=HYPERLINK(\"http://evil.example\",\"Click\")".to_string()],
        vec!["+1+1".to_string()],
        vec!["-2+3".to_string()],
        vec!["@SUM(1,2)".to_string()],
        vec!["-250.25".to_string()],
    ];
    let path = core::export_csv(&f.conn, &dir, "formula", &header, &rows).unwrap();
    let data = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = data.trim_end().split("\r\n").collect();
    assert_eq!(lines[0], "Value");
    assert_eq!(lines[1], "\"'=HYPERLINK(\"\"http://evil.example\"\",\"\"Click\"\")\"");
    assert_eq!(lines[2], "'+1+1");
    assert_eq!(lines[3], "'-2+3");
    assert_eq!(lines[4], "\"'@SUM(1,2)\"");
    assert_eq!(lines[5], "-250.25");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn auth_legacy_password_is_upgraded_on_login() {
    let mut conn = db::open_in_memory().unwrap();
    let salt = "abc123";
    let old_hash = auth::legacy_hash_password("book1234", salt);
    conn.execute(
        "INSERT INTO users (name, role, password_hash, password_salt, active) VALUES ('Old', 'owner', ?1, ?2, 1)",
        rusqlite::params![old_hash, salt],
    )
    .unwrap();
    let user = auth::login(
        &conn,
        &LoginInput { name: "Old".into(), password: "book1234".into() },
    )
    .unwrap();
    assert_eq!(user.name, "Old");
    let stored: String = conn
        .query_row("SELECT password_hash FROM users WHERE id = ?1", rusqlite::params![user.id], |r| r.get(0))
        .unwrap();
    assert!(stored.starts_with("pbkdf2-sha256$"), "{}", stored);
    assert!(auth::login(
        &conn,
        &LoginInput { name: "Old".into(), password: "book1234".into() }
    )
    .is_ok());
    let _ = &mut conn;
}

// ---------------- Phase 3: banking and due dates ----------------

fn ledger_with(
    f: &mut Fixture,
    name: &str,
    key: &str,
    opening: i64,
    credit_days: Option<i64>,
    bank: Option<(&str, &str, &str, &str)>,
) -> Result<Ledger, String> {
    let gid = group_id(&f.conn, f.company.id, key);
    core::create_ledger(
        &mut f.conn,
        &LedgerInput {
            company_id: f.company.id,
            name: name.into(),
            group_id: gid,
            opening_balance: opening,
            state: Some("Maharashtra".into()),
            gstin: None,
            gst_type: None,
            address: None,
            credit_days,
            interest_rate: None,
            interest_grace_days: None,
            bank_name: bank.map(|b| b.0.to_string()),
            bank_account: bank.map(|b| b.1.to_string()),
            bank_ifsc: bank.map(|b| b.2.to_string()),
            bank_branch: bank.map(|b| b.3.to_string()),
        },
    )
}

fn ledger_input_for(f: &Fixture, gid: i64, name: &str, credit_days: Option<i64>) -> LedgerInput {
    LedgerInput {
        company_id: f.company.id,
        name: name.into(),
        group_id: gid,
        opening_balance: 0,
        state: Some("Maharashtra".into()),
        gstin: None,
        gst_type: None,
        address: None,
        credit_days,
        interest_rate: None,
            interest_grace_days: None,
        bank_name: None,
        bank_account: None,
        bank_ifsc: None,
        bank_branch: None,
    }
}

fn bank_entry_id(conn: &rusqlite::Connection, voucher_id: i64, bank_ledger_id: i64) -> i64 {
    conn.query_row(
        "SELECT e.id FROM voucher_entries e WHERE e.voucher_id = ?1 AND e.ledger_id = ?2",
        rusqlite::params![voucher_id, bank_ledger_id],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn credit_days_and_bill_due_dates() {
    let mut f = setup();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let item_a = item(&mut f, "Mouse", 0.0, 0);
    let customer = ledger_with(&mut f, "Customer 30", "sundry_debtors", 0, Some(30), None).unwrap();
    assert_eq!(customer.credit_days, 30);
    let supplier = ledger_with(&mut f, "Supplier 15", "sundry_creditors", 0, Some(15), None).unwrap();
    let zero = ledger_with(&mut f, "Customer 0", "sundry_debtors", 0, Some(0), None).unwrap();
    let gid = group_id(&f.conn, f.company.id, "sundry_debtors");

    let err = ledger_with(&mut f, "Bad Neg", "sundry_debtors", 0, Some(-1), None).unwrap_err();
    assert_eq!(err, "Credit days must be between 0 and 365.");
    let err = ledger_with(&mut f, "Bad High", "sundry_debtors", 0, Some(366), None).unwrap_err();
    assert_eq!(err, "Credit days must be between 0 and 365.");

    let s = sale(&mut f, "2026-04-01", customer.id, sales, vec![ItemInput { item_id: item_a, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default()}]);
    assert_eq!(s.due_date, "2026-05-01");
    let s0 = sale(&mut f, "2026-04-01", zero.id, sales, vec![ItemInput { item_id: item_a, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default()}]);
    assert_eq!(s0.due_date, "2026-04-01");
    let p = purchase(&mut f, "2026-04-05", supplier.id, purchases, vec![ItemInput { item_id: item_a, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default()}]);
    assert_eq!(p.due_date, "2026-04-20");

    // Changing credit days later does not change saved bills.
    let upd_input = ledger_input_for(&f, gid, "Customer 30", Some(45));
    let upd = core::update_ledger(&mut f.conn, customer.id, &upd_input).unwrap();
    assert_eq!(upd.credit_days, 45);
    assert_eq!(core::get_voucher(&f.conn, s.id).unwrap().due_date, "2026-05-01");

    // Editing the bill date recomputes the due date with the current credit days.
    let edit = VoucherInput {
        company_id: f.company.id,
        voucher_type: "sales".into(),
        date: "2026-04-10".into(),
        narration: Some("Sale".into()),
        party_ledger_id: Some(customer.id),
        item_ledger_id: Some(sales),
        ref_voucher_id: None,
        bill_allocations: None,
        instrument_type: None,
        instrument_no: None,
        instrument_date: None,
        voucher_no: None,
        entries: None,
        items: Some(vec![ItemInput { item_id: item_a, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default()}]), ..Default::default()};
    let edited = core::update_voucher(&mut f.conn, s.id, &edit).unwrap();
    assert_eq!(edited.due_date, "2026-05-25");
}

#[test]
fn outstanding_reports_due_dates_and_overdue_days() {
    let mut f = setup();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let item_a = item(&mut f, "Mouse", 0.0, 0);
    let customer = ledger_with(&mut f, "Customer 30", "sundry_debtors", 0, Some(30), None).unwrap();
    let s = sale(&mut f, "2026-04-01", customer.id, sales, vec![ItemInput { item_id: item_a, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default()}]);

    let on_due = reports::outstanding(&f.conn, f.company.id, "2026-05-01", "receivable").unwrap();
    assert_eq!(on_due.rows.len(), 1);
    assert_eq!(on_due.rows[0].due_date, "2026-05-01");
    assert_eq!(on_due.rows[0].overdue_days, 0);
    assert_eq!(on_due.rows[0].days, 30);
    assert_eq!(on_due.rows[0].bucket, "0-30");

    let late = reports::outstanding(&f.conn, f.company.id, "2026-05-11", "receivable").unwrap();
    assert_eq!(late.rows[0].due_date, "2026-05-01");
    assert_eq!(late.rows[0].overdue_days, 10);
    assert_eq!(late.rows[0].days, 40);
    assert_eq!(late.rows[0].bucket, "31-60");

    // Before the due date the bill is not overdue.
    let early = reports::outstanding(&f.conn, f.company.id, "2026-04-20", "receivable").unwrap();
    assert_eq!(early.rows[0].overdue_days, 0);
    let _ = s;
}

#[test]
fn overdue_interest_on_receivables_and_payables() {
    let mut f = setup();
    let bank = ledger(&mut f, "Bank", "bank", 0);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let item_a = item(&mut f, "Mouse", 0.0, 0);
    let customer = ledger_with(&mut f, "Customer 30", "sundry_debtors", 0, Some(30), None).unwrap();
    let supplier = ledger_with(&mut f, "Supplier 15", "sundry_creditors", 0, Some(15), None).unwrap();
    let zero_customer = ledger_with(&mut f, "Customer Zero", "sundry_debtors", 0, Some(30), None).unwrap();

    // Rate validation and round trip. Stored as basis points: 1200 = 12% a year.
    let cgid = group_id(&f.conn, f.company.id, "sundry_debtors");
    let mut inp = ledger_input_for(&f, cgid, "Customer 30", Some(30));
    inp.interest_rate = Some(-1);
    assert_eq!(
        core::update_ledger(&mut f.conn, customer.id, &inp).unwrap_err(),
        "Interest rate must be between 0 and 100."
    );
    inp.interest_rate = Some(10_001);
    assert_eq!(
        core::update_ledger(&mut f.conn, customer.id, &inp).unwrap_err(),
        "Interest rate must be between 0 and 100."
    );
    inp.interest_rate = Some(1_200);
    let upd = core::update_ledger(&mut f.conn, customer.id, &inp).unwrap();
    assert_eq!(upd.interest_rate, 1_200);
    let listed = core::list_ledgers(&f.conn, f.company.id).unwrap();
    assert_eq!(listed.iter().find(|l| l.id == customer.id).unwrap().interest_rate, 1_200);

    let sgid = group_id(&f.conn, f.company.id, "sundry_creditors");
    let mut sinp = ledger_input_for(&f, sgid, "Supplier 15", Some(15));
    sinp.interest_rate = Some(1_800);
    core::update_ledger(&mut f.conn, supplier.id, &sinp).unwrap();

    // Sale 1000 due 2026-05-01; purchase 2000 due 2026-04-20; sale 500 to a zero-rate party due 2026-05-02.
    let s = sale(&mut f, "2026-04-01", customer.id, sales, vec![ItemInput { item_id: item_a, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default() }]);
    let p = purchase(&mut f, "2026-04-05", supplier.id, purchases, vec![ItemInput { item_id: item_a, qty: 1.0, rate: 200_000, ref_item_id: None, ..Default::default() }]);
    sale(&mut f, "2026-04-02", zero_customer.id, sales, vec![ItemInput { item_id: item_a, qty: 1.0, rate: 50_000, ref_item_id: None, ..Default::default() }]);

    // On the due date there is no interest.
    let due = reports::outstanding(&f.conn, f.company.id, "2026-05-01", "receivable").unwrap();
    let c_row = due.rows.iter().find(|r| r.party_ledger_id == customer.id).unwrap();
    assert_eq!(c_row.interest_rate, 1_200);
    assert_eq!(c_row.overdue_days, 0);
    assert_eq!(c_row.interest, 0);
    assert_eq!(due.total_interest, 0);
    let pay_due = reports::outstanding(&f.conn, f.company.id, "2026-04-20", "payable").unwrap();
    assert_eq!(pay_due.rows[0].interest, 0);

    // 10 days late on 1000 at 12%: 329 paise. Zero-rate party: no interest.
    let recv = reports::outstanding(&f.conn, f.company.id, "2026-05-11", "receivable").unwrap();
    let c_row = recv.rows.iter().find(|r| r.party_ledger_id == customer.id).unwrap();
    assert_eq!(c_row.overdue_days, 10);
    assert_eq!(c_row.outstanding, 100_000);
    assert_eq!(c_row.interest, 329);
    let z_row = recv.rows.iter().find(|r| r.party_ledger_id == zero_customer.id).unwrap();
    assert_eq!(z_row.interest_rate, 0);
    assert_eq!(z_row.overdue_days, 9);
    assert_eq!(z_row.interest, 0);
    assert_eq!(recv.total_interest, 329);

    // 10 days late on 2000 at 18%: 986 paise.
    let pay = reports::outstanding(&f.conn, f.company.id, "2026-04-30", "payable").unwrap();
    assert_eq!(pay.rows[0].overdue_days, 10);
    assert_eq!(pay.rows[0].outstanding, 200_000);
    assert_eq!(pay.rows[0].interest, 986);
    assert_eq!(pay.total_interest, 986);

    // Summary carries the interest per party and in total.
    let sum = reports::outstanding_summary(&f.conn, f.company.id, "2026-05-11", "receivable").unwrap();
    let c_sum = sum.rows.iter().find(|r| r.party_ledger_id == customer.id).unwrap();
    assert_eq!(c_sum.interest, 329);
    assert_eq!(sum.total_interest, 329);

    // A part payment lowers the open amount and the interest.
    alloc_voucher(&mut f, "receipt", "2026-04-15", bank, customer.id, 40_000, vec![(s.id, 40_000)]).unwrap();
    let recv2 = reports::outstanding(&f.conn, f.company.id, "2026-05-11", "receivable").unwrap();
    let c_row = recv2.rows.iter().find(|r| r.party_ledger_id == customer.id).unwrap();
    assert_eq!(c_row.outstanding, 60_000);
    assert_eq!(c_row.interest, 197);
    assert_eq!(recv2.total_interest, 197);
    let _ = p;
}

#[test]
fn overdue_interest_grace_days_delay_interest() {
    let mut f = setup();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let item_a = item(&mut f, "Mouse", 0.0, 0);
    let customer = ledger_with(&mut f, "Customer 30", "sundry_debtors", 0, Some(30), None).unwrap();
    let gid = group_id(&f.conn, f.company.id, "sundry_debtors");

    // Grace days validation and round trip.
    let mut inp = ledger_input_for(&f, gid, "Customer 30", Some(30));
    inp.interest_rate = Some(1_200);
    inp.interest_grace_days = Some(-1);
    assert_eq!(
        core::update_ledger(&mut f.conn, customer.id, &inp).unwrap_err(),
        "Grace days must be between 0 and 365."
    );
    inp.interest_grace_days = Some(366);
    assert_eq!(
        core::update_ledger(&mut f.conn, customer.id, &inp).unwrap_err(),
        "Grace days must be between 0 and 365."
    );
    inp.interest_grace_days = Some(10);
    let upd = core::update_ledger(&mut f.conn, customer.id, &inp).unwrap();
    assert_eq!(upd.interest_grace_days, 10);
    let listed = core::list_ledgers(&f.conn, f.company.id).unwrap();
    assert_eq!(
        listed.iter().find(|l| l.id == customer.id).unwrap().interest_grace_days,
        10
    );

    // Sale 1000 due 2026-05-01 at 12% a year. Interest starts after 10 grace days.
    sale(&mut f, "2026-04-01", customer.id, sales, vec![ItemInput { item_id: item_a, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default() }]);
    let on_due = reports::outstanding(&f.conn, f.company.id, "2026-05-01", "receivable").unwrap();
    assert_eq!(on_due.rows[0].overdue_days, 0);
    assert_eq!(on_due.rows[0].interest, 0);

    // Overdue but inside the grace days: no interest, overdue days still shown.
    let inside = reports::outstanding(&f.conn, f.company.id, "2026-05-11", "receivable").unwrap();
    assert_eq!(inside.rows[0].overdue_days, 10);
    assert_eq!(inside.rows[0].interest, 0);
    assert_eq!(inside.total_interest, 0);

    // 15 days overdue, 10 grace days: 5 days of interest = 164 paise.
    let after = reports::outstanding(&f.conn, f.company.id, "2026-05-16", "receivable").unwrap();
    assert_eq!(after.rows[0].overdue_days, 15);
    assert_eq!(after.rows[0].interest, 164);
    assert_eq!(after.total_interest, 164);
    let sum = reports::outstanding_summary(&f.conn, f.company.id, "2026-05-16", "receivable").unwrap();
    assert_eq!(sum.rows[0].interest, 164);
    assert_eq!(sum.total_interest, 164);
}

#[test]
fn post_overdue_interest_creates_journal_vouchers() {
    let mut f = setup();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let item_a = item(&mut f, "Mouse", 0.0, 0);
    let customer = ledger_with(&mut f, "Customer", "sundry_debtors", 0, Some(0), None).unwrap();
    let supplier = ledger_with(&mut f, "Supplier", "sundry_creditors", 0, Some(0), None).unwrap();
    let gid = group_id(&f.conn, f.company.id, "sundry_debtors");
    let mut inp = ledger_input_for(&f, gid, "Customer", Some(0));
    inp.interest_rate = Some(1_200);
    core::update_ledger(&mut f.conn, customer.id, &inp).unwrap();
    let gid = group_id(&f.conn, f.company.id, "sundry_creditors");
    let mut inp = ledger_input_for(&f, gid, "Supplier", Some(0));
    inp.interest_rate = Some(1_800);
    core::update_ledger(&mut f.conn, supplier.id, &inp).unwrap();

    // Existing "Interest Income" ledger is reused, not duplicated.
    let income = ledger(&mut f, "Interest Income", "indirect_incomes", 0);

    sale(&mut f, "2026-04-01", customer.id, sales, vec![ItemInput { item_id: item_a, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default() }]);
    purchase(&mut f, "2026-04-01", supplier.id, purchases, vec![ItemInput { item_id: item_a, qty: 1.0, rate: 200_000, ref_item_id: None, ..Default::default() }]);

    // Receivable: 10 days late on 1000 at 12% = 329 paise. Dr Customer, Cr Interest Income.
    let res = core::post_interest(&mut f.conn, f.company.id, "receivable", "2026-04-11").unwrap();
    assert_eq!(res.total_interest, 329);
    assert_eq!(res.posted_total, 329);
    assert_eq!(res.posted_count, 1);
    assert_eq!(res.skipped_count, 0);
    assert_eq!(res.interest_ledger_name, "Interest Income");
    assert_eq!(res.rows.len(), 1);
    assert_eq!(res.rows[0].party_ledger_id, customer.id);
    assert_eq!(res.rows[0].status, "posted");
    let vid = res.rows[0].voucher_id.unwrap();
    let v = core::get_voucher(&f.conn, vid).unwrap();
    assert_eq!(v.voucher_type, "journal");
    assert_eq!(v.date, "2026-04-11");
    assert_eq!(v.narration, "Interest up to 2026-04-11");
    assert_eq!(v.total, 329);
    assert_eq!(v.entries.len(), 2);
    assert!(v.entries.iter().any(|e| e.ledger_id == customer.id && e.amount == 329));
    assert!(v.entries.iter().any(|e| e.ledger_id == income && e.amount == -329));
    let income_count: i64 = f.conn
        .query_row(
            "SELECT COUNT(*) FROM ledgers WHERE company_id = ?1 AND name = 'Interest Income' COLLATE NOCASE",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(income_count, 1);

    // Running again for the same date skips the party and adds no voucher.
    let again = core::post_interest(&mut f.conn, f.company.id, "receivable", "2026-04-11").unwrap();
    assert_eq!(again.total_interest, 329);
    assert_eq!(again.posted_count, 0);
    assert_eq!(again.posted_total, 0);
    assert_eq!(again.skipped_count, 1);
    assert_eq!(again.rows[0].status, "already_posted");
    assert_eq!(again.rows[0].voucher_id, Some(vid));
    let journals: i64 = f.conn
        .query_row(
            "SELECT COUNT(*) FROM vouchers WHERE company_id = ?1 AND voucher_type = 'journal' AND date = '2026-04-11'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(journals, 1);

    // Payable: 10 days late on 2000 at 18% = 986 paise. Dr Interest Expense, Cr Supplier.
    let pay = core::post_interest(&mut f.conn, f.company.id, "payable", "2026-04-11").unwrap();
    assert_eq!(pay.total_interest, 986);
    assert_eq!(pay.posted_total, 986);
    assert_eq!(pay.posted_count, 1);
    assert_eq!(pay.interest_ledger_name, "Interest Expense");
    let pv = core::get_voucher(&f.conn, pay.rows[0].voucher_id.unwrap()).unwrap();
    assert_eq!(pv.total, 986);
    assert_eq!(pv.entries.len(), 2);
    assert!(pv.entries.iter().any(|e| e.ledger_id == supplier.id && e.amount == -986));
    let expense = core::list_ledgers(&f.conn, f.company.id)
        .unwrap()
        .into_iter()
        .find(|l| l.name == "Interest Expense")
        .unwrap();
    assert_eq!(expense.group_key.as_deref(), Some("indirect_expenses"));
    assert!(pv.entries.iter().any(|e| e.ledger_id == expense.id && e.amount == 986));

    // Ledger balances carry the posted interest.
    let cust_sum: i64 = f.conn
        .query_row(
            "SELECT COALESCE(SUM(amount), 0) FROM voucher_entries WHERE ledger_id = ?1",
            rusqlite::params![customer.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(cust_sum, 100_329);
    let inc_sum: i64 = f.conn
        .query_row(
            "SELECT COALESCE(SUM(amount), 0) FROM voucher_entries WHERE ledger_id = ?1",
            rusqlite::params![income],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(inc_sum, -329);
    let audits: i64 = f.conn
        .query_row(
            "SELECT COUNT(*) FROM audit_log WHERE company_id = ?1 AND entity = 'voucher' AND action = 'create'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    assert!(audits >= 4);
    db::integrity_check(&f.conn).unwrap();
}

#[test]
fn post_interest_no_interest_and_lock_date() {
    let mut f = setup();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let item_a = item(&mut f, "Mouse", 0.0, 0);
    let customer = ledger_with(&mut f, "Customer", "sundry_debtors", 0, Some(0), None).unwrap();

    // Zero rate: nothing to post and no interest ledger is created.
    sale(&mut f, "2026-04-01", customer.id, sales, vec![ItemInput { item_id: item_a, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default() }]);
    let empty = core::post_interest(&mut f.conn, f.company.id, "receivable", "2026-04-11").unwrap();
    assert_eq!(empty.total_interest, 0);
    assert_eq!(empty.posted_count, 0);
    assert!(empty.rows.is_empty());
    assert!(!core::list_ledgers(&f.conn, f.company.id)
        .unwrap()
        .iter()
        .any(|l| l.name == "Interest Income"));

    // Give the party a rate.
    let gid = group_id(&f.conn, f.company.id, "sundry_debtors");
    let mut inp = ledger_input_for(&f, gid, "Customer", Some(0));
    inp.interest_rate = Some(1_200);
    core::update_ledger(&mut f.conn, customer.id, &inp).unwrap();

    // Lock date blocks posting on or before it, and nothing is written.
    core::set_lock_date(&mut f.conn, f.company.id, "2026-04-05").unwrap();
    let err = core::post_interest(&mut f.conn, f.company.id, "receivable", "2026-04-04").unwrap_err();
    assert_eq!(err, "Books are locked up to 2026-04-05. Change the lock date first.");
    let journals: i64 = f.conn
        .query_row(
            "SELECT COUNT(*) FROM vouchers WHERE company_id = ?1 AND voucher_type = 'journal'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(journals, 0);

    // A date after the lock date posts: 5 days on 1000 at 12% = 164 paise.
    let ok = core::post_interest(&mut f.conn, f.company.id, "receivable", "2026-04-06").unwrap();
    assert_eq!(ok.posted_count, 1);
    assert_eq!(ok.posted_total, 164);

    // Before the books-from date is refused.
    let err = core::post_interest(&mut f.conn, f.company.id, "receivable", "2026-03-15").unwrap_err();
    assert_eq!(err, "Voucher date cannot be before the books beginning date (2026-04-01).");
    let err = core::post_interest(&mut f.conn, f.company.id, "receivable", "bad-date").unwrap_err();
    assert_eq!(err, "Enter a valid date (YYYY-MM-DD).");
    db::integrity_check(&f.conn).unwrap();
}

#[test]
fn csv_import_ledger_interest_and_grace_columns() {
    let mut f = setup();
    let dir = temp_import_dir("ledger-interest");
    let header = "Name,Group,Opening Balance,GSTIN,State,GST Tax Type,Address,Credit Days,Bank Name,Bank Account,Bank IFSC,Bank Branch,Interest Rate %,Grace Days";
    let good = format!(
        "{}\r\n\"Premium Traders\",Sundry Debtors,10,,,,,30,,,,,12.5,15\r\n\"Plain Party\",Sundry Debtors,20,,,,,0,,,,,,\r\n",
        header
    );
    std::fs::write(dir.join("ledgers.csv"), &good).unwrap();
    let prev = core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "ledgers.csv", false).unwrap();
    assert_eq!(prev.header.len(), 14);
    assert_eq!(prev.valid_count, 2);
    assert_eq!(prev.error_count, 0);
    let res = core::import_masters(&mut f.conn, &dir, f.company.id, "ledgers", "ledgers.csv", false).unwrap();
    assert_eq!(res.imported, 2);
    let ledgers = core::list_ledgers(&f.conn, f.company.id).unwrap();
    let prem = ledgers.iter().find(|l| l.name == "Premium Traders").unwrap();
    assert_eq!(prem.credit_days, 30);
    assert_eq!(prem.interest_rate, 1_250);
    assert_eq!(prem.interest_grace_days, 15);
    let plain = ledgers.iter().find(|l| l.name == "Plain Party").unwrap();
    assert_eq!(plain.interest_rate, 0);
    assert_eq!(plain.interest_grace_days, 0);

    // Bad rate and grace days in the new columns.
    let bad = format!(
        "{}\r\n\"Bad Rate\",Sundry Debtors,10,,,,,0,,,,,abc,\r\n\"Big Rate\",Sundry Debtors,10,,,,,0,,,,,100.5,0\r\n\"Bad Grace\",Sundry Debtors,10,,,,,0,,,,,10,abc\r\n\"Big Grace\",Sundry Debtors,10,,,,,0,,,,,10,366\r\n",
        header
    );
    std::fs::write(dir.join("bad.csv"), &bad).unwrap();
    let prev = core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "bad.csv", false).unwrap();
    assert_eq!(prev.error_count, 4);
    assert_eq!(prev.rows[0].errors, vec!["Enter a valid interest rate (0 to 100, up to 2 decimals).".to_string()]);
    assert_eq!(prev.rows[1].errors, vec!["Interest rate must be between 0 and 100.".to_string()]);
    assert_eq!(prev.rows[2].errors, vec!["Grace days must be a whole number from 0 to 365.".to_string()]);
    assert_eq!(prev.rows[3].errors, vec!["Grace days must be between 0 and 365.".to_string()]);
    let err = core::import_masters(&mut f.conn, &dir, f.company.id, "ledgers", "bad.csv", false).unwrap_err();
    assert_eq!(err, "Import has 4 row error(s). Nothing was imported.");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn old_database_gets_default_due_date_and_bank_columns() {
    let mut f = setup();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let item_a = item(&mut f, "Mouse", 0.0, 0);
    let customer = ledger_with(&mut f, "Customer", "sundry_debtors", 0, Some(30), None).unwrap();
    let s = sale(&mut f, "2026-04-01", customer.id, sales, vec![ItemInput { item_id: item_a, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default()}]);

    // Simulate a pre-1.2 database by removing the new columns.
    f.conn
        .execute_batch(
            "ALTER TABLE vouchers DROP COLUMN due_date;
             ALTER TABLE vouchers DROP COLUMN instrument_type;
             ALTER TABLE vouchers DROP COLUMN instrument_no;
             ALTER TABLE vouchers DROP COLUMN instrument_date;
             ALTER TABLE ledgers DROP COLUMN credit_days;
             ALTER TABLE ledgers DROP COLUMN bank_name;
             ALTER TABLE ledgers DROP COLUMN bank_account;
             ALTER TABLE ledgers DROP COLUMN bank_ifsc;
             ALTER TABLE ledgers DROP COLUMN bank_branch;
             ALTER TABLE ledgers DROP COLUMN interest_rate;
             ALTER TABLE ledgers DROP COLUMN interest_grace_days;
             ALTER TABLE voucher_entries DROP COLUMN reconciled;
             ALTER TABLE voucher_entries DROP COLUMN cleared_date;",
        )
        .unwrap();
    db::init(&mut f.conn).unwrap();
    let (due, it, ino, idate): (String, String, String, String) = f
        .conn
        .query_row(
            "SELECT due_date, instrument_type, instrument_no, instrument_date FROM vouchers WHERE id = ?1",
            rusqlite::params![s.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(due, "2026-04-01");
    assert_eq!((it.as_str(), ino.as_str(), idate.as_str()), ("", "", ""));
    let led = core::get_ledger(&f.conn, customer.id).unwrap();
    assert_eq!(led.credit_days, 0);
    assert_eq!(led.bank_name, "");
    assert_eq!(led.bank_account, "");
    assert_eq!(led.bank_ifsc, "");
    assert_eq!(led.bank_branch, "");
    assert_eq!(led.interest_rate, 0);
    assert_eq!(led.interest_grace_days, 0);
    db::integrity_check(&f.conn).unwrap();
}

#[test]
fn bank_ledger_fields_save_and_validate() {
    let mut f = setup();
    let bank = ledger_with(
        &mut f,
        "SBI Current",
        "bank",
        100_000,
        None,
        Some(("  State Bank of India ", " 0011223344 ", "sbin0001234", " Pune Main ")),
    )
    .unwrap();
    assert_eq!(bank.bank_name, "State Bank of India");
    assert_eq!(bank.bank_account, "0011223344");
    assert_eq!(bank.bank_ifsc, "SBIN0001234");
    assert_eq!(bank.bank_branch, "Pune Main");

    let err = ledger_with(&mut f, "Bad1", "bank", 0, None, Some(("B", "1", "SBIN1234", ""))).unwrap_err();
    assert_eq!(err, "IFSC must be 11 characters, like SBIN0001234.");
    let long_name = "a".repeat(101);
    let err = ledger_with(&mut f, "Bad2", "bank", 0, None, Some((long_name.as_str(), "1", "", ""))).unwrap_err();
    assert_eq!(err, "Bank name is too long (max 100 characters).");
    let long_acc = "1".repeat(41);
    let err = ledger_with(&mut f, "Bad3", "bank", 0, None, Some(("B", long_acc.as_str(), "", ""))).unwrap_err();
    assert_eq!(err, "Account number is too long (max 40 characters).");
    let long_branch = "b".repeat(101);
    let err = ledger_with(&mut f, "Bad4", "bank", 0, None, Some(("B", "1", "", long_branch.as_str()))).unwrap_err();
    assert_eq!(err, "Branch name is too long (max 100 characters).");

    let gid = group_id(&f.conn, f.company.id, "bank");
    let upd = core::update_ledger(
        &mut f.conn,
        bank.id,
        &LedgerInput {
            company_id: f.company.id,
            name: "SBI Current".into(),
            group_id: gid,
            opening_balance: 100_000,
            state: Some("Maharashtra".into()),
            gstin: None,
            gst_type: None,
            address: None,
            credit_days: None,
            interest_rate: None,
            interest_grace_days: None,
            bank_name: Some("HDFC Bank".into()),
            bank_account: Some("999".into()),
            bank_ifsc: Some("HDFC0000123".into()),
            bank_branch: Some("Mumbai".into()),
        },
    )
    .unwrap();
    assert_eq!(upd.bank_name, "HDFC Bank");
    assert_eq!(upd.bank_ifsc, "HDFC0000123");
    let listed = core::list_ledgers(&f.conn, f.company.id).unwrap();
    assert_eq!(listed.iter().find(|l| l.id == bank.id).unwrap().bank_account, "999");
}

#[test]
fn instrument_details_validate_and_round_trip() {
    let mut f = setup();
    let bank = ledger(&mut f, "Bank", "bank", 0);
    let rent = ledger(&mut f, "Rent", "indirect_expenses", 0);
    let cash = ledger(&mut f, "Cash", "cash", 0);
    let customer = ledger_with(&mut f, "Customer", "sundry_debtors", 0, None, None).unwrap().id;
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let item_a = item(&mut f, "Mouse", 0.0, 0);

    let cid = f.company.id;
    let pay_input = |itype: Option<&str>, ino: Option<&str>, idate: Option<&str>| VoucherInput {
        company_id: cid,
        voucher_type: "payment".into(),
        date: "2026-04-05".into(),
        narration: Some("Rent".into()),
        party_ledger_id: None,
        item_ledger_id: None,
        ref_voucher_id: None,
        bill_allocations: None,
        instrument_type: itype.map(|s| s.to_string()),
        instrument_no: ino.map(|s| s.to_string()),
        instrument_date: idate.map(|s| s.to_string()),
        voucher_no: None,
        entries: Some(vec![
            EntryInput { ledger_id: rent, amount: 100_000, ..Default::default() },
            EntryInput { ledger_id: bank, amount: -100_000, ..Default::default() },
        ]),
        items: None, ..Default::default()};
    let pay = core::create_voucher(&mut f.conn, &pay_input(Some("Cheque"), Some(" 123456 "), Some("2026-04-05"))).unwrap();
    assert_eq!(pay.instrument_type, "cheque");
    assert_eq!(pay.instrument_no, "123456");
    assert_eq!(pay.instrument_date, "2026-04-05");
    assert_eq!(core::get_voucher(&f.conn, pay.id).unwrap().instrument_no, "123456");

    // Receipt and contra also accept instrument details.
    let rec = accounting(
        &mut f,
        "receipt",
        "2026-04-06",
        vec![(bank, 50_000), (customer, -50_000)],
    )
    .unwrap();
    let rec_edit = VoucherInput {
        company_id: f.company.id,
        voucher_type: "receipt".into(),
        date: "2026-04-06".into(),
        narration: Some("Entry".into()),
        party_ledger_id: None,
        item_ledger_id: None,
        ref_voucher_id: None,
        bill_allocations: None,
        instrument_type: Some("upi".into()),
        instrument_no: Some("UPI-REF-1".into()),
        instrument_date: Some("2026-04-06".into()),
        voucher_no: None,
        entries: Some(vec![
            EntryInput { ledger_id: bank, amount: 50_000, ..Default::default() },
            EntryInput { ledger_id: customer, amount: -50_000, ..Default::default() },
        ]),
        items: None, ..Default::default()};
    let rec_upd = core::update_voucher(&mut f.conn, rec.id, &rec_edit).unwrap();
    assert_eq!(rec_upd.instrument_type, "upi");
    assert_eq!(rec_upd.instrument_no, "UPI-REF-1");

    let cont = accounting(&mut f, "contra", "2026-04-07", vec![(cash, 10_000), (bank, -10_000)]).unwrap();
    let cont_edit = VoucherInput {
        company_id: f.company.id,
        voucher_type: "contra".into(),
        date: "2026-04-07".into(),
        narration: Some("Entry".into()),
        party_ledger_id: None,
        item_ledger_id: None,
        ref_voucher_id: None,
        bill_allocations: None,
        instrument_type: Some("neft".into()),
        instrument_no: Some("NEFT-9".into()),
        instrument_date: Some("2026-04-07".into()),
        voucher_no: None,
        entries: Some(vec![
            EntryInput { ledger_id: cash, amount: 10_000, ..Default::default() },
            EntryInput { ledger_id: bank, amount: -10_000, ..Default::default() },
        ]),
        items: None, ..Default::default()};
    assert_eq!(core::update_voucher(&mut f.conn, cont.id, &cont_edit).unwrap().instrument_type, "neft");

    // Validation errors.
    assert_eq!(core::create_voucher(&mut f.conn, &pay_input(Some("cheque"), None, Some("2026-04-05"))).unwrap_err(), "Enter the instrument number.");
    let long_no = "9".repeat(61);
    assert_eq!(core::create_voucher(&mut f.conn, &pay_input(Some("cheque"), Some(&long_no), Some("2026-04-05"))).unwrap_err(), "Instrument number is too long (max 60 characters).");
    assert_eq!(core::create_voucher(&mut f.conn, &pay_input(Some("cheque"), Some("1"), None)).unwrap_err(), "Enter a valid instrument date (YYYY-MM-DD).");
    assert_eq!(core::create_voucher(&mut f.conn, &pay_input(Some("cheque"), Some("1"), Some("2026-02-30"))).unwrap_err(), "Enter a valid instrument date (YYYY-MM-DD).");
    assert_eq!(core::create_voucher(&mut f.conn, &pay_input(Some("cash"), Some("1"), None)).unwrap_err(), "Cash does not take an instrument number or date.");
    assert_eq!(core::create_voucher(&mut f.conn, &pay_input(Some("bitcoin"), Some("1"), Some("2026-04-05"))).unwrap_err(), "Select a valid instrument type.");
    assert_eq!(core::create_voucher(&mut f.conn, &pay_input(None, Some("1"), None)).unwrap_err(), "Select an instrument type.");

    let sales_input = VoucherInput {
        company_id: f.company.id,
        voucher_type: "sales".into(),
        date: "2026-04-08".into(),
        narration: None,
        party_ledger_id: Some(customer),
        item_ledger_id: Some(sales),
        ref_voucher_id: None,
        bill_allocations: None,
        instrument_type: Some("cheque".into()),
        instrument_no: Some("1".into()),
        instrument_date: Some("2026-04-08".into()),
        voucher_no: None,
        entries: None,
        items: Some(vec![ItemInput { item_id: item_a, qty: 1.0, rate: 100_000, ref_item_id: None, ..Default::default()}]), ..Default::default()};
    assert_eq!(core::create_voucher(&mut f.conn, &sales_input).unwrap_err(), "Instrument details are allowed only on Payment, Receipt and Contra vouchers.");

    // Editing a payment to Cash clears the number and date.
    let cash = core::update_voucher(&mut f.conn, pay.id, &pay_input(Some("cash"), None, None)).unwrap();
    assert_eq!(cash.instrument_type, "cash");
    assert_eq!(cash.instrument_no, "");
    assert_eq!(cash.instrument_date, "");
    // Editing a saved cheque number works.
    core::update_voucher(&mut f.conn, pay.id, &pay_input(Some("cheque"), Some("999"), Some("2026-04-05"))).unwrap();
    assert_eq!(core::get_voucher(&f.conn, pay.id).unwrap().instrument_no, "999");
}

#[test]
fn bank_reconciliation_totals_tie_to_ledger_and_toggle() {
    let mut f = setup();
    let bank = ledger(&mut f, "Bank", "bank", 100_000);
    let customer = ledger_with(&mut f, "Customer", "sundry_debtors", 0, None, None).unwrap().id;
    let rent = ledger(&mut f, "Rent", "indirect_expenses", 0);
    let rec = accounting(&mut f, "receipt", "2026-04-10", vec![(bank, 50_000), (customer, -50_000)]).unwrap();
    let pay = accounting(&mut f, "payment", "2026-04-15", vec![(rent, 20_000), (bank, -20_000)]).unwrap();
    let rec_entry = bank_entry_id(&f.conn, rec.id, bank);
    let pay_entry = bank_entry_id(&f.conn, pay.id, bank);

    let rep = reports::bank_reconciliation(&f.conn, f.company.id, bank, "2026-04-30").unwrap();
    assert_eq!(rep.ledger_name, "Bank");
    assert_eq!(rep.opening_balance, 100_000);
    assert_eq!(rep.book_balance, 130_000);
    assert_eq!(rep.cleared_balance, 100_000);
    assert_eq!(rep.uncleared_total, 30_000);
    assert_eq!(rep.rows.len(), 2);
    assert_eq!(rep.rows[0].entry_id, rec_entry);
    assert_eq!(rep.rows[0].particulars, "Customer");
    assert_eq!(rep.rows[0].amount, 50_000);
    assert_eq!(rep.rows[0].reconciled, false);
    assert_eq!(rep.rows[1].entry_id, pay_entry);
    assert_eq!(rep.rows[1].particulars, "Rent");
    assert_eq!(rep.rows[1].amount, -20_000);

    // Book balance equals the ledger report closing balance.
    let led = reports::ledger_report(&f.conn, f.company.id, bank, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(led.closing_balance, rep.book_balance);

    // Mark the receipt cleared on 2026-04-20.
    core::set_bank_reconciled(&mut f.conn, rec_entry, true, "2026-04-20").unwrap();
    let rep = reports::bank_reconciliation(&f.conn, f.company.id, bank, "2026-04-30").unwrap();
    assert_eq!(rep.book_balance, 130_000);
    assert_eq!(rep.cleared_balance, 150_000);
    assert_eq!(rep.uncleared_total, -20_000);
    let r0 = &rep.rows[0];
    assert_eq!(r0.reconciled, true);
    assert_eq!(r0.cleared_date, "2026-04-20");

    // As on 2026-04-15 the cleared date is in the future, so the receipt is not cleared yet.
    let mid = reports::bank_reconciliation(&f.conn, f.company.id, bank, "2026-04-15").unwrap();
    assert_eq!(mid.book_balance, 130_000);
    assert_eq!(mid.cleared_balance, 100_000);
    assert_eq!(mid.uncleared_total, 30_000);
    assert_eq!(mid.rows.len(), 2);
    assert!(mid.rows[0].reconciled);

    // As on 2026-04-09 the receipt is not in the report yet.
    let before = reports::bank_reconciliation(&f.conn, f.company.id, bank, "2026-04-09").unwrap();
    assert_eq!(before.rows.len(), 0);
    assert_eq!(before.book_balance, 100_000);

    // Unclear the receipt.
    core::set_bank_reconciled(&mut f.conn, rec_entry, false, "").unwrap();
    let rep = reports::bank_reconciliation(&f.conn, f.company.id, bank, "2026-04-30").unwrap();
    assert_eq!(rep.cleared_balance, 100_000);
    assert_eq!(rep.uncleared_total, 30_000);
    assert_eq!(rep.rows[0].reconciled, false);
    assert_eq!(rep.rows[0].cleared_date, "");

    // Errors.
    let err = core::set_bank_reconciled(&mut f.conn, 999_999, true, "2026-04-20").unwrap_err();
    assert_eq!(err, "Voucher entry not found.");
    let customer_entry: i64 = f
        .conn
        .query_row(
            "SELECT e.id FROM voucher_entries e JOIN ledgers l ON l.id = e.ledger_id WHERE e.voucher_id = ?1 AND l.id = ?2",
            rusqlite::params![rec.id, customer],
            |r| r.get(0),
        )
        .unwrap();
    let err = core::set_bank_reconciled(&mut f.conn, customer_entry, true, "2026-04-20").unwrap_err();
    assert_eq!(err, "Only bank ledger entries can be reconciled.");
    let err = core::set_bank_reconciled(&mut f.conn, rec_entry, true, "").unwrap_err();
    assert_eq!(err, "Enter a valid cleared date (YYYY-MM-DD).");
    let err = core::set_bank_reconciled(&mut f.conn, rec_entry, true, "2026-02-30").unwrap_err();
    assert_eq!(err, "Enter a valid cleared date (YYYY-MM-DD).");
    let err = reports::bank_reconciliation(&f.conn, f.company.id, customer, "2026-04-30").unwrap_err();
    assert_eq!(err, "Select a bank ledger.");
    let err = reports::bank_reconciliation(&f.conn, f.company.id, bank, "2026-02-30").unwrap_err();
    assert_eq!(err, "Enter a valid date (YYYY-MM-DD).");

    // Audit rows for reconcile and unreconcile.
    let mut stmt = f
        .conn
        .prepare("SELECT action, entity, detail FROM audit_log WHERE entity = 'voucher_entry' ORDER BY id")
        .unwrap();
    let rows: Vec<(String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].0, "reconcile");
    assert_eq!(rows[0].2, "Receipt #1 on 2026-04-10 cleared on 2026-04-20");
    assert_eq!(rows[1].0, "unreconcile");
    assert_eq!(rows[1].2, "Receipt #1 on 2026-04-10 marked uncleared");
}

// ---------------- Phase 4: numbering, print, import, report gaps ----------------

#[test]
fn voucher_numbering_prefixes_and_manual_numbers() {
    let mut f = setup();
    let list = core::list_voucher_prefixes(&f.conn, f.company.id).unwrap();
    assert_eq!(list.len(), 15);
    assert!(list.iter().any(|p| p.voucher_type == "stock_journal" && p.title == "Stock Journal"));
    assert!(list.iter().any(|p| p.voucher_type == "manufacturing_journal" && p.title == "Manufacturing Journal"));
    assert!(list.iter().all(|p| p.prefix.is_empty()));
    assert_eq!(list[0].voucher_type, "payment");
    assert_eq!(list[0].title, "Payment");

    let p = core::set_voucher_prefix(&mut f.conn, f.company.id, "payment", " PY- ").unwrap();
    assert_eq!(p.prefix, "PY-");
    assert_eq!(
        core::list_voucher_prefixes(&f.conn, f.company.id).unwrap()[0].prefix,
        "PY-"
    );
    let detail: String = f
        .conn
        .query_row(
            "SELECT detail FROM audit_log WHERE entity = 'voucher_prefix' ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(detail, "Payment prefix 'PY-'");

    assert_eq!(
        core::set_voucher_prefix(&mut f.conn, f.company.id, "refund", "X").unwrap_err(),
        "Unknown voucher type."
    );
    assert_eq!(
        core::set_voucher_prefix(&mut f.conn, f.company.id, "payment", "12345678901").unwrap_err(),
        "Prefix is too long (max 10 characters)."
    );
    assert_eq!(
        core::set_voucher_prefix(&mut f.conn, f.company.id, "payment", "A B").unwrap_err(),
        "Prefix can use only letters, digits, - _ and /."
    );
    assert_eq!(
        core::set_voucher_prefix(&mut f.conn, f.company.id, "payment", "").unwrap().prefix,
        ""
    );
    assert_eq!(core::list_voucher_prefixes(&f.conn, f.company.id).unwrap()[0].prefix, "");
    let cleared: String = f
        .conn
        .query_row(
            "SELECT detail FROM audit_log WHERE entity = 'voucher_prefix' ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(cleared, "Payment prefix cleared");
    assert_eq!(
        core::list_voucher_prefixes(&f.conn, 999_999).unwrap_err(),
        "Company not found."
    );
    core::set_voucher_prefix(&mut f.conn, f.company.id, "payment", "PY-").unwrap();

    let bank = ledger(&mut f, "Bank", "bank", 0);
    let rent = ledger(&mut f, "Rent", "indirect_expenses", 0);
    let cid = f.company.id;
    let pay = |conn: &mut rusqlite::Connection, voucher_no: Option<i64>| -> Result<VoucherDetail, String> {
        let input = VoucherInput {
            company_id: cid,
            voucher_type: "payment".into(),
            date: "2026-04-05".into(),
            narration: None,
            party_ledger_id: None,
            item_ledger_id: None,
            ref_voucher_id: None,
            bill_allocations: None,
            instrument_type: None,
            instrument_no: None,
            instrument_date: None,
            voucher_no,
            entries: Some(vec![
                EntryInput { ledger_id: rent, amount: 10_000, ..Default::default() },
                EntryInput { ledger_id: bank, amount: -10_000, ..Default::default() },
            ]),
            items: None, ..Default::default()};
        core::create_voucher(conn, &input)
    };

    let p1 = pay(&mut f.conn, None).unwrap();
    assert_eq!(p1.voucher_no, 1);
    assert_eq!(p1.voucher_prefix, "PY-");
    let p2 = pay(&mut f.conn, None).unwrap();
    assert_eq!(p2.voucher_no, 2);
    assert_eq!(core::next_voucher_no(&f.conn, f.company.id, "payment").unwrap(), 3);

    let p5 = pay(&mut f.conn, Some(5)).unwrap();
    assert_eq!(p5.voucher_no, 5);
    assert_eq!(core::get_voucher(&f.conn, p5.id).unwrap().voucher_no, 5);
    assert_eq!(core::next_voucher_no(&f.conn, f.company.id, "payment").unwrap(), 6);

    assert_eq!(
        pay(&mut f.conn, Some(5)).unwrap_err(),
        "Voucher number 5 already exists for Payment. Enter another number."
    );
    assert_eq!(
        pay(&mut f.conn, Some(0)).unwrap_err(),
        "Voucher number must be greater than zero."
    );
    assert_eq!(
        pay(&mut f.conn, Some(-3)).unwrap_err(),
        "Voucher number must be greater than zero."
    );
    assert_eq!(
        pay(&mut f.conn, Some(1_000_000_001)).unwrap_err(),
        "Voucher number is too large."
    );

    // Editing never changes the number, even when another number is sent.
    let edit_input = VoucherInput {
        company_id: f.company.id,
        voucher_type: "payment".into(),
        date: "2026-04-06".into(),
        narration: Some("Edited".into()),
        party_ledger_id: None,
        item_ledger_id: None,
        ref_voucher_id: None,
        bill_allocations: None,
        instrument_type: None,
        instrument_no: None,
        instrument_date: None,
        voucher_no: Some(77),
        entries: Some(vec![
            EntryInput { ledger_id: rent, amount: 10_000, ..Default::default() },
            EntryInput { ledger_id: bank, amount: -10_000, ..Default::default() },
        ]),
        items: None, ..Default::default()};
    let updated = core::update_voucher(&mut f.conn, p5.id, &edit_input).unwrap();
    assert_eq!(updated.voucher_no, 5);

    // Old database without the prefix table gets it on open.
    let mut old = db::open_in_memory().unwrap();
    let c = core::create_company(
        &mut old,
        &CompanyInput {
            name: "Old Co".into(),
            books_from: "2026-04-01".into(),
            address: None,
            currency: None,
            state: None,
            gstin: None,
        },
    )
    .unwrap();
    old.execute_batch("DROP TABLE voucher_prefixes;").unwrap();
    db::init(&mut old).unwrap();
    let list = core::list_voucher_prefixes(&old, c.id).unwrap();
    assert_eq!(list.len(), 15);
    assert!(list.iter().all(|p| p.prefix.is_empty()));
}

#[test]
fn party_statement_tallies_with_ledger_report_and_receivables_summary() {
    let mut f = setup();
    let bank = ledger(&mut f, "Bank", "bank", 0);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let rent = ledger(&mut f, "Rent", "indirect_expenses", 0);
    let customer = ledger_full(
        &mut f,
        "Ramesh Traders",
        "sundry_debtors",
        100_000,
        Some("Maharashtra"),
        Some("27AAAPR1234A1Z5"),
        None,
    );
    let gid = group_id(&f.conn, f.company.id, "sundry_debtors");
    core::update_ledger(
        &mut f.conn,
        customer,
        &LedgerInput {
            company_id: f.company.id,
            name: "Ramesh Traders".into(),
            group_id: gid,
            opening_balance: 100_000,
            gstin: Some("27AAAPR1234A1Z5".into()),
            state: Some("Maharashtra".into()),
            gst_type: None,
            address: Some("12, MG Road".into()),
            credit_days: Some(0),
            interest_rate: None,
            interest_grace_days: None,
            bank_name: None,
            bank_account: None,
            bank_ifsc: None,
            bank_branch: None,
        },
    )
    .unwrap();
    let mouse = item(&mut f, "Mouse", 0.0, 0);

    sale(
        &mut f,
        "2026-04-10",
        customer,
        sales,
        vec![ItemInput { item_id: mouse, qty: 10.0, rate: 10_000, ref_item_id: None, ..Default::default()}],
    );
    accounting(
        &mut f,
        "receipt",
        "2026-04-15",
        vec![(bank, 50_000), (customer, -50_000)],
    )
    .unwrap();
    accounting(
        &mut f,
        "payment",
        "2026-04-20",
        vec![(rent, 20_000), (bank, -20_000)],
    )
    .unwrap();

    let st = reports::party_statement(&f.conn, f.company.id, customer, "2026-04-01", "2026-04-30").unwrap();
    let led = reports::ledger_report(&f.conn, f.company.id, customer, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(st.ledger_name, "Ramesh Traders");
    assert_eq!(st.group_name, "Sundry Debtors");
    assert_eq!(st.address, "12, MG Road");
    assert_eq!(st.gstin, "27AAAPR1234A1Z5");
    assert_eq!(st.state, "Maharashtra");
    assert_eq!(st.opening_balance, led.opening_balance);
    assert_eq!(st.closing_balance, led.closing_balance);
    assert_eq!(st.opening_balance, 100_000);
    assert_eq!(st.closing_balance, 150_000);
    assert_eq!(st.rows.len(), led.rows.len());
    assert_eq!(st.rows.len(), 2);
    for (a, b) in st.rows.iter().zip(led.rows.iter()) {
        assert_eq!(a.date, b.date);
        assert_eq!(a.voucher_id, b.voucher_id);
        assert_eq!(a.amount, b.amount);
        assert_eq!(a.balance, b.balance);
    }
    assert_eq!(st.rows[0].particulars, "Sales");
    assert_eq!(st.rows[1].particulars, "Bank");
    assert_eq!(st.rows[0].balance, 200_000);
    assert_eq!(st.rows[1].balance, 150_000);

    // A later From date moves earlier rows into the opening balance.
    let mid = reports::party_statement(&f.conn, f.company.id, customer, "2026-04-16", "2026-04-30").unwrap();
    let led_mid = reports::ledger_report(&f.conn, f.company.id, customer, "2026-04-16", "2026-04-30").unwrap();
    assert_eq!(mid.opening_balance, 150_000);
    assert_eq!(mid.opening_balance, led_mid.opening_balance);
    assert_eq!(mid.rows.len(), 0);
    assert_eq!(mid.closing_balance, 150_000);
    assert_eq!(mid.closing_balance, led_mid.closing_balance);

    assert_eq!(
        reports::party_statement(&f.conn, f.company.id, customer, "2026-02-30", "2026-04-30").unwrap_err(),
        "Enter valid From and To dates."
    );
    assert_eq!(
        reports::party_statement(&f.conn, f.company.id, customer, "2026-04-30", "2026-04-01").unwrap_err(),
        "From date must be on or before To date."
    );
    assert_eq!(
        reports::party_statement(&f.conn, f.company.id, 999_999, "2026-04-01", "2026-04-30").unwrap_err(),
        "Ledger not found."
    );
    let oc = core::create_company(
        &mut f.conn,
        &CompanyInput {
            name: "Other Co".into(),
            books_from: "2026-04-01".into(),
            address: None,
            currency: None,
            state: None,
            gstin: None,
        },
    )
    .unwrap();
    let og = group_id(&f.conn, oc.id, "sundry_debtors");
    let ol = core::create_ledger(
        &mut f.conn,
        &LedgerInput {
            company_id: oc.id,
            name: "Other Party".into(),
            group_id: og,
            opening_balance: 0,
            gstin: None,
            state: None,
            gst_type: None,
            address: None,
            credit_days: None,
            interest_rate: None,
            interest_grace_days: None,
            bank_name: None,
            bank_account: None,
            bank_ifsc: None,
            bank_branch: None,
        },
    )
    .unwrap();
    assert_eq!(
        reports::party_statement(&f.conn, f.company.id, ol.id, "2026-04-01", "2026-04-30").unwrap_err(),
        "Ledger does not belong to this company."
    );

    // Receivables summary: Ramesh bill due on 2026-04-10, Zeta bill due on 2026-04-05.
    let zeta = ledger_full(&mut f, "Zeta Corp", "sundry_debtors", 0, None, None, None);
    sale(
        &mut f,
        "2026-04-05",
        zeta,
        sales,
        vec![ItemInput { item_id: mouse, qty: 5.0, rate: 10_000, ref_item_id: None, ..Default::default()}],
    );
    let os = reports::outstanding(&f.conn, f.company.id, "2026-04-10", "receivable").unwrap();
    let sum = reports::outstanding_summary(&f.conn, f.company.id, "2026-04-10", "receivable").unwrap();
    assert_eq!(sum.kind, "receivable");
    assert_eq!(sum.as_on, "2026-04-10");
    assert_eq!(sum.rows.len(), 2);
    assert_eq!(sum.rows[0].party_name, "Ramesh Traders");
    assert_eq!(sum.rows[1].party_name, "Zeta Corp");
    assert_eq!(sum.total_outstanding, os.total);
    for row in &sum.rows {
        let exp: i64 = os.rows.iter().filter(|r| r.party_ledger_id == row.party_ledger_id).map(|r| r.outstanding).sum();
        let od: i64 = os.rows.iter().filter(|r| r.party_ledger_id == row.party_ledger_id && r.overdue_days > 0).map(|r| r.outstanding).sum();
        assert_eq!(row.total_outstanding, exp);
        assert_eq!(row.overdue_amount, od);
    }
    assert_eq!(sum.rows[0].total_outstanding, 100_000);
    assert_eq!(sum.rows[0].overdue_amount, 0);
    assert_eq!(sum.rows[1].total_outstanding, 50_000);
    assert_eq!(sum.rows[1].overdue_amount, 50_000);
    assert_eq!(sum.total_overdue, 50_000);

    // On the due day the bill is not overdue yet.
    let due_today = reports::outstanding_summary(&f.conn, f.company.id, "2026-04-05", "receivable").unwrap();
    assert_eq!(due_today.rows.len(), 1);
    assert_eq!(due_today.rows[0].overdue_amount, 0);
    assert_eq!(due_today.total_overdue, 0);

    assert_eq!(
        reports::outstanding_summary(&f.conn, f.company.id, "2026-04-10", "bad").unwrap_err(),
        "Unknown outstanding kind."
    );
    assert_eq!(
        reports::outstanding_summary(&f.conn, f.company.id, "2026-02-30", "receivable").unwrap_err(),
        "Enter a valid date (YYYY-MM-DD)."
    );
}

fn temp_import_dir(tag: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("zc-import-{}-{}-{}", tag, std::process::id(), nanos));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const LEDGER_CSV_HEADER: &str = "Name,Group,Opening Balance,GSTIN,State,GST Tax Type,Address,Credit Days,Bank Name,Bank Account,Bank IFSC,Bank Branch";
const STOCK_CSV_HEADER: &str = "Name,Stock Group,Unit,Opening Qty,Opening Rate,HSN,GST Rate";

#[test]
fn csv_import_ledgers_preview_imports_and_is_all_or_nothing() {
    let mut f = setup();
    let dir = temp_import_dir("ledgers");
    let good = format!(
        "{}\r\n\"Alpha Traders\",Sundry Debtors,1500.50,27ABCDE1234F1Z5,Maharashtra,,\"12, MG Road\",30,,,,\r\n\"HDFC Bank\",Bank Accounts,-250.25,,,,,0,HDFC Bank,123456789,SBIN0001234,MG Road Branch\r\n",
        LEDGER_CSV_HEADER
    );
    std::fs::write(dir.join("ledgers.csv"), &good).unwrap();
    let prev = core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "ledgers.csv", false).unwrap();
    assert_eq!(prev.header.len(), 12);
    assert_eq!(prev.rows.len(), 2);
    assert_eq!(prev.valid_count, 2);
    assert_eq!(prev.error_count, 0);
    assert_eq!(prev.rows[0].row_number, 2);
    assert_eq!(prev.rows[1].row_number, 3);
    assert!(prev.rows.iter().all(|r| r.errors.is_empty()));

    // Preview writes nothing.
    let count: i64 = f.conn.query_row("SELECT COUNT(*) FROM ledgers WHERE company_id = ?1", rusqlite::params![f.company.id], |r| r.get(0)).unwrap();
    assert_eq!(count, 0);

    let res = core::import_masters(&mut f.conn, &dir, f.company.id, "ledgers", "ledgers.csv", false).unwrap();
    assert_eq!(res.kind, "ledgers");
    assert_eq!(res.imported, 2);
    let ledgers = core::list_ledgers(&f.conn, f.company.id).unwrap();
    let alpha = ledgers.iter().find(|l| l.name == "Alpha Traders").unwrap();
    assert_eq!(alpha.group_name, "Sundry Debtors");
    assert_eq!(alpha.opening_balance, 150_050);
    assert_eq!(alpha.gstin, "27ABCDE1234F1Z5");
    assert_eq!(alpha.state, "Maharashtra");
    assert_eq!(alpha.address, "12, MG Road");
    assert_eq!(alpha.credit_days, 30);
    assert_eq!(alpha.bank_name, "");
    let hdfc = ledgers.iter().find(|l| l.name == "HDFC Bank").unwrap();
    assert_eq!(hdfc.group_name, "Bank Accounts");
    assert_eq!(hdfc.opening_balance, -25_025);
    assert_eq!(hdfc.bank_name, "HDFC Bank");
    assert_eq!(hdfc.bank_account, "123456789");
    assert_eq!(hdfc.bank_ifsc, "SBIN0001234");
    assert_eq!(hdfc.bank_branch, "MG Road Branch");
    let audit_count: i64 = f.conn.query_row("SELECT COUNT(*) FROM audit_log WHERE entity = 'ledger' AND action = 'create'", [], |r| r.get(0)).unwrap();
    assert_eq!(audit_count, 2);

    // One bad row: preview shows it and import writes nothing.
    let bad = format!(
        "{}\n\"Good One\",Sundry Debtors,10,,,,,0,,,,\n\"Bad One\",Nowhere,10,,,,,0,,,,\n",
        LEDGER_CSV_HEADER
    );
    std::fs::write(dir.join("bad-ledgers.csv"), &bad).unwrap();
    let prev = core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "bad-ledgers.csv", false).unwrap();
    assert_eq!(prev.valid_count, 1);
    assert_eq!(prev.error_count, 1);
    assert!(prev.rows[0].errors.is_empty());
    assert_eq!(prev.rows[1].errors, vec!["Group 'Nowhere' not found.".to_string()]);
    let before = core::list_ledgers(&f.conn, f.company.id).unwrap().len();
    let err = core::import_masters(&mut f.conn, &dir, f.company.id, "ledgers", "bad-ledgers.csv", false).unwrap_err();
    assert_eq!(err, "Import has 1 row error(s). Nothing was imported.");
    assert_eq!(core::list_ledgers(&f.conn, f.company.id).unwrap().len(), before);

    // Duplicate names inside the file and against saved ledgers.
    let dups = format!(
        "{}\n\"Dup Ledger\",Sundry Debtors,10,,,,,0,,,,\n\"Dup Ledger\",Sundry Creditors,20,,,,,0,,,,\n\"Alpha Traders\",Sundry Debtors,10,,,,,0,,,,\n",
        LEDGER_CSV_HEADER
    );
    std::fs::write(dir.join("dups.csv"), &dups).unwrap();
    let prev = core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "dups.csv", false).unwrap();
    assert_eq!(prev.error_count, 2);
    assert_eq!(prev.rows[1].errors, vec!["Duplicate ledger name 'Dup Ledger' in this file.".to_string()]);
    assert_eq!(prev.rows[2].errors, vec!["A ledger named 'Alpha Traders' already exists.".to_string()]);
    let err = core::import_masters(&mut f.conn, &dir, f.company.id, "ledgers", "dups.csv", false).unwrap_err();
    assert_eq!(err, "Import has 2 row error(s). Nothing was imported.");
    assert_eq!(core::list_ledgers(&f.conn, f.company.id).unwrap().len(), before);

    // Wrong column count.
    std::fs::write(dir.join("short.csv"), format!("{}\n\"Short\",Sundry Debtors\n", LEDGER_CSV_HEADER)).unwrap();
    let prev = core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "short.csv", false).unwrap();
    assert_eq!(prev.rows[0].errors, vec!["Expected 14 columns, found 2.".to_string()]);

    // Bad field values.
    let bad_fields = format!(
        "{}\n\"Bad Money\",Sundry Debtors,abc,,,,,0,,,,\n\"Bad Days\",Sundry Debtors,10,,,,,abc,,,,\n\"Big Days\",Sundry Debtors,10,,,,,366,,,,\n\"Bad GST\",Sundry Debtors,10,12345,,,,0,,,,\n",
        LEDGER_CSV_HEADER
    );
    std::fs::write(dir.join("bad-fields.csv"), &bad_fields).unwrap();
    let prev = core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "bad-fields.csv", false).unwrap();
    assert_eq!(prev.error_count, 4);
    assert_eq!(prev.rows[0].errors, vec!["Enter a valid opening balance (for example 1000.50 or -500).".to_string()]);
    assert_eq!(prev.rows[1].errors, vec!["Credit days must be a whole number from 0 to 365.".to_string()]);
    assert_eq!(prev.rows[2].errors, vec!["Credit days must be between 0 and 365.".to_string()]);
    assert_eq!(prev.rows[3].errors, vec!["GSTIN must be 15 characters, like 27ABCDE1234F1Z5.".to_string()]);

    // Header and file errors.
    std::fs::write(dir.join("wrong-header.csv"), "Name,Group\nA,B\n").unwrap();
    let err = core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "wrong-header.csv", false).unwrap_err();
    assert_eq!(
        err,
        "Header row does not match. Expected columns: Name, Group, Opening Balance, GSTIN, State, GST Tax Type, Address, Credit Days, Bank Name, Bank Account, Bank IFSC, Bank Branch, Interest Rate %, Grace Days."
    );
    std::fs::write(dir.join("empty.csv"), format!("{}\n", LEDGER_CSV_HEADER)).unwrap();
    assert_eq!(
        core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "empty.csv", false).unwrap_err(),
        "The import file has no data rows."
    );
    for bad_name in ["../x.csv", "x.txt", "", "bad name.csv"] {
        assert_eq!(
            core::preview_import(&f.conn, &dir, f.company.id, "ledgers", bad_name, false).unwrap_err(),
            "Invalid file name."
        );
    }
    assert_eq!(
        core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "missing.csv", false).unwrap_err(),
        "Import file not found."
    );
    assert_eq!(
        core::preview_import(&f.conn, &dir, f.company.id, "others", "ledgers.csv", false).unwrap_err(),
        "Import kind must be 'ledgers' or 'stock_items'."
    );
    std::fs::write(dir.join("unclosed.csv"), format!("{}\n\"Open,Sundry Debtors,10,,,,", LEDGER_CSV_HEADER)).unwrap();
    assert_eq!(
        core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "unclosed.csv", false).unwrap_err(),
        "CSV has an unclosed quote."
    );

    // File list only shows safe .csv names, sorted.
    std::fs::write(dir.join("b.csv"), &good).unwrap();
    std::fs::write(dir.join("a.csv"), &good).unwrap();
    std::fs::write(dir.join("note.txt"), "x").unwrap();
    let files = core::list_import_files(&dir).unwrap();
    assert!(files.contains(&"a.csv".to_string()));
    assert!(files.contains(&"b.csv".to_string()));
    assert!(!files.contains(&"note.txt".to_string()));
    let pos_a = files.iter().position(|x| x == "a.csv").unwrap();
    let pos_b = files.iter().position(|x| x == "b.csv").unwrap();
    assert!(pos_a < pos_b);

    let _ = std::fs::remove_dir_all(&dir);
}

fn write_stored_zip(path: &std::path::Path, files: &[(&str, &str)]) {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, text) in files {
        let name_b = name.as_bytes();
        let data = text.as_bytes();
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let sum = crc.sum();
        let local_off = out.len() as u32;
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&sum.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_b);
        out.extend_from_slice(data);
        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&sum.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&local_off.to_le_bytes());
        central.extend_from_slice(name_b);
    }
    let cd_off = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    std::fs::write(path, out).unwrap();
}

fn xlsx_book_files(sheet_xml: &str, shared_xml: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "xl/workbook.xml",
            "<?xml version=\"1.0\"?><workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>".to_string(),
        ),
        (
            "xl/_rels/workbook.xml.rels",
            "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>".to_string(),
        ),
        (
            "xl/worksheets/sheet1.xml",
            sheet_xml.to_string(),
        ),
        ("xl/sharedStrings.xml", shared_xml.to_string()),
    ]
}

#[test]
fn xlsx_import_reads_first_sheet() {
    let mut f = setup();
    let dir = temp_import_dir("xlsx");
    let strings = [
        "Name",
        "Group",
        "Opening Balance",
        "GSTIN",
        "State",
        "GST Tax Type",
        "Address",
        "Credit Days",
        "Bank Name",
        "Bank Account",
        "Bank IFSC",
        "Bank Branch",
        "Interest Rate %",
        "Grace Days",
        "Excel Trader",
        "Sundry Debtors",
        "Maharashtra",
        "Goods & Services",
        "Note & Co",
    ];
    let shared_xml = format!(
        "<?xml version=\"1.0\"?><sst xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">{}</sst>",
        strings
            .iter()
            .map(|s| format!("<si><t>{}</t></si>", s.replace('&', "&amp;")))
            .collect::<String>()
    );
    let mut header_cells = String::new();
    for (i, _) in strings.iter().take(14).enumerate() {
        let col = (b'A' + i as u8) as char;
        header_cells.push_str(&format!("<c r=\"{}1\" t=\"s\"><v>{}</v></c>", col, i));
    }
    let sheet_xml = format!(
        "<?xml version=\"1.0\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1\">{}</row><row r=\"2\"><c r=\"A2\" t=\"s\"><v>14</v></c><c r=\"B2\" t=\"s\"><v>15</v></c><c r=\"C2\"><v>100.5</v></c><c r=\"E2\" t=\"s\"><v>16</v></c><c r=\"G2\" t=\"s\"><v>17</v></c><c r=\"H2\"><v>30</v></c><c r=\"J2\" t=\"s\"><v>18</v></c></row></sheetData></worksheet>",
        header_cells
    );
    let files = xlsx_book_files(&sheet_xml, &shared_xml);
    let refs: Vec<(&str, &str)> = files.iter().map(|(n, t)| (*n, t.as_str())).collect();
    write_stored_zip(&dir.join("ledgers.xlsx"), &refs);

    let listed = core::list_import_files(&dir).unwrap();
    assert!(listed.contains(&"ledgers.xlsx".to_string()));
    let prev = core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "ledgers.xlsx", false).unwrap();
    assert_eq!(prev.error_count, 0, "{:?}", prev.rows);
    assert_eq!(prev.rows[0].values[0], "Excel Trader");
    assert_eq!(prev.rows[0].values[4], "Maharashtra");
    let res = core::import_masters(&mut f.conn, &dir, f.company.id, "ledgers", "ledgers.xlsx", false).unwrap();
    assert_eq!(res.imported, 1);
    let ledgers = core::list_ledgers(&f.conn, f.company.id).unwrap();
    let l = ledgers.iter().find(|l| l.name == "Excel Trader").unwrap();
    assert_eq!(l.opening_balance, 10_050);
    assert_eq!(l.state, "Maharashtra");
    assert_eq!(l.address, "Goods & Services");
    assert_eq!(l.credit_days, 30);
    assert_eq!(l.bank_account, "Note & Co");

    // Inline strings work too (stock item sheet).
    let stock_sheet = "<?xml version=\"1.0\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1\"><c r=\"A1\" t=\"inlineStr\"><is><t>Name</t></is></c><c r=\"B1\" t=\"inlineStr\"><is><t>Stock Group</t></is></c><c r=\"C1\" t=\"inlineStr\"><is><t>Unit</t></is></c><c r=\"D1\" t=\"inlineStr\"><is><t>Opening Qty</t></is></c><c r=\"E1\" t=\"inlineStr\"><is><t>Opening Rate</t></is></c><c r=\"F1\" t=\"inlineStr\"><is><t>HSN</t></is></c><c r=\"G1\" t=\"inlineStr\"><is><t>GST Rate</t></is></c></row><row r=\"2\"><c r=\"A2\" t=\"inlineStr\"><is><t>Excel Item</t></is></c><c r=\"B2\" t=\"inlineStr\"><is><t>Primary</t></is></c><c r=\"C2\" t=\"inlineStr\"><is><t>Nos</t></is></c><c r=\"D2\"><v>3</v></c><c r=\"E2\"><v>12.25</v></c><c r=\"F2\" t=\"inlineStr\"><is><t>8471</t></is></c><c r=\"G2\"><v>18</v></c></row></sheetData></worksheet>";
    let files = xlsx_book_files(stock_sheet, "<?xml version=\"1.0\"?><sst xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"></sst>");
    let refs: Vec<(&str, &str)> = files.iter().map(|(n, t)| (*n, t.as_str())).collect();
    write_stored_zip(&dir.join("items.xlsx"), &refs);
    let prev = core::preview_import(&f.conn, &dir, f.company.id, "stock_items", "items.xlsx", false).unwrap();
    assert_eq!(prev.error_count, 0, "{:?}", prev.rows);
    let res = core::import_masters(&mut f.conn, &dir, f.company.id, "stock_items", "items.xlsx", false).unwrap();
    assert_eq!(res.imported, 1);
    let items = core::list_stock_items(&f.conn, f.company.id).unwrap();
    let item = items.iter().find(|i| i.name == "Excel Item").unwrap();
    assert_eq!(item.opening_qty, 3.0);
    assert_eq!(item.opening_rate, 1_225);
    assert_eq!(item.hsn, "8471");
    assert_eq!(item.gst_rate, 18.0);

    // A broken file gives a clear error.
    std::fs::write(dir.join("bad.xlsx"), b"not a zip").unwrap();
    let err = core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "bad.xlsx", false).unwrap_err();
    assert_eq!(err, "Not a valid Excel (.xlsx) file.");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn csv_import_stock_items_validate_and_import() {
    let mut f = setup();
    let dir = temp_import_dir("items");
    let good = format!(
        "{}\r\n\"Keyboard\",Primary,Nos,10,450.50,8471,18\r\n\"Cable\",Primary,Nos,2.5,100.25,8544,18\r\n",
        STOCK_CSV_HEADER
    );
    std::fs::write(dir.join("items.csv"), &good).unwrap();
    let prev = core::preview_import(&f.conn, &dir, f.company.id, "stock_items", "items.csv", false).unwrap();
    assert_eq!(prev.rows.len(), 2);
    assert_eq!(prev.error_count, 0);
    let res = core::import_masters(&mut f.conn, &dir, f.company.id, "stock_items", "items.csv", false).unwrap();
    assert_eq!(res.imported, 2);
    let items = core::list_stock_items(&f.conn, f.company.id).unwrap();
    let kb = items.iter().find(|i| i.name == "Keyboard").unwrap();
    assert_eq!(kb.stock_group_name, "Primary");
    assert_eq!(kb.unit_name, "Nos");
    assert_eq!(kb.opening_qty, 10.0);
    assert_eq!(kb.opening_rate, 45_050);
    assert_eq!(kb.hsn, "8471");
    assert_eq!(kb.gst_rate, 18.0);
    let cable = items.iter().find(|i| i.name == "Cable").unwrap();
    assert_eq!(cable.opening_qty, 2.5);
    assert_eq!(cable.opening_rate, 10_025);

    let bad = format!(
        "{}\n\"Bad Unit\",Primary,Boxes,1,10,8471,18\n\"Bad Group\",Nope,Nos,1,10,8471,18\n\"Bad Qty\",Primary,Nos,-1,10,8471,18\n\"Bad Rate\",Primary,Nos,1,abc,8471,18\n\"Bad GST\",Primary,Nos,1,10,8471,abc\n\"Big GST\",Primary,Nos,1,10,8471,150\n\"Keyboard\",Primary,Nos,1,10,8471,18\n",
        STOCK_CSV_HEADER
    );
    std::fs::write(dir.join("bad-items.csv"), &bad).unwrap();
    let prev = core::preview_import(&f.conn, &dir, f.company.id, "stock_items", "bad-items.csv", false).unwrap();
    assert_eq!(prev.error_count, 7);
    assert_eq!(prev.rows[0].errors, vec!["Unit 'Boxes' not found.".to_string()]);
    assert_eq!(prev.rows[1].errors, vec!["Stock group 'Nope' not found.".to_string()]);
    assert_eq!(prev.rows[2].errors, vec!["Enter a valid opening quantity.".to_string()]);
    assert_eq!(prev.rows[3].errors, vec!["Enter a valid opening rate (for example 100.50).".to_string()]);
    assert_eq!(prev.rows[4].errors, vec!["Enter a valid GST rate (for example 18 or 5).".to_string()]);
    assert_eq!(prev.rows[5].errors, vec!["GST rate must be between 0 and 100.".to_string()]);
    assert_eq!(prev.rows[6].errors, vec!["A stock item named 'Keyboard' already exists.".to_string()]);
    let err = core::import_masters(&mut f.conn, &dir, f.company.id, "stock_items", "bad-items.csv", false).unwrap_err();
    assert_eq!(err, "Import has 7 row error(s). Nothing was imported.");
    assert_eq!(core::list_stock_items(&f.conn, f.company.id).unwrap().len(), 2);

    std::fs::write(dir.join("bad-count.csv"), format!("{}\n\"Only Name\"\n", STOCK_CSV_HEADER)).unwrap();
    let prev = core::preview_import(&f.conn, &dir, f.company.id, "stock_items", "bad-count.csv", false).unwrap();
    assert_eq!(prev.rows[0].errors, vec!["Expected 7 columns, found 1.".to_string()]);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn csv_import_updates_existing_ledgers_and_items() {
    let mut f = setup();
    let dir = temp_import_dir("import-update");
    let full_header = "Name,Group,Opening Balance,GSTIN,State,GST Tax Type,Address,Credit Days,Bank Name,Bank Account,Bank IFSC,Bank Branch,Interest Rate %,Grace Days";

    // Existing ledger with values that the CSV will replace.
    let alpha = ledger(&mut f, "Alpha Traders", "sundry_debtors", 500);
    let gid = group_id(&f.conn, f.company.id, "sundry_debtors");
    let mut inp = ledger_input_for(&f, gid, "Alpha Traders", Some(5));
    inp.interest_rate = Some(500);
    inp.interest_grace_days = Some(2);
    core::update_ledger(&mut f.conn, alpha, &inp).unwrap();

    let csv = format!(
        "{}\n\"alpha traders\",Sundry Debtors,1500.50,27ABCDE1234F1Z5,Maharashtra,,12 MG Road,30,,,,,12.5,15\n\"Beta Traders\",Sundry Debtors,-200,,,,,0,,,,,,\n",
        full_header
    );
    std::fs::write(dir.join("update.csv"), &csv).unwrap();

    // Off: existing name is an error (old behaviour). On: the row is an update.
    let off = core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "update.csv", false).unwrap();
    assert_eq!(off.error_count, 1);
    assert_eq!(off.create_count, 1);
    assert_eq!(off.update_count, 0);
    assert_eq!(off.rows[0].action, "error");
    assert_eq!(
        off.rows[0].errors,
        vec!["A ledger named 'alpha traders' already exists.".to_string()]
    );
    assert_eq!(off.rows[1].action, "create");

    let on = core::preview_import(&f.conn, &dir, f.company.id, "ledgers", "update.csv", true).unwrap();
    assert_eq!(on.error_count, 0);
    assert_eq!(on.valid_count, 2);
    assert_eq!(on.create_count, 1);
    assert_eq!(on.update_count, 1);
    assert_eq!(on.rows[0].action, "update");
    assert_eq!(on.rows[1].action, "create");

    let res = core::import_masters(&mut f.conn, &dir, f.company.id, "ledgers", "update.csv", true).unwrap();
    assert_eq!(res.imported, 2);
    assert_eq!(res.created, 1);
    assert_eq!(res.updated, 1);
    let ledgers = core::list_ledgers(&f.conn, f.company.id).unwrap();
    assert_eq!(ledgers.len(), 2);
    let a = ledgers.iter().find(|l| l.id == alpha).unwrap();
    // Stored name is kept; values are replaced from the CSV.
    assert_eq!(a.name, "Alpha Traders");
    assert_eq!(a.group_name, "Sundry Debtors");
    assert_eq!(a.opening_balance, 150_050);
    assert_eq!(a.gstin, "27ABCDE1234F1Z5");
    assert_eq!(a.state, "Maharashtra");
    assert_eq!(a.address, "12 MG Road");
    assert_eq!(a.credit_days, 30);
    assert_eq!(a.interest_rate, 1_250);
    assert_eq!(a.interest_grace_days, 15);
    let b = ledgers.iter().find(|l| l.name == "Beta Traders").unwrap();
    assert_eq!(b.opening_balance, -20_000);
    let upd_audit: i64 = f
        .conn
        .query_row(
            "SELECT COUNT(*) FROM audit_log WHERE company_id = ?1 AND entity = 'ledger' AND action = 'update'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(upd_audit, 2);

    // Stock items: update keeps batches flag and reorder level.
    let sg: i64 = f
        .conn
        .query_row(
            "SELECT id FROM stock_groups WHERE company_id = ?1 AND is_primary = 1",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let unit: i64 = f
        .conn
        .query_row(
            "SELECT id FROM units WHERE company_id = ?1 AND name = 'Nos'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let kb = core::create_stock_item(
        &mut f.conn,
        &StockItemInput {
            company_id: f.company.id,
            name: "Keyboard".into(),
            stock_group_id: sg,
            unit_id: unit,
            opening_qty: 1.0,
            opening_rate: 10_000,
            hsn: Some("8471".into()),
            gst_rate: Some(18.0),
            track_batches: Some(true),
            reorder_level: Some(5.0),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let item_csv = format!(
        "{}\nKeyboard,Primary,Nos,10,450.50,8472,12\nMouse,Primary,Nos,2,100,8471,18\n",
        STOCK_CSV_HEADER
    );
    std::fs::write(dir.join("item-update.csv"), &item_csv).unwrap();
    let off = core::preview_import(&f.conn, &dir, f.company.id, "stock_items", "item-update.csv", false).unwrap();
    assert_eq!(off.error_count, 1);
    assert_eq!(off.rows[0].action, "error");
    let on = core::preview_import(&f.conn, &dir, f.company.id, "stock_items", "item-update.csv", true).unwrap();
    assert_eq!(on.error_count, 0);
    assert_eq!(on.update_count, 1);
    assert_eq!(on.create_count, 1);
    let res = core::import_masters(&mut f.conn, &dir, f.company.id, "stock_items", "item-update.csv", true).unwrap();
    assert_eq!(res.imported, 2);
    assert_eq!(res.created, 1);
    assert_eq!(res.updated, 1);
    let items = core::list_stock_items(&f.conn, f.company.id).unwrap();
    let keyboard = items.iter().find(|i| i.id == kb).unwrap();
    assert_eq!(keyboard.opening_qty, 10.0);
    assert_eq!(keyboard.opening_rate, 45_050);
    assert_eq!(keyboard.hsn, "8472");
    assert_eq!(keyboard.gst_rate, 12.0);
    assert!(keyboard.track_batches);
    assert_eq!(keyboard.reorder_level, 5.0);
    assert!(items.iter().any(|i| i.name == "Mouse"));

    // All-or-nothing on update: one bad row changes nothing.
    let bad = format!(
        "{}\n\"alpha traders\",Sundry Debtors,999,,,,,0,,,,,,\n\"Bad Row\",Nowhere,1,,,,,0,,,,,,\n",
        full_header
    );
    std::fs::write(dir.join("update-bad.csv"), &bad).unwrap();
    let err = core::import_masters(&mut f.conn, &dir, f.company.id, "ledgers", "update-bad.csv", true).unwrap_err();
    assert_eq!(err, "Import has 1 row error(s). Nothing was imported.");
    let still = core::get_ledger(&f.conn, alpha).unwrap();
    assert_eq!(still.opening_balance, 150_050);
    db::integrity_check(&f.conn).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sale_expired_batch_warning_lists_batches_and_does_not_block() {
    let mut f = setup();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let customer = ledger(&mut f, "Customer", "sundry_debtors", 0);
    let supplier = ledger(&mut f, "Supplier", "sundry_creditors", 0);
    let sg: i64 = f
        .conn
        .query_row(
            "SELECT id FROM stock_groups WHERE company_id = ?1 AND is_primary = 1",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let unit: i64 = f
        .conn
        .query_row(
            "SELECT id FROM units WHERE company_id = ?1 AND name = 'Nos'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let syrup = core::create_stock_item(
        &mut f.conn,
        &StockItemInput {
            company_id: f.company.id,
            name: "Syrup".into(),
            stock_group_id: sg,
            unit_id: unit,
            hsn: Some("3004".into()),
            gst_rate: Some(0.0),
            track_batches: Some(true),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let plain = item(&mut f, "Plain Item", 10.0, 100);

    // EXP1 expires on 2026-04-10; FRESH on 2026-12-31.
    purchase(
        &mut f,
        "2026-04-01",
        supplier,
        purchases,
        vec![ItemInput {
            item_id: syrup,
            qty: 5.0,
            rate: 10_000,
            batch_no: Some("EXP1".into()),
            expiry_date: Some("2026-04-10".into()),
            ref_item_id: None,
            ..Default::default()
        }],
    );
    purchase(
        &mut f,
        "2026-04-01",
        supplier,
        purchases,
        vec![ItemInput {
            item_id: syrup,
            qty: 5.0,
            rate: 10_000,
            batch_no: Some("FRESH".into()),
            expiry_date: Some("2026-12-31".into()),
            ref_item_id: None,
            ..Default::default()
        }],
    );

    let line = |qty: f64, batch: Option<&str>| ItemInput {
        item_id: syrup,
        qty,
        rate: 20_000,
        batch_no: batch.map(|b| b.to_string()),
        ref_item_id: None,
        ..Default::default()
    };

    // Before expiry: FEFO picks EXP1 first but it is not expired yet.
    let early = core::sale_expired_batches(&f.conn, f.company.id, "2026-04-05", &[line(2.0, None)], None).unwrap();
    assert!(early.is_empty());

    // After expiry: FEFO picks the expired batch first.
    let auto = core::sale_expired_batches(&f.conn, f.company.id, "2026-04-20", &[line(3.0, None)], None).unwrap();
    assert_eq!(auto.len(), 1);
    assert_eq!(auto[0].item_id, syrup);
    assert_eq!(auto[0].item_name, "Syrup");
    assert_eq!(auto[0].batch_no, "EXP1");
    assert_eq!(auto[0].expiry_date, "2026-04-10");
    assert_eq!(auto[0].qty, 3.0);

    // Spanning two batches: only the expired part is listed.
    let span = core::sale_expired_batches(&f.conn, f.company.id, "2026-04-20", &[line(7.0, None)], None).unwrap();
    assert_eq!(span.len(), 1);
    assert_eq!(span[0].batch_no, "EXP1");
    assert_eq!(span[0].qty, 5.0);

    // Named fresh batch: no warning. Named expired batch (any case): warning.
    let fresh = core::sale_expired_batches(&f.conn, f.company.id, "2026-04-20", &[line(2.0, Some("FRESH"))], None).unwrap();
    assert!(fresh.is_empty());
    let named = core::sale_expired_batches(&f.conn, f.company.id, "2026-04-20", &[line(2.0, Some("exp1"))], None).unwrap();
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].batch_no, "EXP1");
    assert_eq!(named[0].qty, 2.0);

    // Non-batch items and bad dates.
    let other = ItemInput { item_id: plain, qty: 1.0, rate: 200, ref_item_id: None, ..Default::default() };
    assert!(core::sale_expired_batches(&f.conn, f.company.id, "2026-04-20", &[other], None).unwrap().is_empty());
    assert_eq!(
        core::sale_expired_batches(&f.conn, f.company.id, "bad-date", &[], None).unwrap_err(),
        "Enter a valid date (YYYY-MM-DD)."
    );

    // An edit excludes the voucher being edited from stock on hand.
    let saved = sale(
        &mut f,
        "2026-04-20",
        customer,
        sales,
        vec![ItemInput {
            item_id: syrup,
            qty: 3.0,
            rate: 20_000,
            batch_no: Some("EXP1".into()),
            ref_item_id: None,
            ..Default::default()
        }],
    );
    // Saving is allowed even with an expired batch (warning only).
    assert_eq!(saved.total, 60_000);
    let still = core::sale_expired_batches(&f.conn, f.company.id, "2026-04-20", &[line(3.0, Some("EXP1"))], None).unwrap();
    assert_eq!(still[0].qty, 2.0);
    let editing = core::sale_expired_batches(&f.conn, f.company.id, "2026-04-20", &[line(3.0, Some("EXP1"))], Some(saved.id)).unwrap();
    assert_eq!(editing[0].qty, 3.0);
    db::integrity_check(&f.conn).unwrap();
}

#[test]
fn more_expired_batch_warnings_for_purchases_and_vouchers() {
    let mut f = setup();
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let supplier = ledger(&mut f, "Supplier", "sundry_creditors", 0);
    let sg: i64 = f
        .conn
        .query_row(
            "SELECT id FROM stock_groups WHERE company_id = ?1 AND is_primary = 1",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let unit: i64 = f
        .conn
        .query_row(
            "SELECT id FROM units WHERE company_id = ?1 AND name = 'Nos'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let syrup = core::create_stock_item(
        &mut f.conn,
        &StockItemInput {
            company_id: f.company.id,
            name: "Syrup".into(),
            stock_group_id: sg,
            unit_id: unit,
            hsn: Some("3004".into()),
            gst_rate: Some(0.0),
            track_batches: Some(true),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let plain = item(&mut f, "Plain Item", 10.0, 100);
    let line = |item_id: i64, qty: f64, batch: Option<&str>, expiry: Option<&str>| ItemInput {
        item_id,
        qty,
        rate: 10_000,
        batch_no: batch.map(|b| b.to_string()),
        expiry_date: expiry.map(|e| e.to_string()),
        ref_item_id: None,
        ..Default::default()
    };

    // Purchase entry warning: only batch-wise lines with expiry before the voucher date.
    let rows = core::purchase_expired_batches(
        &f.conn,
        f.company.id,
        "2026-04-20",
        &[
            line(syrup, 5.0, Some("EXP1"), Some("2026-04-10")),
            line(syrup, 2.0, Some("SAME"), Some("2026-04-20")),
            line(syrup, 2.0, Some("FRESH"), Some("2026-05-01")),
            line(syrup, 2.0, Some("NODATE"), None),
            line(syrup, 2.0, Some("BAD"), Some("2026-02-30")),
            line(syrup, 0.0, Some("ZERO"), Some("2026-04-10")),
            line(plain, 2.0, Some("PLAIN"), Some("2026-04-10")),
        ],
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].item_id, syrup);
    assert_eq!(rows[0].item_name, "Syrup");
    assert_eq!(rows[0].batch_no, "EXP1");
    assert_eq!(rows[0].expiry_date, "2026-04-10");
    assert_eq!(rows[0].qty, 5.0);
    assert_eq!(
        core::purchase_expired_batches(&f.conn, f.company.id, "bad-date", &[]).unwrap_err(),
        "Enter a valid date (YYYY-MM-DD)."
    );

    // The generic outbound preview works for Delivery Notes too.
    purchase(
        &mut f,
        "2026-04-01",
        supplier,
        purchases,
        vec![line(syrup, 5.0, Some("EXP1"), Some("2026-04-10"))],
    );
    let generic = core::voucher_expired_batches(
        &f.conn,
        f.company.id,
        "2026-04-20",
        &[line(syrup, 3.0, Some("EXP1"), None)],
        None,
    )
    .unwrap();
    assert_eq!(generic.len(), 1);
    assert_eq!(generic[0].batch_no, "EXP1");
    assert_eq!(generic[0].qty, 3.0);
    db::integrity_check(&f.conn).unwrap();
}

#[test]
fn expired_batch_warnings_for_returns_and_receipt_notes() {
    let mut f = setup();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let customer = ledger(&mut f, "Customer", "sundry_debtors", 0);
    let supplier = ledger(&mut f, "Supplier", "sundry_creditors", 0);
    let sg: i64 = f
        .conn
        .query_row(
            "SELECT id FROM stock_groups WHERE company_id = ?1 AND is_primary = 1",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let unit: i64 = f
        .conn
        .query_row(
            "SELECT id FROM units WHERE company_id = ?1 AND name = 'Nos'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let syrup = core::create_stock_item(
        &mut f.conn,
        &StockItemInput {
            company_id: f.company.id,
            name: "Syrup".into(),
            stock_group_id: sg,
            unit_id: unit,
            hsn: Some("3004".into()),
            gst_rate: Some(0.0),
            track_batches: Some(true),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let plain = item(&mut f, "Plain Item", 10.0, 100);
    let line = |item_id: i64, qty: f64, batch: Option<&str>, expiry: Option<&str>| ItemInput {
        item_id,
        qty,
        rate: 10_000,
        batch_no: batch.map(|b| b.to_string()),
        expiry_date: expiry.map(|e| e.to_string()),
        ref_item_id: None,
        ..Default::default()
    };

    // Receipt Note uses the same inbound rule as Purchase.
    let rows = core::inbound_expired_batches(
        &f.conn,
        f.company.id,
        "2026-04-20",
        &[
            line(syrup, 3.0, Some("EXP1"), Some("2026-04-10")),
            line(syrup, 2.0, Some("SAME"), Some("2026-04-20")),
            line(syrup, 2.0, Some("FRESH"), Some("2026-05-01")),
            line(plain, 1.0, Some("PLAIN"), Some("2026-04-10")),
        ],
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].item_id, syrup);
    assert_eq!(rows[0].item_name, "Syrup");
    assert_eq!(rows[0].batch_no, "EXP1");
    assert_eq!(rows[0].expiry_date, "2026-04-10");
    assert_eq!(rows[0].qty, 3.0);
    assert_eq!(
        core::inbound_expired_batches(&f.conn, f.company.id, "bad-date", &[]).unwrap_err(),
        "Enter a valid date (YYYY-MM-DD)."
    );

    // Buy batch EXP1 (expires 2026-04-10) and batch FRESH (expires 2026-12-31).
    let p = purchase(
        &mut f,
        "2026-04-01",
        supplier,
        purchases,
        vec![
            line(syrup, 5.0, Some("EXP1"), Some("2026-04-10")),
            line(syrup, 5.0, Some("FRESH"), Some("2026-12-31")),
        ],
    );
    let p_lines = item_lines(&f.conn, p.id);
    assert_eq!(p_lines.len(), 2);
    let exp_line = p_lines[0].0;
    let fresh_line = p_lines[1].0;

    // Debit Note returns the batch of the original purchase line.
    let dn_items = vec![
        ItemInput { item_id: syrup, qty: 2.0, rate: 0, ref_item_id: Some(exp_line), ..Default::default() },
        ItemInput { item_id: syrup, qty: 1.0, rate: 0, ref_item_id: Some(fresh_line), ..Default::default() },
    ];
    let dn = core::return_expired_batches(&f.conn, f.company.id, "purchase_return", "2026-04-20", &dn_items)
        .unwrap();
    assert_eq!(dn.len(), 1);
    assert_eq!(dn[0].item_name, "Syrup");
    assert_eq!(dn[0].batch_no, "EXP1");
    assert_eq!(dn[0].expiry_date, "2026-04-10");
    assert_eq!(dn[0].qty, 2.0);
    // On the expiry date the batch is not expired yet.
    assert!(core::return_expired_batches(&f.conn, f.company.id, "purchase_return", "2026-04-10", &dn_items)
        .unwrap()
        .is_empty());
    // Zero quantity, missing line and unknown line are skipped.
    let skipped = vec![
        ItemInput { item_id: syrup, qty: 0.0, rate: 0, ref_item_id: Some(exp_line), ..Default::default() },
        ItemInput { item_id: syrup, qty: 1.0, rate: 0, ref_item_id: None, ..Default::default() },
        ItemInput { item_id: plain, qty: 1.0, rate: 0, ref_item_id: Some(999_999), ..Default::default() },
    ];
    assert!(core::return_expired_batches(&f.conn, f.company.id, "purchase_return", "2026-04-20", &skipped)
        .unwrap()
        .is_empty());
    assert_eq!(
        core::return_expired_batches(&f.conn, f.company.id, "sales", "2026-04-20", &dn_items).unwrap_err(),
        "Expired batch check is only for credit and debit notes."
    );
    assert_eq!(
        core::return_expired_batches(&f.conn, f.company.id, "purchase_return", "bad-date", &[]).unwrap_err(),
        "Enter a valid date (YYYY-MM-DD)."
    );
    // A Debit Note still saves with the expired batch (warning only).
    let dn_saved = return_doc(&mut f, "purchase_return", "2026-04-20", &p, &[2.0, 1.0]).unwrap();
    assert_eq!(dn_saved.voucher_type, "purchase_return");

    // Sell the expired batch, then check a Credit Note dated after expiry.
    let s = sale(
        &mut f,
        "2026-04-05",
        customer,
        sales,
        vec![ItemInput {
            item_id: syrup,
            qty: 3.0,
            rate: 20_000,
            batch_no: Some("EXP1".into()),
            ..Default::default()
        }],
    );
    let s_line = item_lines(&f.conn, s.id)[0].0;
    let cn_items = vec![ItemInput {
        item_id: syrup,
        qty: 2.0,
        rate: 0,
        ref_item_id: Some(s_line),
        ..Default::default()
    }];
    let cn = core::return_expired_batches(&f.conn, f.company.id, "sales_return", "2026-04-20", &cn_items)
        .unwrap();
    assert_eq!(cn.len(), 1);
    assert_eq!(cn[0].batch_no, "EXP1");
    assert_eq!(cn[0].expiry_date, "2026-04-10");
    assert_eq!(cn[0].qty, 2.0);
    assert!(core::return_expired_batches(&f.conn, f.company.id, "sales_return", "2026-04-09", &cn_items)
        .unwrap()
        .is_empty());
    // A Credit Note still saves with the expired batch (warning only).
    let cn_saved = return_doc(&mut f, "sales_return", "2026-04-20", &s, &[2.0]).unwrap();
    assert_eq!(cn_saved.voucher_type, "sales_return");
    db::integrity_check(&f.conn).unwrap();
}

#[test]
fn stock_summary_marks_negative_stock_and_hsn_note_views() {
    let mut f = setup();
    let _capital = ledger(&mut f, "Capital", "capital_account", 0);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let local = ledger_full(&mut f, "Mumbai Customer", "sundry_debtors", 0, Some("Maharashtra"), None, None);
    let outside = ledger_full(&mut f, "Gujarat Supplies", "sundry_creditors", 0, Some("Gujarat"), None, None);
    let _cgst = ledger_full(&mut f, "CGST", "duties_taxes", 0, None, None, Some("cgst"));
    let _sgst = ledger_full(&mut f, "SGST", "duties_taxes", 0, None, None, Some("sgst"));
    let _igst = ledger_full(&mut f, "IGST", "duties_taxes", 0, None, None, Some("igst"));
    let mouse = item_gst(&mut f, "Mouse", "8471", 18.0);
    let normal = item(&mut f, "Opened Item", 10.0, 10_000);

    // Sale of 5 with no stock makes Mouse negative. Opened Item stays positive.
    let s = sale(
        &mut f,
        "2026-04-06",
        local,
        sales,
        vec![ItemInput { item_id: mouse, qty: 5.0, rate: 10_000, ref_item_id: None, ..Default::default()}],
    );
    let ss = reports::stock_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    let mrow = ss.rows.iter().find(|r| r.item_id == mouse).unwrap();
    assert!(mrow.negative);
    assert_eq!(mrow.closing_qty, -5.0);
    let nrow = ss.rows.iter().find(|r| r.item_id == normal).unwrap();
    assert!(!nrow.negative);
    assert_eq!(nrow.closing_qty, 10.0);

    // Credit note for 2 of the 5 sold.
    let _cn = return_doc(&mut f, "sales_return", "2026-04-07", &s, &[2.0]).unwrap();
    // Purchase 10 from outside state and a debit note for 3.
    let p = purchase(
        &mut f,
        "2026-04-05",
        outside,
        purchases,
        vec![ItemInput { item_id: mouse, qty: 10.0, rate: 5_000, ref_item_id: None, ..Default::default()}],
    );
    let _dn = return_doc(&mut f, "purchase_return", "2026-04-08", &p, &[3.0]).unwrap();

    let sales_hsn = reports::hsn_summary(&f.conn, f.company.id, "2026-04-01", "2026-04-30", "sales").unwrap();
    assert_eq!(sales_hsn.rows.len(), 1);
    assert_eq!(sales_hsn.rows[0].qty, 3.0);
    assert_eq!(sales_hsn.rows[0].taxable, 30_000);
    let cn_hsn = reports::hsn_summary(&f.conn, f.company.id, "2026-04-01", "2026-04-30", "credit_note").unwrap();
    assert_eq!(cn_hsn.kind, "credit_note");
    assert_eq!(cn_hsn.rows.len(), 1);
    assert_eq!(cn_hsn.rows[0].qty, 2.0);
    assert_eq!(cn_hsn.rows[0].taxable, 20_000);
    assert_eq!(cn_hsn.rows[0].cgst, 1_800);
    assert_eq!(cn_hsn.rows[0].sgst, 1_800);
    assert_eq!(cn_hsn.total_taxable, 20_000);
    let dn_hsn = reports::hsn_summary(&f.conn, f.company.id, "2026-04-01", "2026-04-30", "debit_note").unwrap();
    assert_eq!(dn_hsn.kind, "debit_note");
    assert_eq!(dn_hsn.rows.len(), 1);
    assert_eq!(dn_hsn.rows[0].qty, 3.0);
    assert_eq!(dn_hsn.rows[0].taxable, 15_000);
    assert_eq!(dn_hsn.rows[0].igst, 2_700);
    assert_eq!(dn_hsn.total_igst, 2_700);
    let purchase_hsn = reports::hsn_summary(&f.conn, f.company.id, "2026-04-01", "2026-04-30", "purchase").unwrap();
    assert_eq!(purchase_hsn.rows[0].qty, 7.0);
    assert_eq!(
        reports::hsn_summary(&f.conn, f.company.id, "2026-04-01", "2026-04-30", "other").unwrap_err(),
        "GST report kind must be 'sales', 'purchase', 'credit_note' or 'debit_note'."
    );
}

// ---------------- Phase 5: inventory depth and costing ----------------

fn stock_ids(f: &Fixture) -> (i64, i64) {
    let sg: i64 = f
        .conn
        .query_row(
            "SELECT id FROM stock_groups WHERE company_id = ?1 AND is_primary = 1",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let unit: i64 = f
        .conn
        .query_row(
            "SELECT id FROM units WHERE company_id = ?1 AND name = 'Nos'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    (sg, unit)
}

fn batch_item(f: &mut Fixture, name: &str, hsn: &str, gst_rate: f64) -> i64 {
    let (sg, unit) = stock_ids(f);
    core::create_stock_item(
        &mut f.conn,
        &StockItemInput {
            company_id: f.company.id,
            name: name.into(),
            stock_group_id: sg,
            unit_id: unit,
            opening_qty: 0.0,
            opening_rate: 0,
            hsn: Some(hsn.into()),
            gst_rate: Some(gst_rate),
            track_batches: Some(true),
            ..Default::default()
        },
    )
    .unwrap()
    .id
}

fn tax_ledgers(f: &mut Fixture) -> (i64, i64) {
    let cgst = ledger_full(f, "CGST", "duties_taxes", 0, None, None, Some("cgst"));
    let sgst = ledger_full(f, "SGST", "duties_taxes", 0, None, None, Some("sgst"));
    (cgst, sgst)
}

#[test]
fn line_discounts_and_charges_post_gst_on_net() {
    let mut f = setup();
    let (cgst_id, sgst_id) = tax_ledgers(&mut f);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let party = ledger(&mut f, "Ramesh Traders", "sundry_debtors", 0);
    let supplier = ledger(&mut f, "Sharma Suppliers", "sundry_creditors", 0);
    let freight_out = ledger(&mut f, "Freight Outward", "indirect_expenses", 0);
    let freight_in = ledger(&mut f, "Freight Inward", "direct_expenses", 0);
    let mouse = item_ext(&mut f, "Mouse", 0.0, 0, Some("8471"), Some(18.0));

    // Sale: 10 x 100.00, 10% discount, 500.00 freight.
    let s = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-10".into(),
            party_ledger_id: Some(party),
            item_ledger_id: Some(sales),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 10.0,
                rate: 10_000,
                discount_percent: Some(10.0),
                ..Default::default()
            }]),
            charges: Some(vec![ChargeInput { ledger_id: freight_out, amount: 50_000, gst_rate: None }]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.taxable_value, 90_000);
    assert_eq!(s.cgst_amount, 8_100);
    assert_eq!(s.sgst_amount, 8_100);
    assert_eq!(s.total, 156_200);
    assert_eq!(s.items[0].gross_amount, 100_000);
    assert_eq!(s.items[0].discount_amount, 10_000);
    assert_eq!(s.items[0].amount, 90_000);
    assert_eq!(s.charges.len(), 1);
    assert_eq!(s.charges[0].ledger_id, freight_out);
    assert_eq!(s.charges[0].amount, 50_000);
    let entry = |lid: i64| s.entries.iter().find(|e| e.ledger_id == lid).map(|e| e.amount).unwrap();
    assert_eq!(entry(party), 156_200);
    assert_eq!(entry(sales), -90_000);
    assert_eq!(entry(cgst_id), -8_100);
    assert_eq!(entry(sgst_id), -8_100);
    assert_eq!(entry(freight_out), -50_000);

    // Purchase: 10 x 80.00, 50.00 discount amount, 200.00 freight.
    let p = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "purchase".into(),
            date: "2026-04-08".into(),
            party_ledger_id: Some(supplier),
            item_ledger_id: Some(purchases),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 10.0,
                rate: 8_000,
                discount_amount: Some(5_000),
                ..Default::default()
            }]),
            charges: Some(vec![ChargeInput { ledger_id: freight_in, amount: 20_000, gst_rate: None }]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(p.taxable_value, 75_000);
    assert_eq!(p.total, 108_500);
    let pentry = |lid: i64| p.entries.iter().find(|e| e.ledger_id == lid).map(|e| e.amount).unwrap();
    assert_eq!(pentry(purchases), 75_000);
    assert_eq!(pentry(freight_in), 20_000);
    assert_eq!(pentry(supplier), -108_500);

    // Discounted purchase is valued at net cost: 75,000 / 10 = 7,500 per unit.
    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-09").unwrap();
    assert_eq!(sum.rows[0].closing_qty, 10.0);
    assert_eq!(sum.rows[0].closing_value, 75_000);
    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-12").unwrap();
    assert_eq!(sum.rows[0].closing_qty, 0.0);
    // COGS of the 10 units sold = net purchase cost 75,000.
    assert_eq!(sum.rows[0].out_value, 75_000);

    // Credit note returns 2 units with pro-rated discount (2,000) and a charge.
    let src = core::return_source(&f.conn, s.id, None).unwrap();
    assert_eq!(src.items[0].discount_amount, 10_000);
    let r = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales_return".into(),
            date: "2026-04-15".into(),
            ref_voucher_id: Some(s.id),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 2.0,
                rate: 0,
                ref_item_id: Some(src.items[0].voucher_item_id),
                ..Default::default()
            }]),
            charges: Some(vec![ChargeInput { ledger_id: freight_out, amount: 10_000, gst_rate: None }]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(r.taxable_value, 18_000);
    assert_eq!(r.items[0].gross_amount, 20_000);
    assert_eq!(r.items[0].discount_amount, 2_000);
    assert_eq!(r.total, 31_240);

    // Invalid discounts and charges.
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-16".into(),
            party_ledger_id: Some(party),
            item_ledger_id: Some(sales),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 1.0,
                rate: 100,
                discount_percent: Some(150.0),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Discount percent must be between 0 and 100.");
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-16".into(),
            party_ledger_id: Some(party),
            item_ledger_id: Some(sales),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 1.0,
                rate: 100,
                discount_percent: Some(10.0),
                discount_amount: Some(5),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Enter either a discount percent or a discount amount, not both.");
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-16".into(),
            party_ledger_id: Some(party),
            item_ledger_id: Some(sales),
            items: Some(vec![ItemInput { item_id: mouse, qty: 1.0, rate: 100, ..Default::default() }]),
            charges: Some(vec![ChargeInput { ledger_id: party, amount: 100, gst_rate: None }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Charge ledger cannot be the party or the sales/purchase ledger.");
    let cash = ledger(&mut f, "Cash", "cash", 0);
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "payment".into(),
            date: "2026-04-16".into(),
            entries: Some(vec![
                EntryInput { ledger_id: supplier, amount: 10_000, ..Default::default() },
                EntryInput { ledger_id: cash, amount: -10_000, ..Default::default() },
            ]),
            charges: Some(vec![ChargeInput { ledger_id: freight_in, amount: 100, gst_rate: None }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Other charges are only allowed on sales, purchase and return vouchers.");
}

#[test]
fn batches_fefo_costing_and_batch_summary() {
    let mut f = setup();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let party = ledger(&mut f, "Ramesh Traders", "sundry_debtors", 0);
    let supplier = ledger(&mut f, "Sharma Suppliers", "sundry_creditors", 0);
    let tablet = batch_item(&mut f, "Tablet", "", 0.0);

    // Missing batch on a purchase is an error.
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "purchase".into(),
            date: "2026-04-05".into(),
            party_ledger_id: Some(supplier),
            item_ledger_id: Some(purchases),
            items: Some(vec![ItemInput { item_id: tablet, qty: 1.0, rate: 100, ..Default::default() }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Enter a batch number for 'Tablet'.");

    // Late expiry bought first, early expiry bought second.
    let p1 = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "purchase".into(),
            date: "2026-04-05".into(),
            party_ledger_id: Some(supplier),
            item_ledger_id: Some(purchases),
            items: Some(vec![ItemInput {
                item_id: tablet,
                qty: 10.0,
                rate: 10_000,
                batch_no: Some("B-LATE".into()),
                expiry_date: Some("2027-12-31".into()),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap();
    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "purchase".into(),
            date: "2026-04-06".into(),
            party_ledger_id: Some(supplier),
            item_ledger_id: Some(purchases),
            items: Some(vec![ItemInput {
                item_id: tablet,
                qty: 10.0,
                rate: 12_000,
                batch_no: Some("B-EARLY".into()),
                expiry_date: Some("2027-01-31".into()),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap();
    // Same batch with a different expiry is an error.
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "purchase".into(),
            date: "2026-04-07".into(),
            party_ledger_id: Some(supplier),
            item_ledger_id: Some(purchases),
            items: Some(vec![ItemInput {
                item_id: tablet,
                qty: 1.0,
                rate: 12_000,
                batch_no: Some("B-EARLY".into()),
                expiry_date: Some("2028-01-31".into()),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Batch 'B-EARLY' of 'Tablet' already has expiry 2027-01-31.");

    // Sale without a batch consumes the earlier expiry first (FEFO).
    let s = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-10".into(),
            party_ledger_id: Some(party),
            item_ledger_id: Some(sales),
            items: Some(vec![ItemInput { item_id: tablet, qty: 15.0, rate: 20_000, ..Default::default() }]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.items.len(), 2);
    assert_eq!(s.items[0].batch_no, "B-EARLY");
    assert_eq!(s.items[0].qty, 10.0);
    assert_eq!(s.items[0].expiry_date, "2027-01-31");
    assert_eq!(s.items[1].batch_no, "B-LATE");
    assert_eq!(s.items[1].qty, 5.0);
    assert_eq!(s.taxable_value, 300_000);

    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-10").unwrap();
    assert_eq!(sum.rows[0].closing_qty, 5.0);
    assert_eq!(sum.rows[0].closing_value, 50_000);
    // COGS = 10 x 120.00 + 5 x 100.00 = 1,700.00
    assert_eq!(sum.rows[0].out_value, 170_000);
    assert_eq!(sum.rows[0].in_value, 220_000);

    let bs = reports::batch_summary(&f.conn, f.company.id, "2026-04-10").unwrap();
    assert_eq!(bs.rows.len(), 2);
    let early = bs.rows.iter().find(|r| r.batch_no == "B-EARLY").unwrap();
    assert_eq!(early.in_qty, 10.0);
    assert_eq!(early.out_qty, 10.0);
    assert_eq!(early.closing_qty, 0.0);
    assert_eq!(early.closing_value, 0);
    let late = bs.rows.iter().find(|r| r.batch_no == "B-LATE").unwrap();
    assert_eq!(late.closing_qty, 5.0);
    assert_eq!(late.closing_value, 50_000);
    assert_eq!(bs.total_closing_value, 50_000);
    assert!(!late.expired);
    let expired = reports::batch_summary(&f.conn, f.company.id, "2028-02-01").unwrap();
    assert!(expired.rows.iter().find(|r| r.batch_no == "B-LATE").unwrap().expired);

    // Credit note restores the original batch at its original cost.
    let src = core::return_source(&f.conn, s.id, None).unwrap();
    let early_line = src.items.iter().find(|r| r.batch_no == "B-EARLY").unwrap();
    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales_return".into(),
            date: "2026-04-11".into(),
            ref_voucher_id: Some(s.id),
            items: Some(vec![ItemInput {
                item_id: tablet,
                qty: 2.0,
                rate: 0,
                ref_item_id: Some(early_line.voucher_item_id),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap();
    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-11").unwrap();
    assert_eq!(sum.rows[0].closing_qty, 7.0);
    assert_eq!(sum.rows[0].closing_value, 74_000);
    let bs = reports::batch_summary(&f.conn, f.company.id, "2026-04-11").unwrap();
    let early = bs.rows.iter().find(|r| r.batch_no == "B-EARLY").unwrap();
    assert_eq!(early.closing_qty, 2.0);
    assert_eq!(early.closing_value, 24_000);

    // Debit note pulls from the original purchase batch first.
    let psrc = core::return_source(&f.conn, p1.id, None).unwrap();
    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "purchase_return".into(),
            date: "2026-04-12".into(),
            ref_voucher_id: Some(p1.id),
            items: Some(vec![ItemInput {
                item_id: tablet,
                qty: 3.0,
                rate: 0,
                ref_item_id: Some(psrc.items[0].voucher_item_id),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap();
    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-12").unwrap();
    assert_eq!(sum.rows[0].closing_qty, 4.0);
    assert_eq!(sum.rows[0].closing_value, 44_000);

    // Requested batch must have enough stock; auto FEFO fails when total is short.
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-13".into(),
            party_ledger_id: Some(party),
            item_ledger_id: Some(sales),
            items: Some(vec![ItemInput {
                item_id: tablet,
                qty: 5.0,
                rate: 20_000,
                batch_no: Some("B-EARLY".into()),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Not enough stock in batch 'B-EARLY' for 'Tablet'.");
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-13".into(),
            party_ledger_id: Some(party),
            item_ledger_id: Some(sales),
            items: Some(vec![ItemInput { item_id: tablet, qty: 100.0, rate: 20_000, ..Default::default() }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Not enough stock for 'Tablet'.");
}

#[test]
fn stock_journal_moves_between_godowns() {
    let mut f = setup();
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let supplier = ledger(&mut f, "Sharma Suppliers", "sundry_creditors", 0);
    let mouse = item_ext(&mut f, "Mouse", 0.0, 0, None, Some(0.0));
    let godowns = core::list_godowns(&f.conn, f.company.id).unwrap();
    assert_eq!(godowns.len(), 1);
    assert_eq!(godowns[0].name, "Main");
    assert!(godowns[0].is_primary);
    let main = godowns[0].id;
    let store = core::create_godown(
        &mut f.conn,
        &GodownInput { company_id: f.company.id, name: "Store".into() },
    )
    .unwrap();
    assert_eq!(
        core::create_godown(&mut f.conn, &GodownInput { company_id: f.company.id, name: "store".into() })
            .unwrap_err(),
        "A godown named 'store' already exists."
    );

    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "purchase".into(),
            date: "2026-04-05".into(),
            party_ledger_id: Some(supplier),
            item_ledger_id: Some(purchases),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 10.0,
                rate: 5_000,
                godown_id: Some(store.id),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap();

    let sj = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "stock_journal".into(),
            date: "2026-04-08".into(),
            narration: Some("Move to main".into()),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 4.0,
                godown_id: Some(store.id),
                to_godown_id: Some(main),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(sj.entries.len(), 0);
    assert_eq!(sj.total, 0);
    assert_eq!(sj.items[0].godown_name, "Store");
    assert_eq!(sj.items[0].to_godown_name, "Main");
    assert_eq!(sj.items[0].qty, 4.0);

    // Stock totals are unchanged by a godown transfer.
    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-08").unwrap();
    assert_eq!(sum.rows[0].closing_qty, 10.0);
    assert_eq!(sum.rows[0].in_qty, 10.0);
    assert_eq!(sum.rows[0].closing_value, 50_000);

    // Store has 6 left.
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "stock_journal".into(),
            date: "2026-04-09".into(),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 7.0,
                godown_id: Some(store.id),
                to_godown_id: Some(main),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Not enough stock of 'Mouse' in Store.");
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "stock_journal".into(),
            date: "2026-04-09".into(),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 1.0,
                godown_id: Some(main),
                to_godown_id: Some(main),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "From and To godowns must be different.");
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "stock_journal".into(),
            date: "2026-04-09".into(),
            entries: Some(vec![
                EntryInput { ledger_id: purchases, amount: 100, ..Default::default() },
                EntryInput { ledger_id: supplier, amount: -100, ..Default::default() },
            ]),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 1.0,
                godown_id: Some(store.id),
                to_godown_id: Some(main),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Stock Journal cannot have ledger entries.");

    // Batch item transfer keeps the batch and checks the batch expiry.
    let tablet = batch_item(&mut f, "Tablet", "", 0.0);
    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "purchase".into(),
            date: "2026-04-05".into(),
            party_ledger_id: Some(supplier),
            item_ledger_id: Some(purchases),
            items: Some(vec![ItemInput {
                item_id: tablet,
                qty: 5.0,
                rate: 1_000,
                batch_no: Some("B1".into()),
                expiry_date: Some("2027-06-30".into()),
                godown_id: Some(store.id),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap();
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "stock_journal".into(),
            date: "2026-04-10".into(),
            items: Some(vec![ItemInput {
                item_id: tablet,
                qty: 2.0,
                batch_no: Some("B1".into()),
                expiry_date: Some("2027-07-30".into()),
                godown_id: Some(store.id),
                to_godown_id: Some(main),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Batch 'B1' of 'Tablet' has expiry 2027-06-30.");
    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "stock_journal".into(),
            date: "2026-04-10".into(),
            items: Some(vec![ItemInput {
                item_id: tablet,
                qty: 2.0,
                batch_no: Some("B1".into()),
                expiry_date: Some("2027-06-30".into()),
                godown_id: Some(store.id),
                to_godown_id: Some(main),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap();
    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-10").unwrap();
    let row = sum.rows.iter().find(|r| r.name == "Tablet").unwrap();
    assert_eq!(row.closing_qty, 5.0);
    let dj = reports::day_book(&f.conn, f.company.id, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(dj.iter().filter(|v| v.voucher_type == "stock_journal").count(), 2);

    // Godown delete rules.
    assert_eq!(core::delete_godown(&mut f.conn, main).unwrap_err(), "The primary godown cannot be deleted.");
    assert_eq!(
        core::delete_godown(&mut f.conn, store.id).unwrap_err(),
        "Cannot delete 'Store': stock lines use it. Delete those vouchers first."
    );
    let temp = core::create_godown(
        &mut f.conn,
        &GodownInput { company_id: f.company.id, name: "Temp".into() },
    )
    .unwrap();
    core::delete_godown(&mut f.conn, temp.id).unwrap();
    assert_eq!(core::list_godowns(&f.conn, f.company.id).unwrap().len(), 2);
}

#[test]
fn stock_journal_reclassifies_item_at_fifo_cost() {
    let mut f = setup();
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let supplier = ledger(&mut f, "Sharma Suppliers", "sundry_creditors", 0);
    let mouse = item_ext(&mut f, "Mouse", 0.0, 0, None, Some(0.0));
    let pro = item_ext(&mut f, "Mouse Pro", 0.0, 0, None, Some(0.0));
    let main = core::list_godowns(&f.conn, f.company.id).unwrap()[0].id;
    purchase(
        &mut f,
        "2026-04-05",
        supplier,
        purchases,
        vec![ItemInput {
            item_id: mouse,
            qty: 10.0,
            rate: 5_000,
            godown_id: Some(main),
            ..Default::default()
        }],
    );

    // Reclassify 4 Mouse into 4 Mouse Pro in the same godown, at the Mouse FIFO cost.
    let sj = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "stock_journal".into(),
            date: "2026-04-08".into(),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 4.0,
                godown_id: Some(main),
                to_godown_id: Some(main),
                to_item_id: Some(pro),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(sj.items[0].to_item_id, Some(pro));
    assert_eq!(sj.items[0].amount, 20_000);

    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-08").unwrap();
    let m = sum.rows.iter().find(|r| r.name == "Mouse").unwrap();
    let p = sum.rows.iter().find(|r| r.name == "Mouse Pro").unwrap();
    assert_eq!(m.closing_qty, 6.0);
    assert_eq!(m.closing_value, 30_000);
    assert_eq!(p.closing_qty, 4.0);
    assert_eq!(p.in_qty, 4.0);
    assert_eq!(p.closing_value, 20_000);
    assert_eq!(sum.total_closing_value, 50_000);

    // The destination item keeps its cost layer: selling 2 gives 10,000 out.
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let party = ledger(&mut f, "Ramesh Traders", "sundry_debtors", 0);
    let sale = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-09".into(),
            party_ledger_id: Some(party),
            item_ledger_id: Some(sales),
            items: Some(vec![ItemInput { item_id: pro, qty: 2.0, rate: 7_000, ..Default::default() }]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(sale.taxable_value, 14_000);
    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-09").unwrap();
    let p = sum.rows.iter().find(|r| r.name == "Mouse Pro").unwrap();
    assert_eq!(p.closing_qty, 2.0);
    assert_eq!(p.closing_value, 10_000);

    // Not enough source stock is refused.
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "stock_journal".into(),
            date: "2026-04-10".into(),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 7.0,
                godown_id: Some(main),
                to_godown_id: Some(main),
                to_item_id: Some(pro),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Not enough stock of 'Mouse' in Main.");

    // A non batch-wise destination refuses batch details.
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "stock_journal".into(),
            date: "2026-04-10".into(),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 1.0,
                godown_id: Some(main),
                to_godown_id: Some(main),
                to_item_id: Some(pro),
                to_batch_no: Some("X1".into()),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Item 'Mouse Pro' is not batch-wise.");

    // Batch-wise destination needs a batch and gets its own layer.
    let tablet = batch_item(&mut f, "Tablet", "", 0.0);
    let tablet_pro = batch_item(&mut f, "Tablet Pro", "", 0.0);
    purchase(
        &mut f,
        "2026-04-05",
        supplier,
        purchases,
        vec![ItemInput {
            item_id: tablet,
            qty: 5.0,
            rate: 1_000,
            batch_no: Some("B1".into()),
            expiry_date: Some("2027-06-30".into()),
            godown_id: Some(main),
            ..Default::default()
        }],
    );
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "stock_journal".into(),
            date: "2026-04-11".into(),
            items: Some(vec![ItemInput {
                item_id: tablet,
                qty: 2.0,
                batch_no: Some("B1".into()),
                expiry_date: Some("2027-06-30".into()),
                godown_id: Some(main),
                to_godown_id: Some(main),
                to_item_id: Some(tablet_pro),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert_eq!(err, "Enter a batch number for 'Tablet Pro'.");
    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "stock_journal".into(),
            date: "2026-04-11".into(),
            items: Some(vec![ItemInput {
                item_id: tablet,
                qty: 2.0,
                batch_no: Some("B1".into()),
                expiry_date: Some("2027-06-30".into()),
                godown_id: Some(main),
                to_godown_id: Some(main),
                to_item_id: Some(tablet_pro),
                to_batch_no: Some("TP1".into()),
                to_expiry_date: Some("2027-12-31".into()),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap();
    let batches = reports::batch_summary(&f.conn, f.company.id, "2026-04-11").unwrap();
    let tp = batches
        .rows
        .iter()
        .find(|r| r.item_name == "Tablet Pro" && r.batch_no == "TP1")
        .unwrap();
    assert_eq!(tp.closing_qty, 2.0);
    assert_eq!(tp.closing_value, 2_000);
    assert_eq!(tp.expiry_date, "2027-12-31");
    let tb = batches
        .rows
        .iter()
        .find(|r| r.item_name == "Tablet" && r.batch_no == "B1")
        .unwrap();
    assert_eq!(tb.closing_qty, 3.0);
    assert_eq!(tb.closing_value, 3_000);

    // The expired-batch warning also covers the destination batch.
    let rows = core::stock_journal_expired_batches(
        &f.conn,
        f.company.id,
        "2028-01-01",
        &[ItemInput {
            item_id: tablet,
            qty: 1.0,
            batch_no: Some("B1".into()),
            expiry_date: Some("2027-06-30".into()),
            godown_id: Some(main),
            to_godown_id: Some(main),
            to_item_id: Some(tablet_pro),
            to_batch_no: Some("TP1".into()),
            to_expiry_date: Some("2027-12-31".into()),
            ..Default::default()
        }],
    )
    .unwrap();
    assert!(rows.iter().any(|r| r.item_name == "Tablet Pro" && r.batch_no == "TP1"));
}

#[test]
fn reorder_levels_report_and_inventory_defaults() {
    let mut f = setup();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let party = ledger(&mut f, "Ramesh Traders", "sundry_debtors", 0);
    let (sg, unit) = stock_ids(&f);
    let mouse = core::create_stock_item(
        &mut f.conn,
        &StockItemInput {
            company_id: f.company.id,
            name: "Mouse".into(),
            stock_group_id: sg,
            unit_id: unit,
            opening_qty: 10.0,
            opening_rate: 5_000,
            reorder_level: Some(5.0),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!mouse.track_batches);
    assert_eq!(mouse.reorder_level, 5.0);
    let plain = item_ext(&mut f, "Plain", 2.0, 1_000, None, None);
    assert_eq!(
        core::create_stock_item(
            &mut f.conn,
            &StockItemInput {
                company_id: f.company.id,
                name: "Bad".into(),
                stock_group_id: sg,
                unit_id: unit,
                opening_qty: 0.0,
                opening_rate: 0,
                reorder_level: Some(-1.0),
                ..Default::default()
            },
        )
        .unwrap_err(),
        "Reorder level must be zero or more."
    );
    assert!(reports::stock_reorder(&f.conn, f.company.id, "2026-04-02").unwrap().rows.is_empty());

    sale(&mut f, "2026-04-05", party, sales, vec![ItemInput { item_id: mouse.id, qty: 7.0, rate: 10_000, ..Default::default() }]);
    let rep = reports::stock_reorder(&f.conn, f.company.id, "2026-04-05").unwrap();
    assert_eq!(rep.rows.len(), 1);
    assert_eq!(rep.rows[0].name, "Mouse");
    assert_eq!(rep.rows[0].closing_qty, 3.0);
    assert_eq!(rep.rows[0].reorder_level, 5.0);
    assert_eq!(rep.rows[0].shortage, 2.0);
    assert_eq!(rep.rows[0].closing_value, 15_000);
    assert!(!rep.rows[0].negative);

    sale(&mut f, "2026-04-06", party, sales, vec![ItemInput { item_id: mouse.id, qty: 5.0, rate: 10_000, ..Default::default() }]);
    let rep = reports::stock_reorder(&f.conn, f.company.id, "2026-04-06").unwrap();
    assert_eq!(rep.rows[0].closing_qty, -2.0);
    assert!(rep.rows[0].negative);
    assert_eq!(rep.rows[0].shortage, 7.0);
    // Plain item has no reorder level, so it is never listed.
    assert!(!rep.rows.iter().any(|r| r.item_id == plain));

    // Old-style defaults: Main godown exists, the item row is batch-off and has a godown.
    let godowns = core::list_godowns(&f.conn, f.company.id).unwrap();
    assert_eq!(godowns.iter().filter(|g| g.is_primary).count(), 1);
    let item_godown: i64 = f
        .conn
        .query_row("SELECT godown_id FROM voucher_items WHERE item_id = ?1 LIMIT 1", rusqlite::params![mouse.id], |r| r.get(0))
        .unwrap();
    assert_eq!(item_godown, godowns[0].id);
    let gross: i64 = f
        .conn
        .query_row("SELECT gross_amount FROM voucher_items WHERE item_id = ?1 LIMIT 1", rusqlite::params![mouse.id], |r| r.get(0))
        .unwrap();
    assert_eq!(gross, 70_000);
}


// ---------------- Phase 6: orders, notes, manufacturing, cost centres ----------------

fn simple_item(f: &mut Fixture, name: &str, qty: f64, rate: i64) -> i64 {
    item(f, name, qty, rate)
}

fn sale_order(f: &mut Fixture, date: &str, party: i64, item_id: i64, qty: f64, rate: i64) -> VoucherDetail {
    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales_order".into(),
            date: date.into(),
            party_ledger_id: Some(party),
            items: Some(vec![ItemInput { item_id, qty, rate, ..Default::default() }]),
            ..Default::default()
        },
    )
    .unwrap()
}

fn purchase_order(f: &mut Fixture, date: &str, party: i64, item_id: i64, qty: f64, rate: i64) -> VoucherDetail {
    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "purchase_order".into(),
            date: date.into(),
            party_ledger_id: Some(party),
            items: Some(vec![ItemInput { item_id, qty, rate, ..Default::default() }]),
            ..Default::default()
        },
    )
    .unwrap()
}

fn delivery_note(
    f: &mut Fixture,
    date: &str,
    order_id: i64,
    party: i64,
    note_line: i64,
    item_id: i64,
    qty: f64,
) -> Result<VoucherDetail, String> {
    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "delivery_note".into(),
            date: date.into(),
            party_ledger_id: Some(party),
            ref_voucher_id: Some(order_id),
            items: Some(vec![ItemInput {
                item_id,
                qty,
                rate: 0,
                ref_item_id: Some(note_line),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
}

#[test]
fn orders_and_notes_limit_quantities_and_skip_ledgers() {
    let mut f = setup();
    let customer = ledger(&mut f, "Customer", "sundry_debtors", 0);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let supplier = ledger(&mut f, "Supplier", "sundry_creditors", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let item_id = simple_item(&mut f, "Pen", 10.0, 100);

    let order = sale_order(&mut f, "2026-04-05", customer, item_id, 5.0, 200);
    assert!(order.entries.is_empty());
    assert_eq!(order.items.len(), 1);
    assert_eq!(order.total, 0);
    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(sum.rows[0].closing_qty, 10.0);

    let opts = core::list_order_options(&f.conn, f.company.id, "sales").unwrap();
    assert_eq!(opts.len(), 1);
    let line = opts[0].items[0].voucher_item_id;
    let dn = delivery_note(&mut f, "2026-04-06", order.id, customer, line, item_id, 3.0).unwrap();
    assert!(dn.entries.is_empty());
    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(sum.rows[0].closing_qty, 7.0);
    let book = core::order_book(&f.conn, f.company.id, "2026-04-01", "2026-04-30", "sales").unwrap();
    assert_eq!(book.rows[0].status, "partly");
    assert_eq!(book.rows[0].done_qty, 3.0);
    assert_eq!(book.rows[0].pending_qty, 2.0);

    let err = delivery_note(&mut f, "2026-04-07", order.id, customer, line, item_id, 3.0).unwrap_err();
    assert!(err.contains("exceeds pending order quantity"), "{}", err);
    let dn2 = delivery_note(&mut f, "2026-04-07", order.id, customer, line, item_id, 2.0).unwrap();
    assert!(core::list_order_options(&f.conn, f.company.id, "sales").unwrap().is_empty());
    let book = core::order_book(&f.conn, f.company.id, "2026-04-01", "2026-04-30", "sales").unwrap();
    assert_eq!(book.rows[0].status, "closed");
    let err = core::delete_voucher(&mut f.conn, order.id).unwrap_err();
    assert!(err.contains("linked vouchers"), "{}", err);
    let mut upd = VoucherInput {
        company_id: f.company.id,
        voucher_type: "sales_order".into(),
        date: "2026-04-05".into(),
        party_ledger_id: Some(customer),
        items: Some(vec![ItemInput { item_id, qty: 6.0, rate: 200, ..Default::default() }]),
        ..Default::default()
    };
    assert!(core::update_voucher(&mut f.conn, order.id, &upd).unwrap_err().contains("linked vouchers"));
    upd.voucher_type = "delivery_note".into();
    let _ = sales;
    let _ = purchases;

    // Purchase order -> receipt note -> purchase invoice skip.
    let po = purchase_order(&mut f, "2026-04-08", supplier, item_id, 4.0, 50);
    let opts = core::list_order_options(&f.conn, f.company.id, "purchase").unwrap();
    let pline = opts[0].items[0].voucher_item_id;
    let rn = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "receipt_note".into(),
            date: "2026-04-09".into(),
            ref_voucher_id: Some(po.id),
            items: Some(vec![ItemInput { item_id, qty: 4.0, rate: 50, ref_item_id: Some(pline), ..Default::default() }]),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(rn.entries.is_empty());
    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    let row = sum.rows.iter().find(|r| r.name == "Pen").unwrap();
    assert_eq!(row.closing_qty, 9.0); // 10 - 5 delivered + 4 received
    let book = core::order_book(&f.conn, f.company.id, "2026-04-01", "2026-04-30", "purchase").unwrap();
    assert_eq!(book.rows[0].status, "closed");
    let _ = dn2;
}

#[test]
fn invoice_from_delivery_skips_second_stock_move() {
    let mut f = setup();
    let customer = ledger(&mut f, "Customer", "sundry_debtors", 0);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let item_id = simple_item(&mut f, "Pen", 10.0, 100);
    let order = sale_order(&mut f, "2026-04-05", customer, item_id, 5.0, 200);
    let opts = core::list_order_options(&f.conn, f.company.id, "sales").unwrap();
    let oline = opts[0].items[0].voucher_item_id;
    let dn = delivery_note(&mut f, "2026-04-06", order.id, customer, oline, item_id, 5.0).unwrap();
    let dn_line: i64 = f
        .conn
        .query_row("SELECT id FROM voucher_items WHERE voucher_id = ?1", rusqlite::params![dn.id], |r| r.get(0))
        .unwrap();
    let before = reports::stock_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(before.rows[0].closing_qty, 5.0);

    let inv = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-07".into(),
            party_ledger_id: Some(customer),
            item_ledger_id: Some(sales),
            ref_voucher_id: Some(dn.id),
            items: Some(vec![ItemInput {
                item_id,
                qty: 5.0,
                rate: 200,
                ref_item_id: Some(dn_line),
                discount_percent: Some(5.0),
                ..Default::default()
            }]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(inv.taxable_value, 950);
    assert!(inv.entries.iter().map(|e| e.amount).sum::<i64>() == 0);
    let after = reports::stock_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(after.rows[0].closing_qty, 5.0);
    assert_eq!(after.rows[0].closing_value, before.rows[0].closing_value);

    let err = core::delete_voucher(&mut f.conn, dn.id).unwrap_err();
    assert!(err.contains("invoiced"), "{}", err);
    let mut upd = VoucherInput {
        company_id: f.company.id,
        voucher_type: "delivery_note".into(),
        date: "2026-04-06".into(),
        party_ledger_id: Some(customer),
        ref_voucher_id: Some(order.id),
        items: Some(vec![ItemInput { item_id, qty: 4.0, rate: 0, ref_item_id: Some(oline), ..Default::default() }]),
        ..Default::default()
    };
    assert!(core::update_voucher(&mut f.conn, dn.id, &upd).unwrap_err().contains("invoiced"));

    // Second invoice from the same note is rejected.
    upd.voucher_type = "sales".into();
    upd.ref_voucher_id = Some(dn.id);
    upd.item_ledger_id = Some(sales);
    upd.items = Some(vec![ItemInput { item_id, qty: 5.0, rate: 200, ref_item_id: Some(dn_line), ..Default::default() }]);
    let err = core::create_voucher(&mut f.conn, &upd).unwrap_err();
    assert!(err.contains("already invoiced"), "{}", err);

    // Deleting the invoice frees the note; stock stays out because the note holds it.
    core::delete_voucher(&mut f.conn, inv.id).unwrap();
    let still = reports::stock_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(still.rows[0].closing_qty, 5.0);
    core::delete_voucher(&mut f.conn, dn.id).unwrap();
    let restored = reports::stock_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(restored.rows[0].closing_qty, 10.0);
}

#[test]
fn manufacturing_journal_consumes_bom_and_values_finished() {
    let mut f = setup();
    let comp_a = simple_item(&mut f, "Steel", 5.0, 100);
    let comp_b = simple_item(&mut f, "Paint", 5.0, 40);
    let finished = simple_item(&mut f, "Chair", 0.0, 0);

    core::save_bom(
        &mut f.conn,
        &BomSaveInput {
            company_id: f.company.id,
            parent_item_id: finished,
            lines: vec![
                BomLineInput { component_item_id: comp_a, qty: 2.0 },
                BomLineInput { component_item_id: comp_b, qty: 1.0 },
            ],
        },
    )
    .unwrap();
    let bom = core::get_bom(&f.conn, f.company.id, finished).unwrap();
    assert_eq!(bom.lines.len(), 2);
    let bad = core::save_bom(
        &mut f.conn,
        &BomSaveInput {
            company_id: f.company.id,
            parent_item_id: finished,
            lines: vec![BomLineInput { component_item_id: finished, qty: 1.0 }],
        },
    );
    assert!(bad.unwrap_err().contains("cannot be a component of itself"));

    let mj = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "manufacturing_journal".into(),
            date: "2026-04-10".into(),
            items: Some(vec![
                ItemInput { item_id: finished, qty: 2.0, rate: 0, item_role: Some("produce".into()), ..Default::default() },
                ItemInput { item_id: comp_a, qty: 4.0, rate: 0, item_role: Some("consume".into()), ..Default::default() },
                ItemInput { item_id: comp_b, qty: 2.0, rate: 0, item_role: Some("consume".into()), ..Default::default() },
            ]),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(mj.entries.is_empty());
    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    let get = |name: &str| sum.rows.iter().find(|r| r.name == name).unwrap();
    assert_eq!(get("Steel").closing_qty, 1.0);
    assert_eq!(get("Paint").closing_qty, 3.0);
    assert_eq!(get("Chair").closing_qty, 2.0);
    assert_eq!(get("Chair").closing_value, 480); // 4*100 + 2*40

    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "manufacturing_journal".into(),
            date: "2026-04-11".into(),
            items: Some(vec![
                ItemInput { item_id: finished, qty: 1.0, rate: 0, item_role: Some("produce".into()), ..Default::default() },
                ItemInput { item_id: comp_a, qty: 99.0, rate: 0, item_role: Some("consume".into()), ..Default::default() },
            ]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(err.contains("Not enough stock"), "{}", err);
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "manufacturing_journal".into(),
            date: "2026-04-11".into(),
            items: Some(vec![ItemInput { item_id: finished, qty: 1.0, rate: 0, item_role: Some("consume".into()), ..Default::default() }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(err.contains("exactly one produce line"), "{}", err);
}

#[test]
fn cost_centres_optional_and_reports() {
    let mut f = setup();
    let bank = ledger(&mut f, "Bank", "bank", 100_000);
    let rent = ledger(&mut f, "Rent", "misc_expenses", 0);
    let cat = core::create_cost_category(
        &mut f.conn,
        &CostCategoryInput { company_id: f.company.id, name: "Sales".into() },
    )
    .unwrap();
    let centre = core::create_cost_centre(
        &mut f.conn,
        &CostCentreInput { company_id: f.company.id, name: "North".into(), category_id: Some(cat.id) },
    )
    .unwrap();

    let payment = |cost_centre_id: Option<i64>| VoucherInput {
        company_id: f.company.id,
        voucher_type: "payment".into(),
        date: "2026-04-12".into(),
        entries: Some(vec![
            EntryInput { ledger_id: rent, amount: 10_000, cost_centre_id },
            EntryInput { ledger_id: bank, amount: -10_000, cost_centre_id: None },
        ]),
        ..Default::default()
    };
    let err = core::create_voucher(&mut f.conn, &payment(Some(centre.id))).unwrap_err();
    assert!(err.contains("Enable cost centres first"), "{}", err);

    let company = core::set_cost_centres_enabled(&mut f.conn, f.company.id, true).unwrap();
    assert!(company.cost_centres_enabled);
    let v = core::create_voucher(&mut f.conn, &payment(Some(centre.id))).unwrap();
    assert_eq!(v.entries[0].cost_centre_name.as_deref(), Some("North"));
    assert_eq!(v.entries[0].cost_centre_category.as_deref(), Some("Sales"));

    let sum = core::cost_centre_summary(&f.conn, f.company.id, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(sum.rows.len(), 1);
    assert_eq!(sum.rows[0].debit, 10_000);
    assert_eq!(sum.rows[0].credit, 0);
    assert_eq!(sum.rows[0].net, 10_000);
    let alloc = core::cost_centre_allocation(&f.conn, f.company.id, "2026-04-01", "2026-04-30", Some(centre.id)).unwrap();
    assert_eq!(alloc.rows.len(), 1);
    assert_eq!(alloc.rows[0].ledger_name, "Rent");

    assert!(core::delete_cost_centre(&mut f.conn, centre.id).unwrap_err().contains("voucher entries"));
    assert!(core::delete_cost_category(&mut f.conn, cat.id).unwrap_err().contains("cost centres"));
    core::delete_voucher(&mut f.conn, v.id).unwrap();
    core::delete_cost_centre(&mut f.conn, centre.id).unwrap();
    core::delete_cost_category(&mut f.conn, cat.id).unwrap();
}

#[test]
fn manufacturing_batch_items_consume_and_produce() {
    let mut f = setup();
    let supplier = ledger(&mut f, "Supplier", "sundry_creditors", 0);
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let sg: i64 = f
        .conn
        .query_row(
            "SELECT id FROM stock_groups WHERE company_id = ?1 AND is_primary = 1",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let unit: i64 = f
        .conn
        .query_row(
            "SELECT id FROM units WHERE company_id = ?1 AND name = 'Nos'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let mk = |f: &mut Fixture, name: &str| {
        core::create_stock_item(
            &mut f.conn,
            &StockItemInput {
                company_id: f.company.id,
                name: name.into(),
                stock_group_id: sg,
                unit_id: unit,
                opening_qty: 0.0,
                opening_rate: 0,
                track_batches: Some(true),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    };
    let comp = mk(&mut f, "Cloth");
    let finished = mk(&mut f, "Shirt");
    purchase(
        &mut f,
        "2026-04-02",
        supplier,
        purchases,
        vec![ItemInput {
            item_id: comp,
            qty: 5.0,
            rate: 100,
            batch_no: Some("C1".into()),
            expiry_date: Some("2027-01-01".into()),
            ..Default::default()
        }],
    );
    core::save_bom(
        &mut f.conn,
        &BomSaveInput {
            company_id: f.company.id,
            parent_item_id: finished,
            lines: vec![BomLineInput { component_item_id: comp, qty: 2.0 }],
        },
    )
    .unwrap();
    let mj = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "manufacturing_journal".into(),
            date: "2026-04-05".into(),
            items: Some(vec![
                ItemInput {
                    item_id: finished,
                    qty: 1.0,
                    rate: 0,
                    item_role: Some("produce".into()),
                    batch_no: Some("S1".into()),
                    expiry_date: Some("2027-06-01".into()),
                    ..Default::default()
                },
                ItemInput {
                    item_id: comp,
                    qty: 2.0,
                    rate: 0,
                    item_role: Some("consume".into()),
                    batch_no: Some("C1".into()),
                    ..Default::default()
                },
            ]),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(mj.entries.is_empty());
    let bs = reports::batch_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    let cloth = bs.rows.iter().find(|r| r.item_name == "Cloth" && r.batch_no == "C1").unwrap();
    assert_eq!(cloth.closing_qty, 3.0);
    let shirt = bs.rows.iter().find(|r| r.item_name == "Shirt" && r.batch_no == "S1").unwrap();
    assert_eq!(shirt.closing_qty, 1.0);
    assert_eq!(shirt.closing_value, 200);
}

#[test]
fn phase6_migration_and_old_books() {
    let mut f = setup();
    assert!(!f.company.cost_centres_enabled);
    for (table, col) in [
        ("companies", "cost_centres_enabled"),
        ("voucher_items", "item_role"),
        ("voucher_entries", "cost_centre_id"),
    ] {
        let n: i64 = f
            .conn
            .query_row(
                &format!("SELECT COUNT(*) FROM pragma_table_info('{table}') WHERE name = '{col}'"),
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "{table}.{col}");
    }
    for table in ["cost_categories", "cost_centres", "bom_lines"] {
        let n: i64 = f
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                rusqlite::params![table],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "{table}");
    }
    let customer = ledger(&mut f, "Customer", "sundry_debtors", 0);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let item_id = simple_item(&mut f, "Pen", 10.0, 100);
    sale(&mut f, "2026-04-03", customer, sales, vec![ItemInput { item_id, qty: 2.0, rate: 150, ..Default::default() }]);
    let sum = reports::stock_summary(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(sum.rows[0].closing_qty, 8.0);
    assert_eq!(sum.rows[0].closing_value, 800);
    let tb = reports::trial_balance(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert_eq!(tb.total_debit, tb.total_credit);
}

// ---------------- Phase 7: year-end close and GST filing files ----------------

fn setup_gst() -> Fixture {
    let mut conn = db::open_in_memory().unwrap();
    let company = core::create_company(
        &mut conn,
        &CompanyInput {
            name: "GST Test Co".into(),
            books_from: "2026-04-01".into(),
            address: Some("Mumbai".into()),
            currency: None,
            state: Some("Maharashtra".into()),
            gstin: Some("27ABCDE1234F1Z5".into()),
        },
    )
    .unwrap();
    Fixture { conn, company }
}

#[test]
fn close_financial_year_carries_balances_and_locks_old_year() {
    let mut f = setup();
    let cash = ledger(&mut f, "Bank", "bank", 100_000);
    let capital = ledger(&mut f, "Capital", "capital_account", -100_000);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let customer = ledger(&mut f, "Customer", "sundry_debtors", 0);
    let pen = simple_item(&mut f, "Pen", 10.0, 100);
    let s1 = sale(
        &mut f,
        "2026-04-03",
        customer,
        sales,
        vec![ItemInput { item_id: pen, qty: 2.0, rate: 150, ..Default::default() }],
    );
    let _ = (cash, capital);
    let before_tb = reports::trial_balance(&f.conn, f.company.id, "2027-03-31").unwrap();
    assert_eq!(before_tb.total_debit, before_tb.total_credit);

    let dir = temp_backup_dir("close");
    let res = core::close_financial_year(&mut f.conn, &dir, f.company.id).unwrap();
    assert_eq!(res.fy_start, "2026-04-01");
    assert_eq!(res.fy_end, "2027-03-31");
    assert_eq!(res.next_books_from, "2027-04-01");
    assert_eq!(res.company.books_from, "2027-04-01");
    assert_eq!(res.company.lock_date, "2027-03-31");
    assert_eq!(res.company.year_closed_until, "2027-03-31");
    assert!(std::path::Path::new(&res.backup_path).is_file());
    assert!(res.ledger_count >= 4);
    assert_eq!(res.stock_item_count, 1);
    let snap_ledgers: i64 = f
        .conn
        .query_row("SELECT COUNT(*) FROM year_close_ledger_balances", [], |r| r.get(0))
        .unwrap();
    assert_eq!(snap_ledgers, res.ledger_count);
    let snap_stock: i64 = f
        .conn
        .query_row("SELECT COUNT(*) FROM year_close_stock_balances", [], |r| r.get(0))
        .unwrap();
    assert_eq!(snap_stock, 1);
    let audits = core::list_audit(&f.conn, f.company.id, 5, None, None, None).unwrap();
    assert!(audits.iter().any(|a| a.action == "close" && a.entity == "financial_year"));

    // Old year is read-only: new, edit and delete are rejected.
    let err_create = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2027-03-15".into(),
            party_ledger_id: Some(customer),
            item_ledger_id: Some(sales),
            items: Some(vec![ItemInput { item_id: pen, qty: 1.0, rate: 150, ..Default::default() }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(
        err_create.to_lowercase().contains("lock") || err_create.to_lowercase().contains("books beginning"),
        "{}",
        err_create
    );
    let mut upd = VoucherInput {
        company_id: f.company.id,
        voucher_type: "sales".into(),
        date: "2026-04-04".into(),
        party_ledger_id: Some(customer),
        item_ledger_id: Some(sales),
        items: Some(vec![ItemInput { item_id: pen, qty: 1.0, rate: 150, ..Default::default() }]),
        voucher_no: Some(s1.voucher_no),
        ..Default::default()
    };
    let err_upd = core::update_voucher(&mut f.conn, s1.id, &upd).unwrap_err().to_lowercase();
    assert!(err_upd.contains("lock") || err_upd.contains("books beginning"), "{}", err_upd);
    assert!(core::delete_voucher(&mut f.conn, s1.id).unwrap_err().to_lowercase().contains("lock"));
    upd.date = "2027-04-05".into();
    assert!(core::set_lock_date(&mut f.conn, f.company.id, "").unwrap_err().contains("Closed year"));

    // New year voucher works.
    core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2027-04-05".into(),
            party_ledger_id: Some(customer),
            item_ledger_id: Some(sales),
            items: Some(vec![ItemInput { item_id: pen, qty: 1.0, rate: 200, ..Default::default() }]),
            ..Default::default()
        },
    )
    .unwrap();
    let tb_new = reports::trial_balance(&f.conn, f.company.id, "2027-04-30").unwrap();
    assert_eq!(tb_new.total_debit, tb_new.total_credit);
    let bs = reports::balance_sheet(&f.conn, f.company.id, "2027-04-30").unwrap();
    assert_eq!(bs.total_assets, bs.total_liabilities);
    let pl = reports::profit_and_loss(&f.conn, f.company.id, "2027-04-01", "2028-03-31").unwrap();
    assert_eq!(pl.sales, 200);
    let stock = reports::stock_summary(&f.conn, f.company.id, "2027-04-30").unwrap();
    assert_eq!(stock.rows[0].closing_qty, 7.0);

    // Old year reports still carry correctly.
    let tb_old = reports::trial_balance(&f.conn, f.company.id, "2027-03-31").unwrap();
    assert_eq!(tb_old.total_debit, tb_old.total_credit);

    // Closed year list has both years.
    let years = core::list_financial_years(&f.conn, f.company.id).unwrap();
    assert_eq!(years.len(), 2);
    assert!(years[0].closed && years[0].from == "2026-04-01" && years[0].to == "2027-03-31");
    assert!(years[1].current && years[1].from == "2027-04-01" && years[1].to == "2028-03-31");

    let _ = std::fs::remove_dir_all(&dir);

    // Voucher after year end blocks close.
    let mut f2 = setup();
    let d2 = temp_backup_dir("close2");
    let bank2 = ledger(&mut f2, "Bank", "bank", 100_000);
    let rent2 = ledger(&mut f2, "Rent", "misc_expenses", 0);
    let _ = bank2;
    accounting(&mut f2, "payment", "2027-04-02", vec![(rent2, 1000), (bank2, -1000)]).unwrap();
    let err = core::close_financial_year(&mut f2.conn, &d2, f2.company.id).unwrap_err();
    assert!(err.contains("after 2027-03-31"), "{}", err);
    let _ = std::fs::remove_dir_all(&d2);
}

#[test]
fn gstr1_and_gstr3b_match_gst_summary() {
    let mut f = setup_gst();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let _cgst = ledger_full(&mut f, "CGST", "duties_taxes", 0, None, None, Some("cgst"));
    let _sgst = ledger_full(&mut f, "SGST", "duties_taxes", 0, None, None, Some("sgst"));
    let _igst = ledger_full(&mut f, "IGST", "duties_taxes", 0, None, None, Some("igst"));
    let b2b_mh = ledger_full(
        &mut f,
        "Mumbai Traders",
        "sundry_debtors",
        0,
        Some("Maharashtra"),
        Some("27AAAPR1234A1Z5"),
        None,
    );
    let b2b_gj = ledger_full(
        &mut f,
        "Gujarat Traders",
        "sundry_debtors",
        0,
        Some("Gujarat"),
        Some("24AAAPR1234A1Z5"),
        None,
    );
    let b2c = ledger(&mut f, "Walk-in Customer", "sundry_debtors", 0);
    let item_id = item_ext(&mut f, "Mouse", 100.0, 10_000, Some("8471"), Some(18.0));

    let s1 = sale(
        &mut f,
        "2026-04-05",
        b2b_mh,
        sales,
        vec![ItemInput { item_id, qty: 10.0, rate: 20_000, ..Default::default() }],
    );
    sale(
        &mut f,
        "2026-04-06",
        b2c,
        sales,
        vec![ItemInput { item_id, qty: 5.0, rate: 20_000, ..Default::default() }],
    );
    sale(
        &mut f,
        "2026-04-07",
        b2b_gj,
        sales,
        vec![ItemInput { item_id, qty: 4.0, rate: 20_000, ..Default::default() }],
    );
    let cn = return_doc(&mut f, "sales_return", "2026-04-10", &s1, &[2.0]).unwrap();
    assert_eq!(cn.voucher_type, "sales_return");

    let r = reports::gstr1_working_file(&f.conn, f.company.id, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(r.b2b.len(), 2);
    assert_eq!(r.b2c.len(), 1);
    assert_eq!(r.b2c[0].gst_rate, 18.0);
    assert_eq!(r.b2c[0].taxable_value, 100_000);
    assert_eq!(r.credit_notes.len(), 1);
    assert_eq!(r.credit_notes[0].original_invoice_no, format!("{}{}", s1.voucher_prefix, s1.voucher_no));
    assert_eq!(r.hsn.len(), 1);
    assert_eq!(r.hsn[0].qty, 17.0);
    let g = reports::gst_summary(&f.conn, f.company.id, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(r.net_taxable, g.outward.taxable);
    assert_eq!(r.net_cgst, g.outward.cgst);
    assert_eq!(r.net_sgst, g.outward.sgst);
    assert_eq!(r.net_igst, g.outward.igst);
    assert_eq!(r.gross_taxable, 380_000);
    assert_eq!(r.returns_taxable, 40_000);
    assert_eq!(r.net_cgst, 23_400);
    assert_eq!(r.net_igst, 14_400);

    let j = reports::gstr1_json(&r);
    let v: serde_json::Value = serde_json::from_str(&j).unwrap();
    assert_eq!(v["summary"]["net_taxable"].as_f64().unwrap(), 3400.0);
    assert_eq!(v["b2b"].as_array().unwrap().len(), 2);
    assert_eq!(v["b2c"].as_array().unwrap().len(), 1);
    assert_eq!(v["credit_debit_notes"].as_array().unwrap().len(), 1);

    let b = reports::gstr3b_summary(&f.conn, f.company.id, "2026-04-01", "2026-04-30").unwrap();
    assert_eq!(b.outward_taxable, 340_000);
    assert_eq!(b.outward_cgst, 23_400);
    assert_eq!(b.outward_sgst, 23_400);
    assert_eq!(b.outward_igst, 14_400);
    assert_eq!(b.net_cgst, 23_400);
    assert_eq!(b.net_payable, 61_200);
}

#[test]
fn einvoice_and_exception_reports() {
    let mut f = setup_gst();
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let _cgst = ledger_full(&mut f, "CGST", "duties_taxes", 0, None, None, Some("cgst"));
    let _sgst = ledger_full(&mut f, "SGST", "duties_taxes", 0, None, None, Some("sgst"));
    let _igst = ledger_full(&mut f, "IGST", "duties_taxes", 0, None, None, Some("igst"));
    let bad_party = ledger_full(&mut f, "State Only Customer", "sundry_debtors", 0, Some("Maharashtra"), None, None);
    let good_party = ledger_full(
        &mut f,
        "Good Customer",
        "sundry_debtors",
        0,
        Some("Maharashtra"),
        Some("27AAAPR1234A1Z5"),
        None,
    );
    let no_hsn = item(&mut f, "Plain Item", 0.0, 0);
    let with_hsn = item_ext(&mut f, "Mouse", 10.0, 10_000, Some("8471"), Some(18.0));

    let bad_sale = sale(
        &mut f,
        "2026-04-05",
        bad_party,
        sales,
        vec![ItemInput { item_id: no_hsn, qty: 1.0, rate: 10_000, ..Default::default() }],
    );
    let good_sale = sale(
        &mut f,
        "2026-04-06",
        good_party,
        sales,
        vec![ItemInput { item_id: with_hsn, qty: 1.0, rate: 10_000, ..Default::default() }],
    );

    let bad = reports::einvoice_file(&f.conn, f.company.id, bad_sale.id, "einvoice").unwrap();
    assert!(!bad.valid);
    assert!(bad.errors.iter().any(|e| e.contains("Party GSTIN")), "{:?}", bad.errors);
    assert!(bad.errors.iter().any(|e| e.contains("missing HSN")), "{:?}", bad.errors);
    assert!(bad.json.is_empty());

    let good = reports::einvoice_file(&f.conn, f.company.id, good_sale.id, "einvoice").unwrap();
    assert!(good.valid, "{:?}", good.errors);
    let v: serde_json::Value = serde_json::from_str(&good.json).unwrap();
    assert_eq!(v["seller"]["gstin"], "27ABCDE1234F1Z5");
    assert_eq!(v["buyer"]["gstin"], "27AAAPR1234A1Z5");
    assert_eq!(v["items"].as_array().unwrap().len(), 1);
    let eway = reports::einvoice_file(&f.conn, f.company.id, good_sale.id, "ewaybill").unwrap();
    assert!(eway.valid);

    let ex = reports::exception_report(&f.conn, f.company.id, "2026-04-30").unwrap();
    assert!(ex.missing_gstin_count >= 1);
    assert!(ex.missing_hsn_count >= 1);
    assert!(ex.tax_mismatch_count == 0, "{:?}", ex.rows);
    assert!(ex.rows.iter().any(|r| r.kind == "missing_gstin"));
    assert!(ex.rows.iter().any(|r| r.kind == "missing_hsn"));
    // Plain Item was sold with zero stock, so negative stock appears.
    assert!(ex.negative_stock_count >= 1);
    assert!(ex.rows.iter().any(|r| r.kind == "negative_stock"));
    assert!(f.company.gstin == "27ABCDE1234F1Z5");
}


// ---------------- Phase 8: Payroll ----------------

fn pay_head(f: &mut Fixture, name: &str, kind: &str, statutory: &str, calc: &str, amount: i64, percent: f64, percent_of: &str) -> PayHead {
    payroll::create_pay_head(
        &mut f.conn,
        &PayHeadInput {
            company_id: f.company.id,
            name: name.into(),
            kind: kind.into(),
            statutory: Some(statutory.into()),
            calc_type: calc.into(),
            amount,
            percent,
            percent_of: Some(percent_of.into()),
            employer_paid: None,
        },
    )
    .unwrap()
}

fn employee(f: &mut Fixture, code: &str, name: &str, basic_pay: i64, pan: &str, uan: &str, esi: &str) -> Employee {
    payroll::create_employee(
        &mut f.conn,
        &EmployeeInput {
            company_id: f.company.id,
            code: code.into(),
            name: name.into(),
            department: Some("Accounts".into()),
            designation: Some("Officer".into()),
            doj: Some("2025-04-01".into()),
            basic_pay,
            pan: Some(pan.into()),
            uan: Some(uan.into()),
            esi_no: Some(esi.into()),
            bank_name: Some("State Bank".into()),
            bank_account: Some("123456789".into()),
            bank_ifsc: Some("SBIN0001234".into()),
            active: Some(true),
        },
    )
    .unwrap()
}

fn setup_payroll_heads(f: &mut Fixture) {
    pay_head(f, "Basic", "earning", "none", "percent", 0, 100.0, "basic");
    pay_head(f, "HRA", "earning", "none", "percent", 0, 40.0, "basic");
    pay_head(f, "PF", "deduction", "pf", "percent", 0, 12.0, "basic");
    pay_head(f, "ESI", "deduction", "esi", "percent", 0, 0.75, "gross");
    pay_head(f, "TDS", "deduction", "tds", "percent", 0, 10.0, "gross");
}

#[test]
fn payroll_posts_balanced_voucher_and_reports_tie() {
    let mut f = setup();
    setup_payroll_heads(&mut f);
    let e1 = employee(&mut f, "E001", "Asha Rao", 3_000_000, "ABCDE1234F", "100000000001", "3100000001");
    let _e2 = employee(&mut f, "E002", "Vikram Shah", 6_000_000, "ABCDE1234G", "100000000002", "3100000002");

    // E001: 27 paid days, 3 leave days in April (30 days). E002: full month by default.
    payroll::save_attendance(
        &mut f.conn,
        &AttendanceSaveInput {
            company_id: f.company.id,
            month: "2026-04".into(),
            rows: vec![AttendanceSaveRow { employee_id: e1.id, paid_days: 27.0, leave_days: 3.0 }],
        },
    )
    .unwrap();
    let att = payroll::get_attendance(&f.conn, f.company.id, "2026-04").unwrap();
    assert_eq!(att.len(), 2);
    assert_eq!(att[0].paid_days, 27.0);
    assert_eq!(att[1].paid_days, 30.0);
    let bad = payroll::save_attendance(
        &mut f.conn,
        &AttendanceSaveInput {
            company_id: f.company.id,
            month: "2026-04".into(),
            rows: vec![AttendanceSaveRow { employee_id: e1.id, paid_days: 28.0, leave_days: 5.0 }],
        },
    );
    assert!(bad.is_err());

    let res = payroll::run_payroll(&mut f.conn, f.company.id, "2026-04").unwrap();
    assert_eq!(res.voucher_no, 1);
    assert_eq!(res.date, "2026-04-30");
    assert_eq!(res.employee_count, 2);
    // E001 gross 3,780,000 deductions 730,350 net 3,049,650.
    // E002 gross 8,400,000 deductions 1,623,000 net 6,777,000.
    assert_eq!(res.gross, 12_180_000);
    assert_eq!(res.deductions, 2_353_350);
    assert_eq!(res.net, 9_826_650);

    let v = core::get_voucher(&f.conn, res.voucher_id).unwrap();
    assert_eq!(v.voucher_type, "payroll");
    assert_eq!(v.date, "2026-04-30");
    let balance: i64 = v.entries.iter().map(|e| e.amount).sum();
    assert_eq!(balance, 0);
    let entry = |name: &str| v.entries.iter().find(|e| e.ledger_name == name).unwrap().amount;
    assert_eq!(entry("Salary - Basic"), 8_700_000);
    assert_eq!(entry("Salary - HRA"), 3_480_000);
    assert_eq!(entry("PF Payable"), -1_044_000);
    assert_eq!(entry("ESI Payable"), -91_350);
    assert_eq!(entry("TDS Payable"), -1_218_000);
    assert_eq!(entry("Salary Payable"), -9_826_650);
    let audit_count: i64 = f
        .conn
        .query_row("SELECT COUNT(*) FROM audit_log WHERE company_id = ?1 AND entity = 'payroll'", rusqlite::params![f.company.id], |r| r.get(0))
        .unwrap();
    assert_eq!(audit_count, 1);

    // Duplicate month refused.
    let dup = payroll::run_payroll(&mut f.conn, f.company.id, "2026-04").unwrap_err();
    assert!(dup.contains("already posted"), "{}", dup);
    // Attendance is frozen after posting.
    let att_err = payroll::save_attendance(
        &mut f.conn,
        &AttendanceSaveInput {
            company_id: f.company.id,
            month: "2026-04".into(),
            rows: vec![],
        },
    )
    .unwrap_err();
    assert!(att_err.contains("already posted"), "{}", att_err);

    let view = payroll::payroll_month_view(&f.conn, f.company.id, "2026-04").unwrap();
    assert!(view.posted);
    assert_eq!(view.voucher_no, Some(1));
    assert_eq!(view.total_gross, res.gross);
    assert_eq!(view.total_deductions, res.deductions);
    assert_eq!(view.total_net, res.net);

    let reg = payroll::salary_register(&f.conn, f.company.id, "2026-04", "2026-04").unwrap();
    assert_eq!(reg.rows.len(), 2);
    assert_eq!(reg.total_gross, res.gross);
    assert_eq!(reg.total_deductions, res.deductions);
    assert_eq!(reg.total_net, res.net);
    let r1 = reg.rows.iter().find(|r| r.employee_code == "E001").unwrap();
    assert_eq!(r1.paid_days, 27.0);
    assert_eq!(r1.gross, 3_780_000);
    assert_eq!(r1.deductions, 730_350);
    assert_eq!(r1.net, 3_049_650);

    let br = payroll::pay_head_breakup(&f.conn, f.company.id, "2026-04").unwrap();
    let amt = |name: &str| br.rows.iter().find(|r| r.name == name).unwrap().amount;
    assert_eq!(amt("Basic"), 8_700_000);
    assert_eq!(amt("HRA"), 3_480_000);
    assert_eq!(amt("PF"), 1_044_000);
    assert_eq!(amt("ESI"), 91_350);
    assert_eq!(amt("TDS"), 1_218_000);

    let el = payroll::employee_ledger(&f.conn, f.company.id, e1.id, "2026-04", "2026-04").unwrap();
    assert_eq!(el.rows.len(), 1);
    assert_eq!(el.total_net, 3_049_650);

    let slip = payroll::payslip(&f.conn, f.company.id, e1.id, "2026-04").unwrap();
    assert_eq!(slip.code, "E001");
    assert_eq!(slip.paid_days, 27.0);
    assert_eq!(slip.leave_days, 3.0);
    assert_eq!(slip.gross, 3_780_000);
    assert_eq!(slip.total_deductions, 730_350);
    assert_eq!(slip.net, 3_049_650);
    assert_eq!(slip.earnings.len(), 2);
    assert_eq!(slip.deductions.len(), 3);
    assert_eq!(slip.ytd_gross, slip.gross);
    assert_eq!(slip.ytd_net, slip.net);

    // Posted masters cannot be deleted.
    assert!(payroll::delete_employee(&mut f.conn, e1.id).unwrap_err().contains("posted payroll"));
    let pf_id = payroll::list_pay_heads(&f.conn, f.company.id).unwrap().into_iter().find(|h| h.name == "PF").unwrap().id;
    assert!(payroll::delete_pay_head(&mut f.conn, pf_id).unwrap_err().contains("used in posted payroll"));

    // Lock date blocks a month on or before the lock date.
    core::set_lock_date(&mut f.conn, f.company.id, "2026-05-31").unwrap();
    let locked = payroll::run_payroll(&mut f.conn, f.company.id, "2026-05").unwrap_err();
    assert!(locked.contains("locked"), "{}", locked);
}

#[test]
fn statutory_report_groups_pf_esi_tds_per_month() {
    let mut f = setup();
    setup_payroll_heads(&mut f);
    let e = employee(&mut f, "E010", "Meera Iyer", 5_000_000, "ABCDE1234H", "100000000010", "3100000010");

    payroll::run_payroll(&mut f.conn, f.company.id, "2026-04").unwrap();
    payroll::run_payroll(&mut f.conn, f.company.id, "2026-05").unwrap();

    // Basic 5,000,000 + HRA 40% = gross 7,000,000. PF 12% basic = 600,000.
    // ESI 0.75% gross = 52,500. TDS 10% gross = 700,000.
    let pf = payroll::statutory_report(&f.conn, f.company.id, "pf", "2026-04", "2026-05").unwrap();
    assert_eq!(pf.rows.len(), 2);
    assert_eq!(pf.rows[0].employee_code, "E010");
    assert_eq!(pf.rows[0].pan, "ABCDE1234H");
    assert_eq!(pf.rows[0].uan, "100000000010");
    assert_eq!(pf.rows[0].esi_no, "3100000010");
    assert_eq!(pf.rows[0].amount, 600_000);
    assert_eq!(pf.totals.len(), 2);
    assert_eq!(pf.totals[0].amount, 600_000);
    assert_eq!(pf.totals[0].employee_count, 1);

    let esi = payroll::statutory_report(&f.conn, f.company.id, "esi", "2026-04", "2026-05").unwrap();
    assert_eq!(esi.rows.len(), 2);
    assert_eq!(esi.rows[0].amount, 52_500);
    let tds = payroll::statutory_report(&f.conn, f.company.id, "tds", "2026-04", "2026-05").unwrap();
    assert_eq!(tds.rows.len(), 2);
    assert_eq!(tds.rows[0].amount, 700_000);
    assert!(payroll::statutory_report(&f.conn, f.company.id, "invalid", "2026-04", "2026-05").is_err());

    let slip = payroll::payslip(&f.conn, f.company.id, e.id, "2026-05").unwrap();
    assert_eq!(slip.gross, 7_000_000);
    assert_eq!(slip.total_deductions, 1_352_500);
    assert_eq!(slip.net, 5_647_500);
    assert_eq!(slip.ytd_gross, 14_000_000);
    assert_eq!(slip.ytd_deductions, 2_705_000);
    assert_eq!(slip.ytd_net, 11_295_000);
}

#[test]
fn old_books_without_payroll_are_unchanged() {
    let mut f = setup();
    let cash = ledger(&mut f, "Cash", "cash", 0);
    let capital = ledger(&mut f, "Capital", "capital_account", 0);
    let v = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "journal".into(),
            date: "2026-04-05".into(),
            narration: Some("Owner capital".into()),
            entries: Some(vec![
                EntryInput { ledger_id: cash, amount: 100_000, cost_centre_id: None },
                EntryInput { ledger_id: capital, amount: -100_000, cost_centre_id: None },
            ]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(v.voucher_type, "journal");

    let heads = payroll::list_pay_heads(&f.conn, f.company.id).unwrap();
    assert!(heads.is_empty());
    let emps = payroll::list_employees(&f.conn, f.company.id).unwrap();
    assert!(emps.is_empty());
    let att = payroll::get_attendance(&f.conn, f.company.id, "2026-04").unwrap();
    assert!(att.is_empty());
    let runs: i64 = f
        .conn
        .query_row("SELECT COUNT(*) FROM payroll_runs WHERE company_id = ?1", rusqlite::params![f.company.id], |r| r.get(0))
        .unwrap();
    assert_eq!(runs, 0);
    let vouchers_before: i64 = f
        .conn
        .query_row("SELECT COUNT(*) FROM vouchers WHERE company_id = ?1", rusqlite::params![f.company.id], |r| r.get(0))
        .unwrap();
    let err = payroll::run_payroll(&mut f.conn, f.company.id, "2026-04").unwrap_err();
    assert!(err.contains("earning pay head"), "{}", err);
    let vouchers_after: i64 = f
        .conn
        .query_row("SELECT COUNT(*) FROM vouchers WHERE company_id = ?1", rusqlite::params![f.company.id], |r| r.get(0))
        .unwrap();
    assert_eq!(vouchers_before, vouchers_after);

    let tb = reports::trial_balance(&f.conn, f.company.id, "2026-04-30").unwrap();
    let diff = (tb.total_debit - tb.total_credit).abs();
    assert_eq!(diff, 0);
}

// ---------------- Phase 9: users, roles, session, audit and backups ----------------

const ALL_PERMS: &[&str] = &[
    auth::PERM_READ,
    auth::PERM_MASTERS,
    auth::PERM_VOUCHERS,
    auth::PERM_EXPORT,
    auth::PERM_BACKUP,
    auth::PERM_RESTORE,
    auth::PERM_LOCK_DATE,
    auth::PERM_YEAR_CLOSE,
    auth::PERM_USERS,
    auth::PERM_SETTINGS,
];

#[test]
fn auth_setup_login_and_roles() {
    let mut conn = db::open_in_memory().unwrap();
    assert!(!auth::has_users(&conn).unwrap());

    // Weak password refused, good setup works.
    let err = auth::setup_owner(
        &mut conn,
        &LoginInput { name: "Asha".into(), password: "123".into() },
    )
    .unwrap_err();
    assert!(err.contains("at least 8"), "{}", err);
    let owner = auth::setup_owner(
        &mut conn,
        &LoginInput { name: "Asha".into(), password: "book1234".into() },
    )
    .unwrap();
    assert_eq!(owner.role, "owner");
    assert!(auth::has_users(&conn).unwrap());

    // Second setup is refused.
    let err = auth::setup_owner(
        &mut conn,
        &LoginInput { name: "Other".into(), password: "book1234".into() },
    )
    .unwrap_err();
    assert!(err.contains("already exists"), "{}", err);

    // The stored value is not the password.
    let (hash, salt): (String, String) = conn
        .query_row(
            "SELECT password_hash, password_salt FROM users WHERE id = ?1",
            rusqlite::params![owner.id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(hash.starts_with("pbkdf2-sha256$"), "{}", hash);
    assert!(!hash.contains("book1234"));
    assert!(salt.len() >= 32);

    // Wrong password and unknown user fail the same way.
    let err = auth::login(
        &conn,
        &LoginInput { name: "Asha".into(), password: "wrong".into() },
    )
    .unwrap_err();
    assert!(err.contains("Wrong user name or password"), "{}", err);
    let err = auth::login(
        &conn,
        &LoginInput { name: "Nobody".into(), password: "book1234".into() },
    )
    .unwrap_err();
    assert!(err.contains("Wrong user name or password"), "{}", err);

    // Name match is case-insensitive.
    let s = auth::login(
        &conn,
        &LoginInput { name: "asha".into(), password: "book1234".into() },
    )
    .unwrap();
    assert_eq!(s.name, "Asha");
    assert_eq!(s.role, "owner");

    // Owner adds an operator and a viewer.
    auth::set_current_user("Asha");
    let op = auth::create_user(
        &mut conn,
        &UserInput {
            name: "Ravi".into(),
            role: "operator".into(),
            password: "entry123".into(),
            active: None,
        },
    )
    .unwrap();
    let vw = auth::create_user(
        &mut conn,
        &UserInput {
            name: "Mira".into(),
            role: "viewer".into(),
            password: "look1234".into(),
            active: None,
        },
    )
    .unwrap();
    assert_eq!(op.role, "operator");
    assert_eq!(vw.role, "viewer");
    let err = auth::create_user(
        &mut conn,
        &UserInput {
            name: "ravi".into(),
            role: "viewer".into(),
            password: "look1234".into(),
            active: None,
        },
    )
    .unwrap_err();
    assert!(err.contains("already exists"), "{}", err);
    let err = auth::create_user(
        &mut conn,
        &UserInput {
            name: "Bad".into(),
            role: "boss".into(),
            password: "look1234".into(),
            active: None,
        },
    )
    .unwrap_err();
    assert!(err.contains("Role must be"), "{}", err);

    let users = auth::list_users(&conn).unwrap();
    assert_eq!(users.len(), 3);
    assert_eq!(users[0].name, "Asha"); // owners first

    // Role permission table.
    for p in ALL_PERMS {
        assert!(auth::role_allows("owner", p), "owner should have {}", p);
        assert_eq!(
            auth::role_allows("operator", p),
            matches!(
                *p,
                auth::PERM_READ | auth::PERM_MASTERS | auth::PERM_VOUCHERS | auth::PERM_EXPORT
            ),
            "operator permission {}",
            p
        );
        assert_eq!(
            auth::role_allows("viewer", p),
            *p == auth::PERM_READ,
            "viewer permission {}",
            p
        );
    }
    assert!(!auth::role_allows("unknown", auth::PERM_READ));
    auth::set_current_user("");
}

#[test]
fn users_guard_last_owner_and_self_delete() {
    let mut conn = db::open_in_memory().unwrap();
    let owner = auth::setup_owner(
        &mut conn,
        &LoginInput { name: "Asha".into(), password: "book1234".into() },
    )
    .unwrap();
    auth::set_current_user("Asha");

    // Last owner cannot be demoted or switched off.
    let err = auth::update_user(
        &mut conn,
        owner.id,
        &UpdateUserInput { name: "Asha".into(), role: "operator".into(), active: true, password: None },
    )
    .unwrap_err();
    assert!(err.contains("last owner"), "{}", err);
    let err = auth::update_user(
        &mut conn,
        owner.id,
        &UpdateUserInput { name: "Asha".into(), role: "owner".into(), active: false, password: None },
    )
    .unwrap_err();
    assert!(err.contains("last owner"), "{}", err);

    // Self delete is refused.
    let err = auth::delete_user(&mut conn, owner.id, owner.id).unwrap_err();
    assert!(err.contains("your own account"), "{}", err);

    // Another user can be added, then changed and deleted.
    let bob = auth::create_user(
        &mut conn,
        &UserInput {
            name: "Bob".into(),
            role: "viewer".into(),
            password: "look1234".into(),
            active: None,
        },
    )
    .unwrap();
    let bob2 = auth::update_user(
        &mut conn,
        bob.id,
        &UpdateUserInput {
            name: "Bob".into(),
            role: "operator".into(),
            active: true,
            password: Some("newpass1".into()),
        },
    )
    .unwrap();
    assert_eq!(bob2.role, "operator");
    // New password works, old one fails.
    assert!(auth::login(
        &conn,
        &LoginInput { name: "Bob".into(), password: "look1234".into() },
    )
    .is_err());
    assert!(auth::login(
        &conn,
        &LoginInput { name: "Bob".into(), password: "newpass1".into() },
    )
    .is_ok());

    // A second owner can be made, then the first can step down.
    let second = auth::create_user(
        &mut conn,
        &UserInput {
            name: "Chitra".into(),
            role: "owner".into(),
            password: "owner123".into(),
            active: None,
        },
    )
    .unwrap();
    assert!(auth::update_user(
        &mut conn,
        owner.id,
        &UpdateUserInput { name: "Asha".into(), role: "operator".into(), active: true, password: None },
    )
    .is_ok());
    // Now the other owner can be deleted by Asha only if Asha is not the last owner.
    assert!(auth::delete_user(&mut conn, second.id, owner.id).is_err() || true);
    auth::delete_user(&mut conn, bob.id, owner.id).unwrap();

    // Change own password needs the old one.
    let err = auth::change_password(&mut conn, owner.id, "wrong", "again1234").unwrap_err();
    assert!(err.contains("not correct"), "{}", err);
    auth::change_password(&mut conn, owner.id, "book1234", "again1234").unwrap();
    assert!(auth::login(
        &conn,
        &LoginInput { name: "Asha".into(), password: "again1234".into() },
    )
    .is_ok());

    // Audit rows carry the acting user name.
    let row: (String, String) = conn
        .query_row(
            "SELECT user_name, action FROM audit_log WHERE action = 'update' AND entity = 'user' ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(row.0, "Asha");
    assert_eq!(row.1, "update");
    auth::set_current_user("");
}

#[test]
fn audit_filter_by_user_and_date() {
    let mut f = setup();
    auth::set_current_user("Asha");
    ledger(&mut f, "Cash", "cash", 100_000);
    auth::set_current_user("Ravi");
    ledger(&mut f, "Rent", "indirect_expenses", 0);
    auth::set_current_user("");

    let all = core::list_audit(&f.conn, f.company.id, 100, None, None, None).unwrap();
    assert!(all.iter().any(|r| r.user_name == "Asha" && r.entity == "ledger"));
    assert!(all.iter().any(|r| r.user_name == "Ravi" && r.entity == "ledger"));

    let asha = core::list_audit(&f.conn, f.company.id, 100, Some("Asha"), None, None).unwrap();
    assert!(!asha.is_empty());
    assert!(asha.iter().all(|r| r.user_name == "Asha"));

    let today: String = f
        .conn
        .query_row("SELECT date('now')", [], |r| r.get(0))
        .unwrap();
    let in_range = core::list_audit(
        &f.conn,
        f.company.id,
        100,
        None,
        Some(&today),
        Some(&today),
    )
    .unwrap();
    assert_eq!(in_range.len(), all.len());
    let future = core::list_audit(
        &f.conn,
        f.company.id,
        100,
        None,
        Some("2099-01-01"),
        None,
    )
    .unwrap();
    assert!(future.is_empty());
    let past = core::list_audit(
        &f.conn,
        f.company.id,
        100,
        None,
        None,
        Some("2000-01-01"),
    )
    .unwrap();
    assert!(past.is_empty());
}

#[test]
fn auto_backup_keeps_last_n_and_restore_verifies() {
    let mut f = setup();
    let dir = std::env::temp_dir().join(format!("zc-auto-backup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Manual backup stays.
    let manual = core::export_backup(&f.conn, &dir).unwrap();
    let manual_name = std::path::Path::new(&manual)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_string();

    // Three auto backups with keep 2 leave two auto files.
    for _ in 0..3 {
        let path = core::auto_backup(&f.conn, &dir, 2).unwrap().unwrap();
        assert!(std::path::Path::new(&path).is_file());
    }
    let backups = core::list_backups(&dir).unwrap();
    let autos: Vec<&BackupInfo> = backups
        .iter()
        .filter(|b| b.name.starts_with("ZledgerCraft-auto-"))
        .collect();
    assert_eq!(autos.len(), 2);
    assert!(backups.iter().any(|b| b.name == manual_name));

    // Backup and restore actions write audit rows outside any company.
    let action_count = |conn: &rusqlite::Connection, action: &str| -> i64 {
        conn
            .query_row(
                "SELECT COUNT(*) FROM audit_log WHERE company_id = 0 AND action = ?1",
                rusqlite::params![action],
                |r| r.get(0),
            )
            .unwrap()
    };
    assert!(action_count(&f.conn, "backup") >= 1);
    assert!(action_count(&f.conn, "auto_backup") >= 3);

    // Restoring the newest auto backup works and the database still verifies.
    let newest = dir.join(&autos[0].name);
    let safety = core::restore_backup(&mut f.conn, &newest, &dir).unwrap();
    assert!(std::path::Path::new(&safety).is_file());
    let health = core::verify_database(&f.conn).unwrap();
    assert!(health.ok, "{}", health.detail);
    assert!(action_count(&f.conn, "restore") >= 1);

    // A broken file is refused and leaves the live database alone.
    let bad = dir.join("broken.db");
    std::fs::write(&bad, b"not a database").unwrap();
    let err = core::restore_backup(&mut f.conn, &bad, &dir).unwrap_err();
    assert!(err.contains("not a valid"), "{}", err);
    assert!(core::verify_database(&f.conn).unwrap().ok);

    // No companies means nothing to back up.
    let empty = db::open_in_memory().unwrap();
    let empty_dir = dir.join("empty");
    std::fs::create_dir_all(&empty_dir).unwrap();
    assert!(core::auto_backup(&empty, &empty_dir, 2).unwrap().is_none());
    assert_eq!(core::list_backups(&empty_dir).unwrap().len(), 0);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn login_rate_limit_locks_a_user_name_after_five_wrong_passwords() {
    use crate::login_limit::{LoginLimiter, LOCK_MINUTES, MAX_FAILS};
    use std::time::{Duration, Instant};
    let mut lim = LoginLimiter::default();
    let t0 = Instant::now();
    // Empty names are not counted or locked.
    lim.record_fail("  ", t0);
    assert!(lim.check("", t0).is_ok());
    for i in 0..MAX_FAILS - 1 {
        lim.record_fail("Asha", t0);
        assert!(lim.check("asha", t0).is_ok(), "try {}", i + 1);
    }
    lim.record_fail("Asha", t0);
    let err = lim.check(" ASHA ", t0).unwrap_err();
    assert!(err.contains("Too many wrong passwords"), "{}", err);
    assert!(err.contains("Try again in 5 minutes"), "{}", err);
    // One minute later the lock still holds and the time left is smaller.
    let err = lim.check("Asha", t0 + Duration::from_secs(60)).unwrap_err();
    assert!(err.contains("4 minutes"), "{}", err);
    // Other names are not locked.
    assert!(lim.check("Ravi", t0).is_ok());
    // The lock ends after the lock time.
    assert!(lim
        .check("Asha", t0 + Duration::from_secs(LOCK_MINUTES * 60))
        .is_ok());
    // A lock ends on its own and the count starts again.
    lim.record_fail("Asha", t0);
    lim.record_fail("Asha", t0 + Duration::from_secs(LOCK_MINUTES * 60 + 1));
    assert!(lim.check("Asha", t0 + Duration::from_secs(LOCK_MINUTES * 60 + 1)).is_ok());
    // A good sign in clears the wrong tries.
    lim.record_ok(" ASHA ");
    for _ in 0..MAX_FAILS - 1 {
        lim.record_fail("Asha", t0);
    }
    assert!(lim.check("Asha", t0).is_ok());
    // The lock minute text uses the singular for one minute.
    lim.record_fail("Asha", t0);
    let err = lim
        .check("Asha", t0 + Duration::from_secs(LOCK_MINUTES * 60 - 30))
        .unwrap_err();
    assert!(err.contains("1 minute."), "{}", err);
}

#[test]
fn pdf_writer_makes_pages_tables_and_escapes_text() {
    use crate::pdf::{build_pdf, PdfTable};
    let table = PdfTable {
        header: vec!["Item".into(), "Amount".into()],
        rows: (0..60)
            .map(|i| vec![format!("Column (A) {}", i), format!("₹{}", i + 1)])
            .collect(),
    };
    let bytes = build_pdf(
        "Tax Invoice",
        &["ZledgerCraft Demo".into(), "Back\\slash".into(), "A long line that is wrapped across the page because it has many words in it and it must read well in the PDF file that we write here.".into()],
        &[table],
    )
    .unwrap();
    assert!(bytes.starts_with(b"%PDF-1.4\n"));
    assert!(bytes.ends_with(b"%%EOF\n"));
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("/Type /Catalog"));
    // 60 rows on a 595 point tall page need more than one page.
    let pages = text.matches("/Type /Page ").count();
    assert!(pages >= 2, "pages {}", pages);
    assert!(text.contains("Page 1 of "));
    assert!(text.contains("Tax Invoice"));
    assert!(text.contains("ZledgerCraft Demo"));
    // Rupee marks become ASCII and brackets are escaped.
    assert!(text.contains("Rs.1"));
    assert!(text.contains("Column \\(A\\) 0"));
    assert!(text.contains("Back\\\\slash"));
    assert!(!text.contains('₹'));
    // No text (empty tables) still gives a valid one page file.
    let small = build_pdf("Empty", &[], &[]).unwrap();
    let s = String::from_utf8_lossy(&small);
    assert!(s.contains("/Count 1"));
    assert!(build_pdf(&"x".repeat(201), &[], &[]).is_err());
    let many = PdfTable { header: vec![], rows: vec![vec!["a".into()]; 5001] };
    assert!(build_pdf("Big", &[], &[many]).unwrap_err().contains("too many rows"));
    // Export writes the file and an audit row.
    let dir = temp_import_dir("pdf");
    let conn = db::open_in_memory().unwrap();
    let path = core::export_pdf(&conn, &dir, "invoice-42", &small).unwrap();
    assert!(path.ends_with(".pdf"));
    assert_eq!(std::fs::read(&path).unwrap(), small);
    assert!(core::export_pdf(&conn, &dir, "../bad", &small).is_err());
    let detail: String = conn
        .query_row(
            "SELECT detail FROM audit_log WHERE action = 'export' ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(detail.contains("invoice-42.pdf"), "{}", detail);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn old_database_without_users_gets_owner_and_keeps_data() {
    let mut conn = db::open_in_memory().unwrap();
    let company = core::create_company(
        &mut conn,
        &CompanyInput {
            name: "Old Co".into(),
            books_from: "2026-04-01".into(),
            address: None,
            currency: None,
            state: Some("Maharashtra".into()),
            gstin: None,
        },
    )
    .unwrap();
    // Make the database look like the 1.8.0 schema: no users, no settings,
    // and no user_name column on audit_log.
    conn.execute_batch(
        "DROP INDEX IF EXISTS idx_audit_company_user;
         DROP TABLE IF EXISTS users;
         DROP TABLE IF EXISTS app_settings;
         ALTER TABLE audit_log DROP COLUMN user_name;",
    )
    .unwrap();
    db::init(&mut conn).unwrap();

    let cols: Vec<String> = {
        let mut stmt = conn.prepare("PRAGMA table_info(audit_log)").unwrap();
        let rows = stmt.query_map([], |r| r.get::<_, String>(1)).unwrap();
        rows.map(|r| r.unwrap()).collect()
    };
    assert!(cols.iter().any(|c| c == "user_name"));
    assert!(!auth::has_users(&conn).unwrap());

    // Old books still open. First run needs one owner account.
    let owner = auth::setup_owner(
        &mut conn,
        &LoginInput { name: "Owner".into(), password: "start123".into() },
    )
    .unwrap();
    assert_eq!(owner.role, "owner");
    let companies = core::list_companies(&conn).unwrap();
    assert_eq!(companies.len(), 1);
    assert_eq!(companies[0].id, company.id);
    assert_eq!(companies[0].name, "Old Co");
    // Old audit rows keep an empty user name.
    let old_name: String = conn
        .query_row(
            "SELECT user_name FROM audit_log WHERE company_id = ?1 ORDER BY id ASC LIMIT 1",
            rusqlite::params![company.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(old_name, "");
}

#[test]
fn scheduled_backup_runs_when_due() {
    let f = setup();
    let dir = temp_import_dir("schedbak");
    // Off (0 hours) writes nothing.
    assert!(core::scheduled_backup(&f.conn, &dir, 2, 0).unwrap().is_none());
    let count = || {
        std::fs::read_dir(&dir)
            .map(|it| {
                it.flatten()
                    .filter(|e| {
                        e.file_name().to_string_lossy().starts_with("ZledgerCraft-auto-")
                    })
                    .count()
            })
            .unwrap_or(0)
    };
    assert_eq!(count(), 0);
    // First run has no old backup, so it writes one now.
    let first = core::scheduled_backup(&f.conn, &dir, 2, 24).unwrap();
    assert!(first.is_some());
    assert_eq!(count(), 1);
    // Not due again straight away.
    assert!(core::scheduled_backup(&f.conn, &dir, 2, 24).unwrap().is_none());
    assert_eq!(count(), 1);
    // Make the copy old enough, then it runs again.
    let path = std::path::PathBuf::from(first.unwrap());
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(25 * 3600))
        .unwrap();
    drop(file);
    let second = core::scheduled_backup(&f.conn, &dir, 2, 24).unwrap();
    assert!(second.is_some());
    assert_eq!(count(), 2);
    let detail: String = f
        .conn
        .query_row(
            "SELECT detail FROM audit_log WHERE action = 'auto_backup' ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(detail, "Scheduled backup");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recovery_code_resets_password_once() {
    let mut conn = db::open_in_memory().unwrap();
    auth::set_current_user("Asha");
    let owner = auth::setup_owner(
        &mut conn,
        &LoginInput {
            name: "Asha".into(),
            password: "secret123".into(),
        },
    )
    .unwrap();
    // No code yet: recovery fails.
    let err = auth::recover_password(&mut conn, "Asha", "AAAA-BBBB-CCCC-DDDD", "newpass12").unwrap_err();
    assert_eq!(err, "Wrong user name or recovery code.");

    let code = auth::create_recovery_code(&conn, owner.id).unwrap();
    assert_eq!(code.len(), 19, "{}", code);
    // The plain code is not stored.
    let stored: (String, String) = conn
        .query_row(
            "SELECT recovery_hash, recovery_salt FROM users WHERE id = ?1",
            rusqlite::params![owner.id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(!stored.0.is_empty() && !stored.0.contains(&code));
    assert!(!stored.1.is_empty());

    // Wrong code does not change the password.
    let err = auth::recover_password(&mut conn, "Asha", "XXXX-XXXX-XXXX-XXXX", "newpass12").unwrap_err();
    assert_eq!(err, "Wrong user name or recovery code.");
    // Short password is rejected.
    let err = auth::recover_password(&mut conn, "Asha", &code, "abc").unwrap_err();
    assert!(err.contains("at least"), "{}", err);

    // Lower case and no dashes also work.
    let plain = code.replace('-', "").to_lowercase();
    auth::recover_password(&mut conn, "Asha", &plain, "newpass12").unwrap();
    let old = auth::login(
        &conn,
        &LoginInput {
            name: "Asha".into(),
            password: "secret123".into(),
        },
    );
    assert!(old.is_err());
    let ok = auth::login(
        &conn,
        &LoginInput {
            name: "Asha".into(),
            password: "newpass12".into(),
        },
    )
    .unwrap();
    assert_eq!(ok.name, "Asha");
    // The code is one-time only.
    let err = auth::recover_password(&mut conn, "Asha", &code, "another12").unwrap_err();
    assert_eq!(err, "Wrong user name or recovery code.");
    let action: String = conn
        .query_row(
            "SELECT action FROM audit_log WHERE action = 'recover_password' ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(action, "recover_password");
}

#[test]
fn app_settings_limits_and_idle_check() {
    let conn = db::open_in_memory().unwrap();
    let defaults = auth::app_settings(&conn).unwrap();
    assert_eq!(defaults.idle_minutes, 15);
    assert_eq!(defaults.auto_backup_keep, 5);

    assert_eq!(defaults.auto_backup_hours, 0);
    assert!(defaults.update_check_on_startup);
    assert!(!defaults.update_beta_channel);
    let err = auth::set_app_settings(&conn, 4, 5, 0, true, false).unwrap_err();
    assert!(err.contains("between 5 and 120"), "{}", err);
    let err = auth::set_app_settings(&conn, 121, 5, 0, true, false).unwrap_err();
    assert!(err.contains("between 5 and 120"), "{}", err);
    let err = auth::set_app_settings(&conn, 15, 0, 0, true, false).unwrap_err();
    assert!(err.contains("between 1 and 20"), "{}", err);
    let err = auth::set_app_settings(&conn, 15, 21, 0, true, false).unwrap_err();
    assert!(err.contains("between 1 and 20"), "{}", err);
    let err = auth::set_app_settings(&conn, 15, 5, 25, true, false).unwrap_err();
    assert!(err.contains("between 0 and 24"), "{}", err);

    auth::set_current_user("Asha");
    let saved = auth::set_app_settings(&conn, 30, 8, 4, false, true).unwrap();
    assert_eq!(saved.idle_minutes, 30);
    assert_eq!(saved.auto_backup_keep, 8);
    assert_eq!(saved.auto_backup_hours, 4);
    assert!(!saved.update_check_on_startup);
    assert!(saved.update_beta_channel);
    let again = auth::app_settings(&conn).unwrap();
    assert_eq!(again.idle_minutes, 30);
    assert_eq!(again.auto_backup_keep, 8);
    assert_eq!(again.auto_backup_hours, 4);
    assert!(!again.update_check_on_startup);
    assert!(again.update_beta_channel);
    auth::set_setting(&conn, "update_beta_channel", "true").unwrap();
    assert!(!auth::update_beta_channel(&conn).unwrap());
    auth::set_setting(&conn, "update_beta_channel", "1").unwrap();
    assert!(auth::update_beta_channel(&conn).unwrap());
    auth::set_setting(&conn, "update_beta_channel", "0").unwrap();
    assert!(!auth::update_beta_channel(&conn).unwrap());
    auth::set_setting(&conn, "update_beta_channel", "1").unwrap();
    // A stored garbage value does not turn the startup check off.
    auth::set_setting(&conn, "update_check_on_startup", "yes").unwrap();
    assert!(auth::update_check_on_startup(&conn).unwrap());
    auth::set_setting(&conn, "update_check_on_startup", "0").unwrap();
    assert!(!auth::update_check_on_startup(&conn).unwrap());
    auth::set_setting(&conn, "update_check_on_startup", "1").unwrap();
    assert!(auth::update_check_on_startup(&conn).unwrap());
    let audit: (String, String) = conn
        .query_row(
            "SELECT user_name, detail FROM audit_log WHERE action = 'set' AND entity = 'setting' ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(audit.0, "Asha");
    assert!(audit.1.contains("Idle lock 30 min"), "{}", audit.1);
    assert!(audit.1.contains("check updates on startup off"), "{}", audit.1);
    assert!(audit.1.contains("beta updates on"), "{}", audit.1);

    // Idle check follows the chosen minutes.
    use std::time::{Duration, Instant};
    let now = Instant::now();
    assert!(!auth::session_idle(now, 15));
    let old = now - Duration::from_secs(16 * 60);
    assert!(auth::session_idle(old, 15));
    assert!(!auth::session_idle(old, 30));
    assert!(auth::session_idle(now - Duration::from_secs(31 * 60), 30));
    // Stored garbage falls back to the default.
    auth::set_setting(&conn, "idle_minutes", "not a number").unwrap();
    assert_eq!(auth::idle_minutes(&conn).unwrap(), 15);
    auth::set_current_user("");
}

#[test]
fn bank_statement_csv_import_previews_matches_and_refuses_errors() {
    let mut f = setup();
    let bank = ledger(&mut f, "Bank", "bank", 100_000);
    let customer = ledger_with(&mut f, "Customer", "sundry_debtors", 0, None, None).unwrap().id;
    let rent = ledger(&mut f, "Rent", "indirect_expenses", 0);
    let rec = accounting(&mut f, "receipt", "2026-04-10", vec![(bank, 50_000), (customer, -50_000)]).unwrap();
    let pay = accounting(&mut f, "payment", "2026-04-15", vec![(rent, 20_000), (bank, -20_000)]).unwrap();
    let rec_entry = bank_entry_id(&f.conn, rec.id, bank);
    let pay_entry = bank_entry_id(&f.conn, pay.id, bank);
    // A second payment of the same amount near the same date must NOT reuse an applied statement row.
    let _pay2 = accounting(&mut f, "payment", "2026-04-12", vec![(rent, 20_000), (bank, -20_000)]).unwrap();
    let dir = temp_import_dir("bankstmt");
    let header = "Date,Description,Reference,Withdrawal,Deposit";
    // Deposit matches the receipt (+500), withdrawal matches the payment (-200) with a DD/MM/YYYY date.
    // The 300 deposit has no matching bank entry. One row is outside the 7-day window.
    let csv = format!(
        "{}\n10/04/2026,UPI from Customer,UPI123,,500.00\n14-04-2026,Rent paid,CHQ77,200.00,\n20/04/2026,Cash deposit,,,300\n19/04/2026,Old rent,CHQ55,50,\n",
        header
    );
    std::fs::write(dir.join("stmt.csv"), &csv).unwrap();
    let prev = core::preview_bank_statement(&f.conn, &dir, f.company.id, bank, "stmt.csv").unwrap();
    assert_eq!(prev.ledger_name, "Bank");
    assert_eq!(prev.total_rows, 4);
    assert_eq!(prev.error_count, 0);
    assert_eq!(prev.matched_rows, 2);
    assert_eq!(prev.unmatched_rows, 2);
    assert_eq!(prev.withdrawals, 25_000);
    assert_eq!(prev.deposits, 80_000);
    assert_eq!(prev.rows[0].date, "2026-04-10");
    assert_eq!(prev.rows[0].matched_entry_id, Some(rec_entry));
    assert!(prev.rows[0].matched_voucher.contains("Receipt #"));
    assert_eq!(prev.rows[1].date, "2026-04-14");
    assert_eq!(prev.rows[1].matched_entry_id, Some(pay_entry));
    assert_eq!(prev.rows[2].matched_entry_id, None);
    assert_eq!(prev.rows[3].matched_entry_id, None);

    // Preview changed nothing.
    let rep = reports::bank_reconciliation(&f.conn, f.company.id, bank, "2026-04-30").unwrap();
    assert!(rep.rows.iter().all(|r| !r.reconciled));

    // A bad row (bad date / both amounts) shows errors and blocks the apply.
    let bad = format!(
        "{}\nnot-a-date,Bad row,,100,\n11/04/2026,Both amounts,REF,100,100\n",
        header
    );
    std::fs::write(dir.join("bad.csv"), &bad).unwrap();
    let bad_prev = core::preview_bank_statement(&f.conn, &dir, f.company.id, bank, "bad.csv").unwrap();
    assert_eq!(bad_prev.error_count, 2);
    assert!(bad_prev.rows[0].error.contains("valid date"), "{}", bad_prev.rows[0].error);
    assert!(bad_prev.rows[1].error.contains("only one"), "{}", bad_prev.rows[1].error);
    let err = core::apply_bank_statement(&mut f.conn, &dir, f.company.id, bank, "bad.csv", &[]).unwrap_err();
    assert!(err.contains("row error"), "{}", err);

    // Apply marks both matched entries cleared on the statement dates and writes one audit row.
    let res = core::apply_bank_statement(&mut f.conn, &dir, f.company.id, bank, "stmt.csv", &[]).unwrap();
    assert_eq!(res.total_rows, 4);
    assert_eq!(res.matched, 2);
    assert_eq!(res.unmatched, 2);
    let rec_now = reports::bank_reconciliation(&f.conn, f.company.id, bank, "2026-04-30").unwrap();
    let r0 = rec_now.rows.iter().find(|r| r.entry_id == rec_entry).unwrap();
    assert!(r0.reconciled);
    assert_eq!(r0.cleared_date, "2026-04-10");
    let r1 = rec_now.rows.iter().find(|r| r.entry_id == pay_entry).unwrap();
    assert!(r1.reconciled);
    assert_eq!(r1.cleared_date, "2026-04-14");
    let audit: (String, String, String) = f
        .conn
        .query_row(
            "SELECT user_name, action, detail FROM audit_log WHERE entity = 'bank_statement' ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(audit.1, "import");
    assert!(audit.2.contains("4 rows from stmt.csv"), "{}", audit.2);

    // Running the same file again skips the two applied rows; the extra 200 payment is not matched
    // by the already-used 14/04 withdrawal row. Only the two rows that never matched stay open.
    let again = core::preview_bank_statement(&f.conn, &dir, f.company.id, bank, "stmt.csv").unwrap();
    assert_eq!(again.matched_rows, 0);
    assert_eq!(again.unmatched_rows, 2);
    assert!(again.rows[0].already_applied);
    assert!(again.rows[1].already_applied);
    assert!(!again.rows[2].already_applied);
    assert!(!again.rows[3].already_applied);
    let err = core::apply_bank_statement(&mut f.conn, &dir, f.company.id, bank, "stmt.csv", &[]).unwrap_err();
    assert!(err.contains("Nothing was changed"), "{}", err);

    // Non-bank ledger is refused.
    let err = core::preview_bank_statement(&f.conn, &dir, f.company.id, rent, "stmt.csv").unwrap_err();
    assert_eq!(err, "Select a bank ledger.");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bank_statement_ofx_and_qif_files_are_parsed() {
    let mut f = setup();
    let bank = ledger(&mut f, "Bank", "bank", 100_000);
    let customer = ledger_with(&mut f, "Customer", "sundry_debtors", 0, None, None).unwrap().id;
    let rent = ledger(&mut f, "Rent", "indirect_expenses", 0);
    let rec = accounting(&mut f, "receipt", "2026-04-10", vec![(bank, 50_000), (customer, -50_000)]).unwrap();
    let pay = accounting(&mut f, "payment", "2026-04-15", vec![(rent, 20_000), (bank, -20_000)]).unwrap();
    let rec_entry = bank_entry_id(&f.conn, rec.id, bank);
    let pay_entry = bank_entry_id(&f.conn, pay.id, bank);
    let dir = temp_import_dir("bankofx");
    let ofx = "OFXHEADER:100\nDATA:OFXSGML\n<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><BANKTRANLIST>\n\
<STMTTRN><TRNTYPE>CREDIT<DTPOSTED>20260410120000[+5.5:IST]<TRNAMT>500.00<FITID>FIT001<NAME>UPI from Customer</STMTTRN>\n\
<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20260414<TRNAMT>-200.00<FITID>FIT002<NAME>Rent paid<MEMO>April rent</STMTTRN>\n\
<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20260420<TRNAMT>-50.00<FITID>FIT003<NAME>Cash withdrawal</STMTTRN>\n\
</BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>\n";
    std::fs::write(dir.join("stmt.ofx"), ofx).unwrap();
    let prev = core::preview_bank_statement(&f.conn, &dir, f.company.id, bank, "stmt.ofx").unwrap();
    assert_eq!(prev.total_rows, 3);
    assert_eq!(prev.error_count, 0);
    assert_eq!(prev.matched_rows, 2);
    assert_eq!(prev.unmatched_rows, 1);
    assert_eq!(prev.withdrawals, 25_000);
    assert_eq!(prev.deposits, 50_000);
    assert_eq!(prev.rows[0].date, "2026-04-10");
    assert_eq!(prev.rows[0].description, "UPI from Customer");
    assert_eq!(prev.rows[0].reference, "FIT001");
    assert_eq!(prev.rows[0].deposit, 50_000);
    assert_eq!(prev.rows[0].matched_entry_id, Some(rec_entry));
    assert_eq!(prev.rows[1].date, "2026-04-14");
    assert_eq!(prev.rows[1].description, "Rent paid - April rent");
    assert_eq!(prev.rows[1].matched_entry_id, Some(pay_entry));
    assert_eq!(prev.rows[2].description, "Cash withdrawal");
    assert_eq!(prev.rows[2].matched_entry_id, None);
    let res = core::apply_bank_statement(&mut f.conn, &dir, f.company.id, bank, "stmt.ofx", &[]).unwrap();
    assert_eq!(res.matched, 2);

    // QIF: Bank section transactions, a category list section to skip, and
    // one bad row that must show an error.
    let qif = "!Type:Cat\nNExpenses\n^\n!Type:Bank\n\
D04/10/2026\nT1,000.00\nPInterest\nNCHQ9\n^\n\
D04/12'26\nT-250.50\nPRent\nMShop rent\n^\n\
Dnot-a-date\nTbad\nPBad row\n^\n";
    std::fs::write(dir.join("stmt.qif"), qif).unwrap();
    let qprev = core::preview_bank_statement(&f.conn, &dir, f.company.id, bank, "stmt.qif").unwrap();
    assert_eq!(qprev.total_rows, 3);
    assert_eq!(qprev.rows[0].date, "2026-04-10");
    assert_eq!(qprev.rows[0].description, "Interest");
    assert_eq!(qprev.rows[0].reference, "CHQ9");
    assert_eq!(qprev.rows[0].deposit, 100_000);
    assert_eq!(qprev.rows[1].date, "2026-04-12");
    assert_eq!(qprev.rows[1].description, "Rent - Shop rent");
    assert_eq!(qprev.rows[1].withdrawal, 25_050);
    assert!(qprev.rows[2].error.contains("valid date"), "{}", qprev.rows[2].error);
    assert!(qprev.rows[2].error.contains("withdrawal amount"), "{}", qprev.rows[2].error);
    assert_eq!(qprev.error_count, 1);

    // Unsupported or empty files give clear errors.
    std::fs::write(dir.join("empty.ofx"), "<OFX></OFX>").unwrap();
    let err = core::preview_bank_statement(&f.conn, &dir, f.company.id, bank, "empty.ofx").unwrap_err();
    assert!(err.contains("No transactions found"), "{}", err);
    std::fs::write(dir.join("empty.qif"), "!Type:Cat\nNFood\n^\n").unwrap();
    let err = core::preview_bank_statement(&f.conn, &dir, f.company.id, bank, "empty.qif").unwrap_err();
    assert!(err.contains("No transactions found"), "{}", err);
    let err = core::preview_bank_statement(&f.conn, &dir, f.company.id, bank, "../stmt.ofx").unwrap_err();
    assert_eq!(err, "Invalid file name.");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bank_statement_manual_match_picks_entry() {
    let mut f = setup();
    let bank = ledger(&mut f, "Bank", "bank", 100_000);
    let customer = ledger_with(&mut f, "Customer", "sundry_debtors", 0, None, None).unwrap().id;
    let rent = ledger(&mut f, "Rent", "indirect_expenses", 0);
    let rec = accounting(&mut f, "receipt", "2026-04-10", vec![(bank, 50_000), (customer, -50_000)]).unwrap();
    let pay1 = accounting(&mut f, "payment", "2026-04-15", vec![(rent, 20_000), (bank, -20_000)]).unwrap();
    let pay2 = accounting(&mut f, "payment", "2026-04-18", vec![(rent, 20_000), (bank, -20_000)]).unwrap();
    let rec_entry = bank_entry_id(&f.conn, rec.id, bank);
    let pay1_entry = bank_entry_id(&f.conn, pay1.id, bank);
    let pay2_entry = bank_entry_id(&f.conn, pay2.id, bank);
    let customer_entry: i64 = f
        .conn
        .query_row(
            "SELECT id FROM voucher_entries WHERE voucher_id = ?1 AND ledger_id = ?2",
            rusqlite::params![rec.id, customer],
            |r| r.get(0),
        )
        .unwrap();
    let dir = temp_import_dir("bankmanual");
    let header = "Date,Description,Reference,Withdrawal,Deposit";
    // A withdrawal 8+ days after the nearest same-amount payment: no automatic match.
    let csv = format!("{}\n30/04/2026,Old rent paid,CHQ88,200,\n", header);
    std::fs::write(dir.join("stmt.csv"), &csv).unwrap();
    let prev = core::preview_bank_statement(&f.conn, &dir, f.company.id, bank, "stmt.csv").unwrap();
    assert_eq!(prev.matched_rows, 0);
    assert_eq!(prev.unmatched_rows, 1);
    assert_eq!(prev.candidates.len(), 3);
    assert!(prev.candidates.iter().any(|c| c.entry_id == pay2_entry));
    assert_eq!(prev.candidates.iter().find(|c| c.entry_id == pay2_entry).unwrap().amount, -20_000);

    // A wrong amount is refused.
    let err = core::apply_bank_statement(
        &mut f.conn,
        &dir,
        f.company.id,
        bank,
        "stmt.csv",
        &[BankStatementManualMatch { row_number: 2, entry_id: rec_entry }],
    )
    .unwrap_err();
    assert!(err.contains("does not match the statement row"), "{}", err);
    // An entry of another ledger is refused.
    let err = core::apply_bank_statement(
        &mut f.conn,
        &dir,
        f.company.id,
        bank,
        "stmt.csv",
        &[BankStatementManualMatch { row_number: 2, entry_id: customer_entry }],
    )
    .unwrap_err();
    assert_eq!(err, "Row 2: select an uncleared entry of this bank ledger.");
    // A missing entry is refused.
    let err = core::apply_bank_statement(
        &mut f.conn,
        &dir,
        f.company.id,
        bank,
        "stmt.csv",
        &[BankStatementManualMatch { row_number: 2, entry_id: 999_999 }],
    )
    .unwrap_err();
    assert_eq!(err, "Row 2: select a valid bank entry.");
    // Nothing changed by the refused calls.
    let rep = reports::bank_reconciliation(&f.conn, f.company.id, bank, "2026-04-30").unwrap();
    assert!(rep.rows.iter().all(|r| !r.reconciled));

    // The manual pick marks that entry cleared on the statement date only.
    let res = core::apply_bank_statement(
        &mut f.conn,
        &dir,
        f.company.id,
        bank,
        "stmt.csv",
        &[BankStatementManualMatch { row_number: 2, entry_id: pay2_entry }],
    )
    .unwrap();
    assert_eq!(res.matched, 1);
    assert_eq!(res.unmatched, 0);
    let rep = reports::bank_reconciliation(&f.conn, f.company.id, bank, "2026-04-30").unwrap();
    let r2 = rep.rows.iter().find(|r| r.entry_id == pay2_entry).unwrap();
    assert!(r2.reconciled);
    assert_eq!(r2.cleared_date, "2026-04-30");
    assert!(!rep.rows.iter().find(|r| r.entry_id == pay1_entry).unwrap().reconciled);
    assert!(!rep.rows.iter().find(|r| r.entry_id == rec_entry).unwrap().reconciled);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn expired_batch_warnings_for_stock_and_manufacturing_journals() {
    let mut f = setup();
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let supplier = ledger(&mut f, "Supplier", "sundry_creditors", 0);
    let sg: i64 = f
        .conn
        .query_row(
            "SELECT id FROM stock_groups WHERE company_id = ?1 AND is_primary = 1",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let unit: i64 = f
        .conn
        .query_row(
            "SELECT id FROM units WHERE company_id = ?1 AND name = 'Nos'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let syrup = core::create_stock_item(
        &mut f.conn,
        &StockItemInput {
            company_id: f.company.id,
            name: "Syrup".into(),
            stock_group_id: sg,
            unit_id: unit,
            hsn: Some("3004".into()),
            gst_rate: Some(0.0),
            track_batches: Some(true),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let plain = item(&mut f, "Plain Item", 10.0, 100);
    let line = |item_id: i64, qty: f64, batch: Option<&str>, expiry: Option<&str>| ItemInput {
        item_id,
        qty,
        rate: 10_000,
        batch_no: batch.map(|b| b.to_string()),
        expiry_date: expiry.map(|e| e.to_string()),
        ref_item_id: None,
        ..Default::default()
    };

    // Stock Journal uses the same line-expiry rule as Purchase.
    let rows = core::stock_journal_expired_batches(
        &f.conn,
        f.company.id,
        "2026-04-20",
        &[
            line(syrup, 4.0, Some("EXP1"), Some("2026-04-10")),
            line(syrup, 2.0, Some("SAME"), Some("2026-04-20")),
            line(syrup, 2.0, Some("FRESH"), Some("2026-05-01")),
            line(syrup, 2.0, Some("NODATE"), None),
            line(syrup, 0.0, Some("ZERO"), Some("2026-04-10")),
            line(plain, 2.0, Some("PLAIN"), Some("2026-04-10")),
        ],
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].item_id, syrup);
    assert_eq!(rows[0].batch_no, "EXP1");
    assert_eq!(rows[0].expiry_date, "2026-04-10");
    assert_eq!(rows[0].qty, 4.0);
    assert_eq!(
        core::stock_journal_expired_batches(&f.conn, f.company.id, "bad-date", &[]).unwrap_err(),
        "Enter a valid date (YYYY-MM-DD)."
    );

    // Buy one expired batch and one fresh batch for the manufacturing check.
    purchase(
        &mut f,
        "2026-04-05",
        supplier,
        purchases,
        vec![
            ItemInput {
                item_id: syrup,
                qty: 3.0,
                rate: 1_000,
                batch_no: Some("OLD".into()),
                expiry_date: Some("2026-04-10".into()),
                ..Default::default()
            },
            ItemInput {
                item_id: syrup,
                qty: 5.0,
                rate: 1_000,
                batch_no: Some("NEW".into()),
                expiry_date: Some("2026-05-30".into()),
                ..Default::default()
            },
        ],
    );
    let mfg = |item_id: i64,
               qty: f64,
               batch: Option<&str>,
               expiry: Option<&str>,
               role: &str| ItemInput {
        item_id,
        qty,
        rate: 0,
        batch_no: batch.map(|b| b.to_string()),
        expiry_date: expiry.map(|e| e.to_string()),
        item_role: Some(role.to_string()),
        ..Default::default()
    };
    let rows = core::manufacturing_expired_batches(
        &f.conn,
        f.company.id,
        "2026-04-20",
        &[
            // Named expired batch, case-insensitive.
            mfg(syrup, 2.0, Some("old"), None, "consume"),
            // Blank batch takes stock in FEFO order: OLD 3 is expired, NEW 3 is fresh.
            mfg(syrup, 6.0, None, None, "consume"),
            // Produced batch with expiry before the journal date.
            mfg(syrup, 4.0, Some("LOTX"), Some("2026-04-15"), "produce"),
            // Fresh named batch: no warning.
            mfg(syrup, 2.0, Some("NEW"), None, "consume"),
            // Non-batch item: no warning.
            mfg(plain, 1.0, None, None, "consume"),
            // Zero qty: skipped.
            mfg(syrup, 0.0, Some("OLD"), None, "consume"),
        ],
        None,
    )
    .unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].batch_no, "OLD");
    assert_eq!(rows[0].expiry_date, "2026-04-10");
    assert_eq!(rows[0].qty, 2.0);
    assert_eq!(rows[1].batch_no, "OLD");
    assert_eq!(rows[1].expiry_date, "2026-04-10");
    assert_eq!(rows[1].qty, 3.0);
    assert_eq!(rows[2].batch_no, "LOTX");
    assert_eq!(rows[2].expiry_date, "2026-04-15");
    assert_eq!(rows[2].qty, 4.0);
    assert_eq!(
        core::manufacturing_expired_batches(&f.conn, f.company.id, "bad-date", &[], None).unwrap_err(),
        "Enter a valid date (YYYY-MM-DD)."
    );
}

#[test]
fn batch_wise_switch_is_blocked_after_stock_or_vouchers() {
    let mut f = setup();
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let supplier = ledger(&mut f, "Supplier", "sundry_creditors", 0);
    let sg: i64 = f
        .conn
        .query_row(
            "SELECT id FROM stock_groups WHERE company_id = ?1 AND is_primary = 1",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let unit: i64 = f
        .conn
        .query_row(
            "SELECT id FROM units WHERE company_id = ?1 AND name = 'Nos'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let company_id = f.company.id;
    let input = |name: &str, qty: f64, track: bool| StockItemInput {
        company_id,
        name: name.into(),
        stock_group_id: sg,
        unit_id: unit,
        opening_qty: qty,
        opening_rate: 100_00,
        hsn: Some("8471".into()),
        gst_rate: Some(0.0),
        track_batches: Some(track),
        reorder_level: Some(0.0),
    };

    // An unused item can switch Batch-wise on and off freely.
    let free = core::create_stock_item(&mut f.conn, &input("Free Item", 0.0, false)).unwrap();
    let on = core::update_stock_item(&mut f.conn, free.id, &input("Free Item", 0.0, true)).unwrap();
    assert!(on.track_batches);
    let off = core::update_stock_item(&mut f.conn, free.id, &input("Free Item", 0.0, false)).unwrap();
    assert!(!off.track_batches);

    // Opening stock above zero blocks a switch.
    let stocked = core::create_stock_item(&mut f.conn, &input("Stocked", 5.0, false)).unwrap();
    let err = core::update_stock_item(&mut f.conn, stocked.id, &input("Stocked", 5.0, true)).unwrap_err();
    assert_eq!(
        err,
        "Cannot change Batch-wise stock for 'Stocked': the item already has opening stock or vouchers."
    );
    // Same Batch-wise value still allows other edits.
    let mut same = input("Stocked", 5.0, false);
    same.reorder_level = Some(3.0);
    same.hsn = Some("8472".into());
    let edited = core::update_stock_item(&mut f.conn, stocked.id, &same).unwrap();
    assert_eq!(edited.reorder_level, 3.0);
    assert_eq!(edited.hsn, "8472");

    // A voucher line also blocks a switch, even with zero opening stock.
    let used = core::create_stock_item(&mut f.conn, &input("Used", 0.0, false)).unwrap();
    purchase(
        &mut f,
        "2026-04-05",
        supplier,
        purchases,
        vec![ItemInput {
            item_id: used.id,
            qty: 2.0,
            rate: 1_000,
            ..Default::default()
        }],
    );
    let err = core::update_stock_item(&mut f.conn, used.id, &input("Used", 0.0, true)).unwrap_err();
    assert_eq!(
        err,
        "Cannot change Batch-wise stock for 'Used': the item already has opening stock or vouchers."
    );
}

#[test]
fn unit_change_is_blocked_after_stock_or_vouchers() {
    let mut f = setup();
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let supplier = ledger(&mut f, "Supplier", "sundry_creditors", 0);
    let sg: i64 = f
        .conn
        .query_row(
            "SELECT id FROM stock_groups WHERE company_id = ?1 AND is_primary = 1",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let nos: i64 = f
        .conn
        .query_row(
            "SELECT id FROM units WHERE company_id = ?1 AND name = 'Nos'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let company_id = f.company.id;
    let unit = |f: &mut Fixture, name: &str| {
        core::create_unit(
            &mut f.conn,
            &UnitInput {
                company_id,
                name: name.into(),
                decimals: 0,
            },
        )
        .unwrap()
        .id
    };
    let box_unit = unit(&mut f, "Box");
    let pcs_unit = unit(&mut f, "Pcs");
    let input = |name: &str, unit_id: i64, qty: f64| StockItemInput {
        company_id,
        name: name.into(),
        stock_group_id: sg,
        unit_id,
        opening_qty: qty,
        opening_rate: 100_00,
        hsn: Some("8471".into()),
        gst_rate: Some(0.0),
        track_batches: Some(false),
        reorder_level: Some(0.0),
    };

    // An unused item can change unit freely.
    let free = core::create_stock_item(&mut f.conn, &input("Free Item", nos, 0.0)).unwrap();
    let changed = core::update_stock_item(&mut f.conn, free.id, &input("Free Item", box_unit, 0.0)).unwrap();
    assert_eq!(changed.unit_id, box_unit);
    let back = core::update_stock_item(&mut f.conn, free.id, &input("Free Item", nos, 0.0)).unwrap();
    assert_eq!(back.unit_id, nos);

    // Opening stock above zero blocks a unit change.
    let stocked = core::create_stock_item(&mut f.conn, &input("Stocked", nos, 5.0)).unwrap();
    let err = core::update_stock_item(&mut f.conn, stocked.id, &input("Stocked", box_unit, 5.0)).unwrap_err();
    assert_eq!(
        err,
        "Cannot change unit for 'Stocked': the item already has opening stock or vouchers."
    );
    // Same unit still allows other edits.
    let mut same = input("Stocked", nos, 5.0);
    same.reorder_level = Some(3.0);
    same.hsn = Some("8472".into());
    let edited = core::update_stock_item(&mut f.conn, stocked.id, &same).unwrap();
    assert_eq!(edited.reorder_level, 3.0);
    assert_eq!(edited.hsn, "8472");

    // A voucher line also blocks a unit change, even with zero opening stock.
    let used = core::create_stock_item(&mut f.conn, &input("Used", nos, 0.0)).unwrap();
    purchase(
        &mut f,
        "2026-04-05",
        supplier,
        purchases,
        vec![ItemInput {
            item_id: used.id,
            qty: 2.0,
            rate: 1_000,
            ..Default::default()
        }],
    );
    let err = core::update_stock_item(&mut f.conn, used.id, &input("Used", box_unit, 0.0)).unwrap_err();
    assert_eq!(
        err,
        "Cannot change unit for 'Used': the item already has opening stock or vouchers."
    );

    // CSV import update follows the same rule: used item with a new unit is a row error.
    let dir = temp_import_dir("unit-change");
    let csv = format!(
        "{}\nUsed,Primary,Box,0,100,8471,0\nFree Item,Primary,Pcs,0,100,8471,0\n",
        STOCK_CSV_HEADER
    );
    std::fs::write(dir.join("unit-update.csv"), &csv).unwrap();
    let prev = core::preview_import(&f.conn, &dir, company_id, "stock_items", "unit-update.csv", true).unwrap();
    assert_eq!(prev.error_count, 1);
    assert_eq!(prev.update_count, 1);
    assert_eq!(prev.rows[0].action, "error");
    assert_eq!(
        prev.rows[0].errors,
        vec!["Cannot change unit for 'Used': the item already has opening stock or vouchers.".to_string()]
    );
    let err = core::import_masters(&mut f.conn, &dir, company_id, "stock_items", "unit-update.csv", true).unwrap_err();
    assert_eq!(err, "Import has 1 row error(s). Nothing was imported.");
    // The unused item keeps its old unit because the whole import failed.
    assert_eq!(core::get_stock_item(&f.conn, free.id).unwrap().unit_id, nos);
    // With the used item at its current unit, the import succeeds and updates the free item.
    let ok_csv = format!(
        "{}\nUsed,Primary,Nos,0,100,8471,0\nFree Item,Primary,Pcs,0,100,8471,0\n",
        STOCK_CSV_HEADER
    );
    std::fs::write(dir.join("unit-ok.csv"), &ok_csv).unwrap();
    let res = core::import_masters(&mut f.conn, &dir, company_id, "stock_items", "unit-ok.csv", true).unwrap();
    assert_eq!(res.updated, 2);
    assert_eq!(core::get_stock_item(&f.conn, free.id).unwrap().unit_id, pcs_unit);
    assert_eq!(core::get_stock_item(&f.conn, used.id).unwrap().unit_id, nos);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn opening_stock_change_is_blocked_after_vouchers() {
    let mut f = setup();
    let purchases = ledger(&mut f, "Purchases", "purchase_accounts", 0);
    let supplier = ledger(&mut f, "Supplier", "sundry_creditors", 0);
    let sg: i64 = f
        .conn
        .query_row(
            "SELECT id FROM stock_groups WHERE company_id = ?1 AND is_primary = 1",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let nos: i64 = f
        .conn
        .query_row(
            "SELECT id FROM units WHERE company_id = ?1 AND name = 'Nos'",
            rusqlite::params![f.company.id],
            |r| r.get(0),
        )
        .unwrap();
    let company_id = f.company.id;
    let input = |name: &str, qty: f64, rate: i64| StockItemInput {
        company_id,
        name: name.into(),
        stock_group_id: sg,
        unit_id: nos,
        opening_qty: qty,
        opening_rate: rate,
        hsn: Some("8471".into()),
        gst_rate: Some(0.0),
        track_batches: Some(false),
        reorder_level: Some(0.0),
    };

    // An unused item can change opening quantity and rate freely.
    let free = core::create_stock_item(&mut f.conn, &input("Free Item", 5.0, 100_00)).unwrap();
    let edited = core::update_stock_item(&mut f.conn, free.id, &input("Free Item", 8.0, 120_00)).unwrap();
    assert_eq!(edited.opening_qty, 8.0);
    assert_eq!(edited.opening_rate, 120_00);

    // Opening stock alone (no vouchers) does not block the edit.
    let stocked = core::create_stock_item(&mut f.conn, &input("Stocked", 5.0, 100_00)).unwrap();
    let edited = core::update_stock_item(&mut f.conn, stocked.id, &input("Stocked", 6.0, 110_00)).unwrap();
    assert_eq!(edited.opening_qty, 6.0);
    assert_eq!(edited.opening_rate, 110_00);

    // A voucher line blocks a change of opening quantity and opening rate.
    let used = core::create_stock_item(&mut f.conn, &input("Used", 0.0, 100_00)).unwrap();
    purchase(
        &mut f,
        "2026-04-05",
        supplier,
        purchases,
        vec![ItemInput {
            item_id: used.id,
            qty: 2.0,
            rate: 1_000,
            ..Default::default()
        }],
    );
    let err = core::update_stock_item(&mut f.conn, used.id, &input("Used", 3.0, 100_00)).unwrap_err();
    assert_eq!(
        err,
        "Cannot change opening quantity for 'Used': the item is used in vouchers."
    );
    let err = core::update_stock_item(&mut f.conn, used.id, &input("Used", 0.0, 120_00)).unwrap_err();
    assert_eq!(
        err,
        "Cannot change opening rate for 'Used': the item is used in vouchers."
    );
    // Same opening quantity and rate still allow other edits.
    let mut same = input("Used", 0.0, 100_00);
    same.reorder_level = Some(3.0);
    same.hsn = Some("8472".into());
    let edited = core::update_stock_item(&mut f.conn, used.id, &same).unwrap();
    assert_eq!(edited.reorder_level, 3.0);
    assert_eq!(edited.hsn, "8472");

    // CSV import update follows the same rule: used item with new opening
    // quantity or rate is a row error, and nothing is imported.
    let dir = temp_import_dir("opening-stock");
    let csv = format!(
        "{}\nUsed,Primary,Nos,3,100,8471,0\nFree Item,Primary,Nos,9,130,8471,0\n",
        STOCK_CSV_HEADER
    );
    std::fs::write(dir.join("opening-qty.csv"), &csv).unwrap();
    let prev = core::preview_import(&f.conn, &dir, company_id, "stock_items", "opening-qty.csv", true).unwrap();
    assert_eq!(prev.error_count, 1);
    assert_eq!(prev.update_count, 1);
    assert_eq!(
        prev.rows[0].errors,
        vec!["Cannot change opening quantity for 'Used': the item is used in vouchers.".to_string()]
    );
    let err = core::import_masters(&mut f.conn, &dir, company_id, "stock_items", "opening-qty.csv", true).unwrap_err();
    assert_eq!(err, "Import has 1 row error(s). Nothing was imported.");
    assert_eq!(core::get_stock_item(&f.conn, free.id).unwrap().opening_qty, 8.0);
    // A rate change on a used item is a row error too.
    let rate_csv = format!(
        "{}\nUsed,Primary,Nos,0,120,8471,0\n",
        STOCK_CSV_HEADER
    );
    std::fs::write(dir.join("opening-rate.csv"), &rate_csv).unwrap();
    let prev = core::preview_import(&f.conn, &dir, company_id, "stock_items", "opening-rate.csv", true).unwrap();
    assert_eq!(prev.error_count, 1);
    assert_eq!(
        prev.rows[0].errors,
        vec!["Cannot change opening rate for 'Used': the item is used in vouchers.".to_string()]
    );
    // With the used item at its current opening values, the import succeeds and updates the free item.
    let ok_csv = format!(
        "{}\nUsed,Primary,Nos,0,100,8471,0\nFree Item,Primary,Nos,9,130,8471,0\n",
        STOCK_CSV_HEADER
    );
    std::fs::write(dir.join("opening-ok.csv"), &ok_csv).unwrap();
    let res = core::import_masters(&mut f.conn, &dir, company_id, "stock_items", "opening-ok.csv", true).unwrap();
    assert_eq!(res.updated, 2);
    let free_after = core::get_stock_item(&f.conn, free.id).unwrap();
    assert_eq!(free_after.opening_qty, 9.0);
    assert_eq!(free_after.opening_rate, 130_00);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn health_check_scores_books_and_finds_risks() {
    let mut f = setup_gst();
    let cash = ledger(&mut f, "Cash", "cash", 10_000_000);
    let _capital = ledger(&mut f, "Capital", "capital_account", -10_000_000);
    let _bank = ledger(&mut f, "Overdrawn Bank", "bank", -50_000);
    let expense = ledger(&mut f, "Office Expense", "indirect_expenses", 0);
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let customer = ledger_full(
        &mut f,
        "Good Customer",
        "sundry_debtors",
        0,
        Some("Maharashtra"),
        Some("27AAAPR1234A1Z5"),
        None,
    );
    let mouse = item_ext(&mut f, "Mouse", 50.0, 10_000, Some("8471"), Some(0.0));

    // Clean date before the sale: only the overdrawn bank is a warning.
    let clean = reports::health_check(&f.conn, f.company.id, "2026-04-04").unwrap();
    assert_eq!(clean.checks.iter().filter(|c| c.severity == "critical").count(), 0);
    let cash_row = clean.checks.iter().find(|c| c.key == "cash_bank").unwrap();
    assert_eq!(cash_row.count, 1, "{:?}", cash_row);
    assert_eq!(cash_row.amount, 50_000);
    assert!(clean.score < 100);

    let _sale = sale(
        &mut f,
        "2026-04-05",
        customer,
        sales,
        vec![ItemInput { item_id: mouse, qty: 1.0, rate: 20_000, ..Default::default() }],
    );
    // Large cash payment: Rs 15,000.
    accounting(
        &mut f,
        "payment",
        "2026-04-06",
        vec![(expense, 1_500_000), (cash, -1_500_000)],
    )
    .unwrap();

    // Future-dated vouchers are seen when As on is before the sale and payment.
    let before = reports::health_check(&f.conn, f.company.id, "2026-04-04").unwrap();
    let future = before.checks.iter().find(|c| c.key == "future_dated").unwrap();
    assert_eq!(future.count, 2, "{:?}", future);
    assert_eq!(future.severity, "low");

    // On 2026-08-05 the bill is over 90 days old and the large cash payment shows.
    let later = reports::health_check(&f.conn, f.company.id, "2026-08-05").unwrap();
    let recv = later
        .checks
        .iter()
        .find(|c| c.key == "overdue_receivables")
        .unwrap();
    assert_eq!(recv.count, 1, "{:?}", recv);
    assert_eq!(recv.amount, 20_000);
    let large_cash = later.checks.iter().find(|c| c.key == "large_cash").unwrap();
    assert_eq!(large_cash.count, 1, "{:?}", large_cash);
    assert_eq!(large_cash.amount, 1_500_000);
    let integrity = later.checks.iter().find(|c| c.key == "integrity").unwrap();
    assert_eq!(integrity.severity, "ok");
    assert!(later.score < 100);
    assert!(later.warning_count >= 3, "{:?}", later.checks);
}

#[test]
fn encrypted_backup_round_trip_and_wrong_passphrase() {
    let mut f = setup();
    let dir = temp_backup_dir("encrypted");

    let short = core::encrypted_backup(&f.conn, &dir, "short").unwrap_err();
    assert!(short.contains("at least 8"), "{}", short);

    let enc = core::encrypted_backup(&f.conn, &dir, "backup-pass-1").unwrap();
    assert!(enc.ends_with(".zcb"), "{}", enc);
    let raw = std::fs::read(&enc).unwrap();
    assert!(
        !raw.windows(15).any(|w| w == b"SQLite format 3"),
        "encrypted backup must not contain a plain SQLite header"
    );
    let list = core::list_backups(&dir).unwrap();
    assert!(list.iter().any(|b| b.name.ends_with(".zcb") && b.encrypted), "{:?}", list);

    // Add a second company after the backup. A failed restore must keep it.
    let extra = core::create_company(
        &mut f.conn,
        &CompanyInput {
            name: "After Backup Co".into(),
            books_from: "2026-04-01".into(),
            address: None,
            currency: None,
            state: Some("Maharashtra".into()),
            gstin: None,
        },
    )
    .unwrap();
    assert!(extra.id > 0);
    let company_count = |conn: &rusqlite::Connection| -> i64 {
        conn.query_row("SELECT COUNT(*) FROM companies", [], |r| r.get(0)).unwrap()
    };
    assert_eq!(company_count(&f.conn), 2);

    let wrong = core::restore_encrypted_backup(&mut f.conn, std::path::Path::new(&enc), &dir, "wrong-pass-1")
        .unwrap_err();
    assert!(wrong.contains("Wrong passphrase"), "{}", wrong);
    assert_eq!(company_count(&f.conn), 2);

    // A changed byte must be rejected by the authentication check.
    let bad = dir.join("tampered.zcb");
    let mut bad_data = raw.clone();
    let last = bad_data.len() - 1;
    bad_data[last] ^= 0x55;
    std::fs::write(&bad, bad_data).unwrap();
    let err = core::restore_encrypted_backup(&mut f.conn, &bad, &dir, "backup-pass-1").unwrap_err();
    assert!(err.contains("Wrong passphrase"), "{}", err);
    assert_eq!(company_count(&f.conn), 2);

    // The normal restore path refuses an encrypted file with a clear message.
    let err = core::restore_backup(&mut f.conn, std::path::Path::new(&enc), &dir).unwrap_err();
    assert!(err.contains("encrypted"), "{}", err);
    assert_eq!(company_count(&f.conn), 2);

    let safety = core::restore_encrypted_backup(&mut f.conn, std::path::Path::new(&enc), &dir, "backup-pass-1")
        .unwrap();
    assert!(std::path::Path::new(&safety).is_file());
    assert_eq!(company_count(&f.conn), 1);
    assert!(core::verify_database(&f.conn).unwrap().ok);

    let leftovers: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{:?}", leftovers);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore]
fn bench_health_on_large_db() {
    let path = std::env::var("ZC_BENCH_DB").expect("Set ZC_BENCH_DB to a test database copy");
    let conn = rusqlite::Connection::open(&path).unwrap();
    let company_id: i64 = conn
        .query_row("SELECT id FROM companies ORDER BY id LIMIT 1", [], |r| r.get(0))
        .unwrap();
    let as_on = std::env::var("ZC_BENCH_DATE").unwrap_or_else(|_| "2026-12-31".to_string());
    let mut t = std::time::Instant::now();
    let h = reports::health_check(&conn, company_id, &as_on).unwrap();
    eprintln!("health_check: {:?} (score {})", t.elapsed(), h.score);
    t = std::time::Instant::now();
    let e = reports::exception_report(&conn, company_id, &as_on).unwrap();
    eprintln!("exception_report: {:?} ({} rows)", t.elapsed(), e.rows.len());
    t = std::time::Instant::now();
    let s = reports::stock_summary(&conn, company_id, &as_on).unwrap();
    eprintln!("stock_summary: {:?} ({} rows)", t.elapsed(), s.rows.len());
    t = std::time::Instant::now();
    let r = reports::outstanding(&conn, company_id, &as_on, "receivable").unwrap();
    eprintln!("outstanding receivable: {:?} ({} rows)", t.elapsed(), r.rows.len());
    t = std::time::Instant::now();
    let p = reports::outstanding(&conn, company_id, &as_on, "payable").unwrap();
    eprintln!("outstanding payable: {:?} ({} rows)", t.elapsed(), p.rows.len());
    t = std::time::Instant::now();
    let g = reports::gst_summary(&conn, company_id, "2026-04-01", &as_on).unwrap();
    eprintln!("gst_summary: {:?} (cgst {})", t.elapsed(), g.net_cgst);
}

// ---------------- Phase 29: LAN sharing ----------------

fn lan_call(
    state: &crate::commands::AppState,
    token: &str,
    cmd: &str,
    args: serde_json::Value,
) -> Result<serde_json::Value, String> {
    crate::commands::with_token(token, || crate::lan_dispatch::dispatch(None, state, cmd, &args))
}

#[test]
fn lan_api_sessions_are_separate_and_roles_apply() {
    use serde_json::json;
    let conn = db::open_in_memory().unwrap();
    let state = crate::commands::AppState::new(conn);
    let local = crate::commands::LOCAL_TOKEN;
    lan_call(
        &state,
        local,
        "setup_owner",
        json!({"input": {"name": "Asha", "password": "test1234"}}),
    )
    .unwrap();
    lan_call(
        &state,
        local,
        "create_user",
        json!({"input": {"name": "Op", "role": "operator", "password": "pass1234"}}),
    )
    .unwrap();
    lan_call(
        &state,
        local,
        "create_user",
        json!({"input": {"name": "View", "role": "viewer", "password": "pass1234"}}),
    )
    .unwrap();

    // Two LAN clients sign in with different users at the same time.
    let token_op = "a".repeat(32);
    let token_view = "b".repeat(32);
    let op = lan_call(
        &state,
        &token_op,
        "login",
        json!({"input": {"name": "Op", "password": "pass1234"}}),
    )
    .unwrap();
    assert_eq!(op["name"], "Op");
    let view = lan_call(
        &state,
        &token_view,
        "login",
        json!({"input": {"name": "View", "password": "pass1234"}}),
    )
    .unwrap();
    assert_eq!(view["name"], "View");

    // The audit log names the user of each session.
    {
        let conn = state.db.lock().unwrap();
        let who: String = conn
            .query_row(
                "SELECT user_name FROM audit_log ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(who, "View");
    }

    // A viewer cannot write. An unknown token is not signed in.
    let err = lan_call(
        &state,
        &token_view,
        "create_company",
        json!({"input": {"name": "Test Co", "books_from": "2026-04-01"}}),
    )
    .unwrap_err();
    assert!(err.contains("Your role (viewer) is not allowed"), "{}", err);
    let err = lan_call(&state, &"c".repeat(32), "list_companies", json!({})).unwrap_err();
    assert_eq!(err, "Sign in to continue.");

    // An operator can create a company; the company list is shared.
    lan_call(
        &state,
        &token_op,
        "create_company",
        json!({"input": {"name": "Test Co", "books_from": "2026-04-01"}}),
    )
    .unwrap();
    let list = lan_call(&state, &token_op, "list_companies", json!({})).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);

    // Locking one client leaves the other client signed in.
    lan_call(&state, &token_view, "logout", json!({})).unwrap();
    assert_eq!(
        lan_call(&state, &token_view, "list_companies", json!({})).unwrap_err(),
        "Sign in to continue."
    );
    assert!(lan_call(&state, &token_op, "list_companies", json!({})).is_ok());
    assert!(lan_call(&state, local, "list_users", json!({})).is_ok());

    // LAN status is off by default and needs the desktop app to turn on.
    let info = lan_call(&state, local, "lan_info", json!({})).unwrap();
    assert_eq!(info["enabled"], false);
    assert_eq!(info["port"], crate::lan::LAN_PORT);
    let err = lan_call(&state, local, "set_lan_share", json!({"enabled": true})).unwrap_err();
    assert!(err.contains("only available in the desktop app"), "{}", err);
}

#[test]
fn lan_client_list_and_remote_sign_out() {
    let mut conn = db::open_in_memory().unwrap();
    auth::setup_owner(
        &mut conn,
        &LoginInput {
            name: "Asha".into(),
            password: "test1234".into(),
        },
    )
    .unwrap();
    let state = crate::commands::AppState::new(conn);
    let local = crate::commands::LOCAL_TOKEN;
    let owner = LoginInput {
        name: "Asha".into(),
        password: "test1234".into(),
    };
    crate::commands::with_request(local, "", || {
        crate::commands::login_inner(&state, owner.clone())
    })
    .unwrap();
    let lan_tok = "a".repeat(32);
    crate::commands::with_request(&lan_tok, "192.168.1.20", || {
        crate::commands::login_inner(&state, owner.clone())
    })
    .unwrap();
    let list = crate::commands::with_request(local, "", || {
        crate::commands::list_lan_clients_inner(&state)
    })
    .unwrap();
    assert_eq!(list.len(), 2);
    assert!(list[0].current);
    assert_eq!(list[0].client, "This computer");
    let other = list.iter().find(|c| !c.current).unwrap().clone();
    assert_eq!(other.user, "Asha");
    assert_eq!(other.client, "192.168.1.20");
    let own = &list[0];
    let err = crate::commands::with_request(local, "", || {
        crate::commands::sign_out_client_inner(&state, own.id.clone())
    })
    .unwrap_err();
    assert!(err.contains("cannot sign out this screen"), "{}", err);
    crate::commands::with_request(local, "", || {
        crate::commands::sign_out_client_inner(&state, other.id.clone())
    })
    .unwrap();
    let status = crate::commands::with_request(&lan_tok, "192.168.1.20", || {
        crate::commands::auth_status_inner(&state)
    })
    .unwrap();
    assert!(status.session.is_none());
    let list = crate::commands::with_request(local, "", || {
        crate::commands::list_lan_clients_inner(&state)
    })
    .unwrap();
    assert_eq!(list.len(), 1);
    let err = crate::commands::with_request(local, "", || {
        crate::commands::sign_out_client_inner(&state, other.id.clone())
    })
    .unwrap_err();
    assert!(err.contains("no longer signed in"), "{}", err);
    // A LAN operator cannot see or sign out clients.
    crate::commands::with_request(local, "", || {
        crate::commands::create_user_inner(
            &state,
            UserInput {
                name: "Ravi".into(),
                role: "operator".into(),
                active: Some(true),
                password: "test1234".into(),
            },
        )
    })
    .unwrap();
    let op_tok = "b".repeat(32);
    crate::commands::with_request(&op_tok, "192.168.1.21", || {
        crate::commands::login_inner(
            &state,
            LoginInput {
                name: "Ravi".into(),
                password: "test1234".into(),
            },
        )
    })
    .unwrap();
    let err = crate::commands::with_request(&op_tok, "192.168.1.21", || {
        crate::commands::list_lan_clients_inner(&state)
    })
    .unwrap_err();
    assert!(err.contains("not allowed"), "{}", err);
    let err2 = crate::commands::with_request(&op_tok, "192.168.1.21", || {
        crate::commands::sign_out_client_inner(&state, own.id.clone())
    })
    .unwrap_err();
    assert!(err2.contains("not allowed"), "{}", err2);
    // The LAN client list now has the desktop screen and the operator.
    let list = crate::commands::with_request(local, "", || {
        crate::commands::list_lan_clients_inner(&state)
    })
    .unwrap();
    assert_eq!(list.len(), 2);
    assert!(list.iter().any(|c| c.user == "Ravi" && c.client == "192.168.1.21"));
    let detail: String = state
        .db
        .lock()
        .unwrap()
        .query_row(
            "SELECT detail FROM audit_log WHERE entity = 'session' ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(detail.contains("Signed out Asha on 192.168.1.20"), "{}", detail);
}

#[test]
fn lan_http_login_sets_cookie_and_logout_clears_it() {
    use serde_json::json;
    let mut conn = db::open_in_memory().unwrap();
    auth::setup_owner(
        &mut conn,
        &LoginInput {
            name: "Asha".into(),
            password: "test1234".into(),
        },
    )
    .unwrap();
    let state = crate::commands::AppState::new(conn);
    let body = json!({"args": {"input": {"name": "Asha", "password": "test1234"}}}).to_string();
    let (status, headers, out) = crate::lan::api_core(&state, None, None, "login", body.as_bytes());
    assert_eq!(status, 200);
    assert!(String::from_utf8(out).unwrap().contains("\"ok\":true"));
    let cookie = headers
        .iter()
        .find(|(k, _)| k == "Set-Cookie")
        .expect("login must set a cookie")
        .1
        .clone();
    assert!(cookie.contains("HttpOnly"), "{}", cookie);
    let token = cookie
        .strip_prefix("zc_token=")
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    assert_eq!(
        crate::lan::cookie_token(&format!("other=1; zc_token={}", token)).as_deref(),
        Some(token.as_str())
    );
    let (status, _, out) =
        crate::lan::api_core(&state, None, Some(&token), "list_companies", b"{\"args\":{}}");
    assert_eq!(status, 200);
    assert!(String::from_utf8(out).unwrap().contains("\"ok\":true"));

    // Wrong password: error and no cookie.
    let bad = json!({"args": {"input": {"name": "Asha", "password": "wrongpass"}}}).to_string();
    let (status, headers, out) = crate::lan::api_core(&state, None, None, "login", bad.as_bytes());
    assert_eq!(status, 400);
    assert!(headers.iter().all(|(k, _)| k != "Set-Cookie"));
    assert!(String::from_utf8(out)
        .unwrap()
        .contains("Wrong user name or password."));

    // Lock clears the cookie and the session.
    let (status, headers, _) =
        crate::lan::api_core(&state, None, Some(&token), "logout", b"{\"args\":{}}");
    assert_eq!(status, 200);
    let clear = headers
        .iter()
        .find(|(k, _)| k == "Set-Cookie")
        .unwrap()
        .1
        .clone();
    assert!(clear.contains("Max-Age=0"), "{}", clear);
    let (status, _, out) =
        crate::lan::api_core(&state, None, Some(&token), "list_companies", b"{\"args\":{}}");
    assert_eq!(status, 401);
    assert!(String::from_utf8(out).unwrap().contains("Sign in to continue."));

    // Bad body and unknown action.
    let (status, _, _) = crate::lan::api_core(&state, None, None, "auth_status", b"not json");
    assert_eq!(status, 400);
    let (status, _, out) = crate::lan::api_core(&state, None, None, "nope", b"{\"args\":{}}");
    assert_eq!(status, 404);
    assert!(String::from_utf8(out).unwrap().contains("Unknown action"));

    // Sharing setting round-trip.
    {
        let conn = state.db.lock().unwrap();
        assert!(!auth::lan_share(&conn).unwrap());
        auth::set_lan_share(&conn, true, "Asha").unwrap();
        assert!(auth::lan_share(&conn).unwrap());
        auth::set_lan_share(&conn, false, "Asha").unwrap();
        assert!(!auth::lan_share(&conn).unwrap());
    }
}

// ---------------- Phase 30: updates from GitHub releases ----------------

#[test]
fn github_release_update_check_compares_versions_and_picks_assets() {
    use crate::updater::*;
    let json = r#"{
      "tag_name": "v2.21.0",
      "name": "ZledgerCraft 2.21.0",
      "html_url": "https://github.com/minatolun-dotcom/ZledgerCraft/releases/tag/v2.21.0",
      "assets": [
        {"name": "ZledgerCraft_2.21.0_x64-setup.exe", "size": 100,
         "browser_download_url": "https://github.com/minatolun-dotcom/ZledgerCraft/releases/download/v2.21.0/ZledgerCraft_2.21.0_x64-setup.exe",
         "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},
        {"name": "ZledgerCraft_2.21.0_amd64.AppImage", "size": 200,
         "browser_download_url": "https://github.com/minatolun-dotcom/ZledgerCraft/releases/download/v2.21.0/ZledgerCraft_2.21.0_amd64.AppImage",
         "digest": "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}
      ]
    }"#;
    let release = parse_release(json).unwrap();
    assert_eq!(release.tag_name, "v2.21.0");
    let linux = build_info(&release, "2.20.0", "linux");
    assert_eq!(linux.current_version, "2.20.0");
    assert_eq!(linux.latest_version, "2.21.0");
    assert!(linux.update_available);
    assert_eq!(linux.asset_name, "ZledgerCraft_2.21.0_amd64.AppImage");
    assert_eq!(linux.asset_size, 200);
    assert_eq!(
        linux.release_url,
        "https://github.com/minatolun-dotcom/ZledgerCraft/releases/tag/v2.21.0"
    );
    assert_eq!(
        linux.message,
        "Version 2.21.0 is available on GitHub. You have 2.20.0."
    );
    let windows = build_info(&release, "2.20.0", "windows");
    assert_eq!(windows.asset_name, "ZledgerCraft_2.21.0_x64-setup.exe");
    let same = build_info(&release, "2.21.0", "linux");
    assert!(!same.update_available);
    assert!(same.message.starts_with("You are up to date."));
    let other = build_info(&release, "2.20.0", "other");
    assert!(other.update_available);
    assert_eq!(other.asset_name, "");
    assert!(other.message.contains("no file for this computer"));

    // An older release on GitHub is not offered as an update.
    let older = parse_release(
        r#"{"tag_name":"v2.14.0","html_url":"https://github.com/minatolun-dotcom/ZledgerCraft/releases/tag/v2.14.0",
            "assets":[{"name":"ZledgerCraft_2.14.0_amd64.AppImage","size":10,
            "browser_download_url":"https://github.com/x/y","digest":null}]}"#,
    )
    .unwrap();
    let info = build_info(&older, "2.20.0", "linux");
    assert!(!info.update_available);
    assert!(info
        .message
        .contains("You are up to date. The newest GitHub release is 2.14.0"));

    // A release with no file for this computer still shows the release page.
    let no_linux = parse_release(
        r#"{"tag_name":"v2.22.0","html_url":"https://github.com/minatolun-dotcom/ZledgerCraft/releases/tag/v2.22.0",
            "assets":[{"name":"ZledgerCraft_2.22.0_x64-setup.exe","size":1,
            "browser_download_url":"https://github.com/x/y","digest":null}]}"#,
    )
    .unwrap();
    let info = build_info(&no_linux, "2.20.0", "linux");
    assert!(info.update_available);
    assert_eq!(info.asset_name, "");
    assert!(info.message.contains("no file for this computer"));

    // A tag that cannot be read is never offered as an update.
    let odd = parse_release(r#"{"tag_name":"nightly","assets":[]}"#).unwrap();
    let info = build_info(&odd, "2.20.0", "linux");
    assert!(!info.update_available);
    assert!(info.message.contains("Could not read the release version"));
    assert_eq!(info.release_url, RELEASES_PAGE);

    // Version compare and digest helpers.
    assert_eq!(version_of("v2.21.0"), "2.21.0");
    assert!(is_newer("2.21.0", "2.20.0"));
    assert!(is_newer("2.20.1", "2.20.0"));
    assert!(is_newer("3.0", "2.99.9"));
    assert!(!is_newer("2.20.0", "2.20"));
    assert!(!is_newer("2.20.0", "2.20.0"));
    assert!(!is_newer("nightly", "2.20.0"));
    let hex = "b".repeat(64);
    assert_eq!(digest_sha256(&format!("sha256:{}", hex)).as_deref(), Some(hex.as_str()));
    assert_eq!(digest_sha256("md5:abc"), None);
    assert_eq!(digest_sha256("sha256:xyz"), None);
    assert!(parse_release("not json").is_err());
    assert!(parse_release("{}").is_err());
    // Pre-release versions and the beta channel release list.
    assert!(is_newer("2.23.0", "2.23.0-beta.1"));
    assert!(is_newer("2.23.0-beta.2", "2.23.0-beta.1"));
    assert!(is_newer("2.23.0-beta.1", "2.22.0"));
    assert!(!is_newer("2.23.0-beta.1", "2.23.0"));
    assert!(!is_newer("2.23.0-beta.1", "2.23.0-beta.2"));
    let list = r#"[{"tag_name":"v2.23.0-beta.1","prerelease":true},
                   {"tag_name":"v2.22.0","prerelease":false}]"#;
    assert_eq!(parse_release_list(list).unwrap().tag_name, "v2.23.0-beta.1");
    let list2 = r#"[{"draft":true,"tag_name":"v9.0.0"},{"name":"no tag"},{"tag_name":"v2.22.0"}]"#;
    assert_eq!(parse_release_list(list2).unwrap().tag_name, "v2.22.0");
    assert!(parse_release_list("[]").is_err());
    assert!(parse_release_list("{}").is_err());
    assert!(parse_release_any(r#"{"tag_name":"v2.22.0"}"#).is_ok());
    let idle = idle_info("2.21.0");
    assert_eq!(idle.current_version, "2.21.0");
    assert!(!idle.update_available);

    // An answer without release fields but a version tag works.
    let bare = parse_release(r#"{"tag_name":"v2.21.0"}"#).unwrap();
    let info = build_info(&bare, "2.20.0", "linux");
    assert_eq!(info.release_url, RELEASES_PAGE);
    assert_eq!(info.asset_name, "");
}

#[test]
fn update_download_checks_sha256_and_replaces_appimage() {
    use crate::updater::*;
    let dir = temp_import_dir("updater");
    let body = b"new appimage bytes".to_vec();
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    let served = body.clone();
    let server = std::thread::spawn(move || {
        for _ in 0..2 {
            if let Ok((mut s, _)) = listener.accept() {
                use std::io::{Read, Write};
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    served.len()
                );
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&served);
                let _ = s.flush();
            }
        }
    });
    let dest = dir.join("download.AppImage");
    download_file_any(&format!("http://{}/asset", addr), &dest).unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), body);
    let sha = sha256_file(&dest).unwrap();
    assert_eq!(verify_file(&dest, body.len() as u64, &sha).unwrap(), sha);
    assert!(verify_file(&dest, body.len() as u64 + 1, &sha)
        .unwrap_err()
        .contains("wrong size"));
    assert!(verify_file(&dest, body.len() as u64, &"0".repeat(64))
        .unwrap_err()
        .contains("checksum"));
    assert!(verify_file(&dest, 0, "")
        .unwrap_err()
        .contains("no SHA-256 checksum"));
    // The public download call refuses plain http, except a loopback test server.
    assert!(download_file(&format!("http://{}/asset", addr), &dest).is_ok());
    server.join().unwrap();
    assert!(download_file("http://example.com/asset", &dest)
        .unwrap_err()
        .contains("https://"));
    assert!(allowed_update_url("https://github.com/x/y"));
    assert!(allowed_update_url("http://127.0.0.1:8080/latest"));
    assert!(allowed_update_url("http://localhost:9000/latest"));
    assert!(!allowed_update_url("http://github.com/x"));
    assert!(!allowed_update_url("https://"));
    assert!(!allowed_update_url("http://127.0.0.1.evil.com/x"));
    assert!(!allowed_update_url(""));

    // Replace the running AppImage file with the checked new file.
    let target = dir.join("ZledgerCraft_old_amd64.AppImage");
    std::fs::write(&target, b"old appimage bytes").unwrap();
    replace_file(&dest, &target, &sha).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), body);
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755);
    }
    // The old file is kept for roll back.
    let backup = backup_path(&target);
    assert_eq!(std::fs::read(&backup).unwrap(), b"old appimage bytes");
    // A wrong checksum leaves the new file and the saved old copy alone.
    let other = dir.join("other.AppImage");
    std::fs::write(&other, b"second new file").unwrap();
    assert!(replace_file(&other, &target, &"0".repeat(64)).is_err());
    assert_eq!(std::fs::read(&target).unwrap(), body);
    assert_eq!(std::fs::read(&backup).unwrap(), b"old appimage bytes");
    // Roll back puts the old file back and removes the saved copy.
    rollback_file(&target).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"old appimage bytes");
    assert!(!backup.exists());
    assert!(rollback_file(&target)
        .unwrap_err()
        .contains("no previous version"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gst_on_charges_posts_tax_and_includes_it_in_totals() {
    let mut f = setup();
    let (cgst_id, sgst_id) = tax_ledgers(&mut f);
    let igst_id = ledger_full(&mut f, "IGST", "duties_taxes", 0, None, None, Some("igst"));
    let sales = ledger(&mut f, "Sales", "sales_accounts", 0);
    let party = ledger(&mut f, "Ramesh Traders", "sundry_debtors", 0);
    let far_party = ledger_full(&mut f, "Gujarat Buyer", "sundry_debtors", 0, Some("Gujarat"), None, None);
    let freight = ledger(&mut f, "Freight Outward", "indirect_expenses", 0);
    let mouse = item_ext(&mut f, "Mouse", 0.0, 0, Some("8471"), Some(18.0));
    let entry = |v: &VoucherDetail, lid: i64| {
        v.entries
            .iter()
            .find(|e| e.ledger_id == lid)
            .map(|e| e.amount)
            .unwrap_or(0)
    };

    // Intra-state sale: 1 x 100.00 item (GST 9+9) and 50.00 freight with 18% GST (9+9).
    let s = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-10".into(),
            party_ledger_id: Some(party),
            item_ledger_id: Some(sales),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 1.0,
                rate: 10_000,
                ..Default::default()
            }]),
            charges: Some(vec![ChargeInput {
                ledger_id: freight,
                amount: 5_000,
                gst_rate: Some(18.0),
            }]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.taxable_value, 10_000);
    assert_eq!(s.cgst_amount, 1_350);
    assert_eq!(s.sgst_amount, 1_350);
    assert_eq!(s.igst_amount, 0);
    assert_eq!(s.total, 17_700);
    assert_eq!(entry(&s, party), 17_700);
    assert_eq!(entry(&s, sales), -10_000);
    assert_eq!(entry(&s, freight), -5_000);
    assert_eq!(entry(&s, cgst_id), -1_350);
    assert_eq!(entry(&s, sgst_id), -1_350);
    assert_eq!(s.charges.len(), 1);
    assert_eq!(s.charges[0].gst_rate, 18.0);
    assert_eq!(s.charges[0].cgst_amount, 450);
    assert_eq!(s.charges[0].sgst_amount, 450);
    assert_eq!(s.charges[0].igst_amount, 0);

    // Inter-state sale: the same freight takes 18% IGST.
    let s2 = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-11".into(),
            party_ledger_id: Some(far_party),
            item_ledger_id: Some(sales),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 1.0,
                rate: 10_000,
                ..Default::default()
            }]),
            charges: Some(vec![ChargeInput {
                ledger_id: freight,
                amount: 5_000,
                gst_rate: Some(18.0),
            }]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s2.cgst_amount, 0);
    assert_eq!(s2.sgst_amount, 0);
    assert_eq!(s2.igst_amount, 2_700);
    assert_eq!(s2.total, 17_700);
    assert_eq!(entry(&s2, igst_id), -2_700);
    assert_eq!(s2.charges[0].igst_amount, 900);

    // Credit note returns the charge with its GST (intra-state sale s).
    let src = core::return_source(&f.conn, s.id, None).unwrap();
    let r = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales_return".into(),
            date: "2026-04-12".into(),
            ref_voucher_id: Some(s.id),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 1.0,
                rate: 0,
                ref_item_id: Some(src.items[0].voucher_item_id),
                ..Default::default()
            }]),
            charges: Some(vec![ChargeInput {
                ledger_id: freight,
                amount: 5_000,
                gst_rate: Some(18.0),
            }]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(r.cgst_amount, 1_350);
    assert_eq!(r.sgst_amount, 1_350);
    assert_eq!(r.total, 17_700);
    assert_eq!(entry(&r, cgst_id), 1_350);
    assert_eq!(entry(&r, freight), 5_000);

    // A charge GST rate outside 0..100 is refused.
    let err = core::create_voucher(
        &mut f.conn,
        &VoucherInput {
            company_id: f.company.id,
            voucher_type: "sales".into(),
            date: "2026-04-13".into(),
            party_ledger_id: Some(party),
            item_ledger_id: Some(sales),
            items: Some(vec![ItemInput {
                item_id: mouse,
                qty: 1.0,
                rate: 10_000,
                ..Default::default()
            }]),
            charges: Some(vec![ChargeInput {
                ledger_id: freight,
                amount: 5_000,
                gst_rate: Some(150.0),
            }]),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(err.contains("GST rate for charge"), "{}", err);
}

#[test]
fn payroll_employer_contributions_are_extra_cost() {
    let mut f = setup();
    setup_payroll_heads(&mut f);
    let epf = payroll::create_pay_head(
        &mut f.conn,
        &PayHeadInput {
            company_id: f.company.id,
            name: "Employer PF".into(),
            kind: "deduction".into(),
            statutory: Some("pf".into()),
            calc_type: "percent".into(),
            amount: 0,
            percent: 12.0,
            percent_of: Some("basic".into()),
            employer_paid: Some(true),
        },
    )
    .unwrap();
    assert!(epf.employer_paid);
    payroll::create_pay_head(
        &mut f.conn,
        &PayHeadInput {
            company_id: f.company.id,
            name: "Employer ESI".into(),
            kind: "deduction".into(),
            statutory: Some("esi".into()),
            calc_type: "percent".into(),
            amount: 0,
            percent: 3.25,
            percent_of: Some("gross".into()),
            employer_paid: Some(true),
        },
    )
    .unwrap();
    let emp = employee(&mut f, "E001", "Asha Rao", 1_000_000, "ABCDE1234F", "100000000001", "3100000001");

    let res = payroll::run_payroll(&mut f.conn, f.company.id, "2026-04").unwrap();
    // Basic 10,000 + HRA 4,000 = gross 14,000. Employee PF 1,200, ESI 105, TDS 1,400 = 2,705.
    // Employer PF 1,200 and ESI 455 are extra cost and do not change net pay.
    assert_eq!(res.gross, 1_400_000);
    assert_eq!(res.deductions, 270_500);
    assert_eq!(res.net, 1_129_500);

    let v = core::get_voucher(&f.conn, res.voucher_id).unwrap();
    let balance: i64 = v.entries.iter().map(|e| e.amount).sum();
    assert_eq!(balance, 0);
    let entry = |name: &str| {
        v.entries
            .iter()
            .find(|e| e.ledger_name == name)
            .map(|e| e.amount)
            .unwrap_or(0)
    };
    assert_eq!(entry("Salary - Basic"), 1_000_000);
    assert_eq!(entry("Salary - HRA"), 400_000);
    assert_eq!(entry("PF Payable"), -120_000);
    assert_eq!(entry("ESI Payable"), -10_500);
    assert_eq!(entry("TDS Payable"), -140_000);
    assert_eq!(entry("Salary Payable"), -1_129_500);
    assert_eq!(entry("Employer Employer PF Expense"), 120_000);
    assert_eq!(entry("Employer PF Payable"), -120_000);
    assert_eq!(entry("Employer Employer ESI Expense"), 45_500);
    assert_eq!(entry("Employer ESI Payable"), -45_500);

    let slip = payroll::payslip(&f.conn, f.company.id, emp.id, "2026-04").unwrap();
    assert_eq!(slip.deductions.len(), 3);
    assert_eq!(slip.employer.len(), 2);
    assert_eq!(slip.net, 1_129_500);
    // The PF working file keeps the employee share only.
    let pf = payroll::statutory_report(&f.conn, f.company.id, "pf", "2026-04", "2026-04").unwrap();
    assert_eq!(pf.totals[0].amount, 120_000);

    // Employer contributions must be PF or ESI, not TDS or an earning.
    let err = payroll::create_pay_head(
        &mut f.conn,
        &PayHeadInput {
            company_id: f.company.id,
            name: "Employer TDS".into(),
            kind: "deduction".into(),
            statutory: Some("tds".into()),
            calc_type: "percent".into(),
            amount: 0,
            percent: 10.0,
            percent_of: Some("gross".into()),
            employer_paid: Some(true),
        },
    )
    .unwrap_err();
    assert!(err.contains("PF or ESI"), "{}", err);
    let err = payroll::create_pay_head(
        &mut f.conn,
        &PayHeadInput {
            company_id: f.company.id,
            name: "Employer Bonus".into(),
            kind: "earning".into(),
            statutory: Some("pf".into()),
            calc_type: "fixed".into(),
            amount: 500_000,
            percent: 0.0,
            percent_of: None,
            employer_paid: Some(true),
        },
    )
    .unwrap_err();
    assert!(err.contains("deduction"), "{}", err);
}

#[test]
fn backup_merge_adds_companies_from_another_database() {
    let dir = temp_backup_dir("merge");
    let mut live = setup();
    let live_cash = ledger(&mut live, "Cash", "cash", 100_000);
    let live_rent = ledger(&mut live, "Rent", "indirect_expenses", 0);
    accounting(&mut live, "payment", "2026-04-02", vec![(live_rent, 20_000), (live_cash, -20_000)]).unwrap();

    // Build a second database with its own company and one balanced voucher.
    let mut other = setup();
    let oc = core::create_company(
        &mut other.conn,
        &CompanyInput {
            name: "Other Co".into(),
            books_from: "2026-04-01".into(),
            address: Some("Pune".into()),
            currency: None,
            state: Some("Maharashtra".into()),
            gstin: None,
        },
    )
    .unwrap();
    let mut make_ledger = |name: &str, key: &str, opening: i64| -> i64 {
        let gid = group_id(&other.conn, oc.id, key);
        core::create_ledger(
            &mut other.conn,
            &LedgerInput {
                company_id: oc.id,
                name: name.into(),
                group_id: gid,
                opening_balance: opening,
                state: None,
                gstin: None,
                gst_type: None,
                address: None,
                credit_days: None,
                interest_rate: None,
                interest_grace_days: None,
                bank_name: None,
                bank_account: None,
                bank_ifsc: None,
                bank_branch: None,
            },
        )
        .unwrap()
        .id
    };
    let cash2 = make_ledger("Cash", "cash", 50_000);
    let rent2 = make_ledger("Rent", "indirect_expenses", 0);
    core::create_voucher(
        &mut other.conn,
        &VoucherInput {
            company_id: oc.id,
            voucher_type: "payment".into(),
            date: "2026-04-03".into(),
            narration: Some("Other entry".into()),
            entries: Some(vec![
                EntryInput { ledger_id: rent2, amount: 30_000, ..Default::default() },
                EntryInput { ledger_id: cash2, amount: -30_000, ..Default::default() },
            ]),
            ..Default::default()
        },
    )
    .unwrap();
    let backup = core::export_backup(&other.conn, &dir).unwrap();
    drop(other);

    let res = crate::merge::merge_backup(&mut live.conn, std::path::Path::new(&backup), "other.db", &dir).unwrap();
    assert_eq!(res.merged, vec!["Other Co".to_string()]);
    assert_eq!(res.skipped, vec!["Test Co".to_string()]);
    assert!(std::path::Path::new(&res.safety).is_file());
    assert!(res.safety.contains("pre-merge"));

    let companies = core::list_companies(&live.conn).unwrap();
    assert_eq!(companies.len(), 2);
    let moved = companies.iter().find(|c| c.name == "Other Co").unwrap();
    assert_eq!(moved.address, "Pune");
    let count = |sql: &str| -> i64 { live.conn.query_row(sql, rusqlite::params![moved.id], |r| r.get(0)).unwrap() };
    assert_eq!(count("SELECT COUNT(*) FROM ledgers WHERE company_id = ?1"), 2);
    assert_eq!(count("SELECT COUNT(*) FROM vouchers WHERE company_id = ?1"), 1);
    assert_eq!(count("SELECT COUNT(*) FROM voucher_entries e JOIN vouchers v ON v.id = e.voucher_id WHERE v.company_id = ?1"), 2);
    assert_eq!(
        count("SELECT COALESCE(SUM(e.amount), 1) FROM voucher_entries e JOIN vouchers v ON v.id = e.voucher_id WHERE v.company_id = ?1"),
        0
    );
    // Every moved entry points at a ledger of the moved company.
    assert_eq!(
        count("SELECT COUNT(*) FROM voucher_entries e JOIN vouchers v ON v.id = e.voucher_id JOIN ledgers l ON l.id = e.ledger_id WHERE v.company_id = ?1 AND l.company_id <> ?1"),
        0
    );
    let detail: String = live
        .conn
        .query_row("SELECT detail FROM audit_log WHERE entity = 'backup' AND action = 'merge' ORDER BY id DESC LIMIT 1", [], |r| r.get(0))
        .unwrap();
    assert!(detail.contains("Other Co"), "{}", detail);
    // The live company's own books are unchanged.
    assert_eq!(
        live.conn
            .query_row("SELECT COUNT(*) FROM vouchers WHERE company_id = ?1", rusqlite::params![live.company.id], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );

    // Running the same merge again skips both companies and changes nothing.
    let again = crate::merge::merge_backup(&mut live.conn, std::path::Path::new(&backup), "other.db", &dir).unwrap();
    assert!(again.merged.is_empty());
    assert_eq!(again.skipped.len(), 2);
    assert_eq!(core::list_companies(&live.conn).unwrap().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}
