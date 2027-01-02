use serde::{Deserialize, Serialize};

/// Result of merging companies from another backup file.
#[derive(Debug, Clone, Serialize)]
pub struct MergeResult {
    pub merged: Vec<String>,
    pub skipped: Vec<String>,
    pub safety: String,
}

/// One signed-in screen or LAN browser client.
#[derive(Debug, Clone, Serialize)]
pub struct LanClient {
    pub id: String,
    pub user: String,
    pub role: String,
    pub client: String,
    pub last_active_secs: u64,
    pub current: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Company {
    pub id: i64,
    pub name: String,
    pub books_from: String,
    pub fy_end: String,
    pub address: String,
    pub currency: String,
    pub state: String,
    pub gstin: String,
    pub created_at: String,
    pub lock_date: String,
    pub cost_centres_enabled: bool,
    pub year_closed_until: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CompanyInput {
    pub name: String,
    pub books_from: String,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub gstin: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub id: i64,
    pub company_id: i64,
    pub name: String,
    pub primary_id: Option<i64>,
    pub primary_name: Option<String>,
    pub nature: String,
    pub is_primary: bool,
    pub system_key: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GroupInput {
    pub company_id: i64,
    pub name: String,
    pub primary_id: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Ledger {
    pub id: i64,
    pub company_id: i64,
    pub name: String,
    pub group_id: i64,
    pub group_name: String,
    pub group_key: Option<String>,
    pub nature: String,
    pub opening_balance: i64,
    pub is_cash: bool,
    pub is_bank: bool,
    pub gstin: String,
    pub state: String,
    pub gst_type: Option<String>,
    pub address: String,
    pub credit_days: i64,
    pub bank_name: String,
    pub bank_account: String,
    pub bank_ifsc: String,
    pub bank_branch: String,
    pub interest_rate: i64,
    pub interest_grace_days: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LedgerInput {
    pub company_id: i64,
    pub name: String,
    pub group_id: i64,
    pub opening_balance: i64,
    #[serde(default)]
    pub gstin: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub gst_type: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub credit_days: Option<i64>,
    #[serde(default)]
    pub bank_name: Option<String>,
    #[serde(default)]
    pub bank_account: Option<String>,
    #[serde(default)]
    pub bank_ifsc: Option<String>,
    #[serde(default)]
    pub bank_branch: Option<String>,
    #[serde(default)]
    pub interest_rate: Option<i64>,
    #[serde(default)]
    pub interest_grace_days: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StockGroup {
    pub id: i64,
    pub company_id: i64,
    pub name: String,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StockGroupInput {
    pub company_id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Unit {
    pub id: i64,
    pub company_id: i64,
    pub name: String,
    pub decimals: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UnitInput {
    pub company_id: i64,
    pub name: String,
    pub decimals: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StockItem {
    pub id: i64,
    pub company_id: i64,
    pub name: String,
    pub stock_group_id: i64,
    pub stock_group_name: String,
    pub unit_id: i64,
    pub unit_name: String,
    pub unit_decimals: i64,
    pub opening_qty: f64,
    pub opening_rate: i64,
    pub opening_value: i64,
    pub hsn: String,
    pub gst_rate: f64,
    pub track_batches: bool,
    pub reorder_level: f64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct StockItemInput {
    pub company_id: i64,
    pub name: String,
    pub stock_group_id: i64,
    pub unit_id: i64,
    pub opening_qty: f64,
    pub opening_rate: i64,
    #[serde(default)]
    pub hsn: Option<String>,
    #[serde(default)]
    pub gst_rate: Option<f64>,
    #[serde(default)]
    pub track_batches: Option<bool>,
    #[serde(default)]
    pub reorder_level: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Godown {
    pub id: i64,
    pub company_id: i64,
    pub name: String,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GodownInput {
    pub company_id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct EntryInput {
    pub ledger_id: i64,
    /// Signed paise: positive = debit, negative = credit.
    pub amount: i64,
    #[serde(default)]
    pub cost_centre_id: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ItemInput {
    pub item_id: i64,
    pub qty: f64,
    /// Paise per unit.
    pub rate: i64,
    /// Original invoice line for credit/debit notes.
    #[serde(default)]
    pub ref_item_id: Option<i64>,
    /// Line discount as a percent (0 < p <= 100). Use percent or amount, not both.
    #[serde(default)]
    pub discount_percent: Option<f64>,
    /// Line discount in paise. Use percent or amount, not both.
    #[serde(default)]
    pub discount_amount: Option<i64>,
    #[serde(default)]
    pub batch_no: Option<String>,
    #[serde(default)]
    pub expiry_date: Option<String>,
    #[serde(default)]
    pub godown_id: Option<i64>,
    /// Stock journal destination godown.
    #[serde(default)]
    pub to_godown_id: Option<i64>,
    /// Stock journal destination item. None or same as item_id = same item move.
    #[serde(default)]
    pub to_item_id: Option<i64>,
    /// Stock journal destination batch (batch-wise destination item only).
    #[serde(default)]
    pub to_batch_no: Option<String>,
    /// Stock journal destination expiry date (batch-wise destination item only).
    #[serde(default)]
    pub to_expiry_date: Option<String>,
    /// Manufacturing journal role: "produce" or "consume".
    #[serde(default)]
    pub item_role: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChargeInput {
    pub ledger_id: i64,
    pub amount: i64,
    /// GST percent on this charge. 0 or missing means no GST.
    #[serde(default)]
    pub gst_rate: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BillAllocationInput {
    /// Sales or purchase invoice settled by this payment/receipt.
    pub bill_voucher_id: i64,
    /// Positive paise.
    pub amount: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct VoucherInput {
    pub company_id: i64,
    pub voucher_type: String,
    pub date: String,
    #[serde(default)]
    pub narration: Option<String>,
    #[serde(default)]
    pub party_ledger_id: Option<i64>,
    #[serde(default)]
    pub item_ledger_id: Option<i64>,
    /// Original sales/purchase voucher for a credit/debit note.
    #[serde(default)]
    pub ref_voucher_id: Option<i64>,
    #[serde(default)]
    pub bill_allocations: Option<Vec<BillAllocationInput>>,
    #[serde(default)]
    pub instrument_type: Option<String>,
    #[serde(default)]
    pub instrument_no: Option<String>,
    #[serde(default)]
    pub instrument_date: Option<String>,
    /// Manual voucher number on create. None = auto number.
    #[serde(default)]
    pub voucher_no: Option<i64>,
    #[serde(default)]
    pub entries: Option<Vec<EntryInput>>,
    #[serde(default)]
    pub items: Option<Vec<ItemInput>>,
    #[serde(default)]
    pub charges: Option<Vec<ChargeInput>>,
    /// Cost centre applied to all generated entries (invoices and returns).
    #[serde(default)]
    pub cost_centre_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoucherEntryView {
    pub ledger_id: i64,
    pub ledger_name: String,
    pub group_name: String,
    pub amount: i64,
    pub cost_centre_id: Option<i64>,
    pub cost_centre_name: Option<String>,
    pub cost_centre_category: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoucherItemView {
    pub id: i64,
    pub item_id: i64,
    pub item_name: String,
    pub unit_name: String,
    pub unit_decimals: i64,
    pub qty: f64,
    pub rate: i64,
    pub amount: i64,
    pub hsn: String,
    pub gst_rate: f64,
    pub cgst_amount: i64,
    pub sgst_amount: i64,
    pub igst_amount: i64,
    pub ref_item_id: Option<i64>,
    pub gross_amount: i64,
    pub discount_amount: i64,
    pub batch_no: String,
    pub expiry_date: String,
    pub godown_id: Option<i64>,
    pub godown_name: String,
    pub to_godown_id: Option<i64>,
    pub to_godown_name: String,
    pub item_role: String,
    pub to_item_id: Option<i64>,
    pub to_batch_no: String,
    pub to_expiry_date: String,
    pub to_item_name: String,
    pub ref_voucher_id: Option<i64>,
    pub ref_voucher_no: Option<i64>,
    pub ref_voucher_type: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoucherChargeView {
    pub ledger_id: i64,
    pub ledger_name: String,
    pub amount: i64,
    pub gst_rate: f64,
    pub cgst_amount: i64,
    pub sgst_amount: i64,
    pub igst_amount: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BillAllocationView {
    pub bill_voucher_id: i64,
    pub ledger_id: i64,
    pub bill_voucher_type: String,
    pub bill_voucher_no: i64,
    pub bill_date: String,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpenBill {
    pub bill_voucher_id: i64,
    pub bill_voucher_type: String,
    pub bill_voucher_no: i64,
    pub bill_date: String,
    pub total: i64,
    pub returns: i64,
    pub allocated: i64,
    pub outstanding: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoucherDetail {
    pub id: i64,
    pub company_id: i64,
    pub voucher_type: String,
    pub voucher_no: i64,
    pub voucher_prefix: String,
    pub date: String,
    pub narration: String,
    pub due_date: String,
    pub instrument_type: String,
    pub instrument_no: String,
    pub instrument_date: String,
    pub party_ledger_id: Option<i64>,
    pub item_ledger_id: Option<i64>,
    pub ref_voucher_id: Option<i64>,
    pub ref_voucher_no: Option<i64>,
    pub ref_voucher_type: Option<String>,
    pub party_name: Option<String>,
    pub party_gstin: Option<String>,
    pub party_state: Option<String>,
    pub item_ledger_name: Option<String>,
    pub total: i64,
    pub taxable_value: i64,
    pub cgst_amount: i64,
    pub sgst_amount: i64,
    pub igst_amount: i64,
    pub is_interstate: bool,
    pub entries: Vec<VoucherEntryView>,
    pub items: Vec<VoucherItemView>,
    pub charges: Vec<VoucherChargeView>,
    pub bill_allocations: Vec<BillAllocationView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuditRow {
    pub id: i64,
    pub ts: String,
    pub user_name: String,
    pub action: String,
    pub entity: String,
    pub entity_id: Option<i64>,
    pub detail: String,
}

// ---------- Phase 9: users, session and updates ----------

#[derive(Debug, Clone, Serialize)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub role: String,
    pub active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UserInput {
    pub name: String,
    pub role: String,
    pub password: String,
    #[serde(default)]
    pub active: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateUserInput {
    pub name: String,
    pub role: String,
    pub active: bool,
    #[serde(default)]
    pub password: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoginInput {
    pub name: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionUser {
    pub id: i64,
    pub name: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuthStatus {
    pub needs_setup: bool,
    pub session: Option<SessionUser>,
    pub idle_minutes: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppSettings {
    pub idle_minutes: i64,
    pub auto_backup_keep: i64,
    pub auto_backup_hours: i64,
    pub update_check_on_startup: bool,
    pub update_beta_channel: bool,
}

/// State of the local network (LAN) sharing server.
#[derive(Debug, Clone, Serialize)]
pub struct LanInfo {
    pub enabled: bool,
    pub port: u16,
    pub urls: Vec<String>,
    pub error: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub release_name: String,
    pub asset_name: String,
    pub asset_size: u64,
    pub message: String,
    pub rollback_available: bool,
}

/// Result of downloading and installing a GitHub release update.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateInstallResult {
    pub version: String,
    pub installed: bool,
    pub needs_restart: bool,
    pub path: String,
    pub sha256: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompanyOverview {
    pub ledgers: i64,
    pub stock_items: i64,
    pub vouchers: i64,
    pub fy_start: String,
    pub fy_end: String,
    pub books_from: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BackupInfo {
    pub name: String,
    pub size_bytes: i64,
    /// File modification time in milliseconds since the Unix epoch.
    pub modified: i64,
    pub encrypted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DbHealth {
    pub ok: bool,
    pub detail: String,
    pub companies: i64,
    pub vouchers: i64,
}

// ---------- Reports ----------

#[derive(Debug, Clone, Serialize)]
pub struct TrialBalanceRow {
    pub group_name: String,
    pub ledger_name: String,
    pub debit: i64,
    pub credit: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrialBalance {
    pub as_on: String,
    pub rows: Vec<TrialBalanceRow>,
    pub total_debit: i64,
    pub total_credit: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReportLine {
    pub label: String,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PLSide {
    pub debit: Vec<ReportLine>,
    pub credit: Vec<ReportLine>,
    pub debit_total: i64,
    pub credit_total: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfitAndLoss {
    pub from: String,
    pub to: String,
    pub trading: PLSide,
    pub pnl: PLSide,
    pub gross_profit: i64,
    pub net_profit: i64,
    pub opening_stock: i64,
    pub closing_stock: i64,
    pub sales: i64,
    pub purchases: i64,
    pub direct_incomes: i64,
    pub direct_expenses: i64,
    pub indirect_incomes: i64,
    pub indirect_expenses: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BSGroup {
    pub group_name: String,
    pub lines: Vec<ReportLine>,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BalanceSheet {
    pub as_on: String,
    pub assets: Vec<BSGroup>,
    pub liabilities: Vec<BSGroup>,
    pub total_assets: i64,
    pub total_liabilities: i64,
    pub net_profit: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StockSummaryRow {
    pub item_id: i64,
    pub name: String,
    pub group_name: String,
    pub unit_name: String,
    pub unit_decimals: i64,
    pub opening_qty: f64,
    pub opening_value: i64,
    pub in_qty: f64,
    pub in_value: i64,
    pub out_qty: f64,
    pub out_value: i64,
    pub closing_qty: f64,
    pub closing_value: i64,
    pub closing_rate: i64,
    pub negative: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StockSummary {
    pub as_on: String,
    pub rows: Vec<StockSummaryRow>,
    pub total_opening_value: i64,
    pub total_in_value: i64,
    pub total_out_value: i64,
    pub total_closing_value: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LedgerReportRow {
    pub date: String,
    pub voucher_type: String,
    pub voucher_no: i64,
    pub voucher_id: i64,
    pub particulars: String,
    pub narration: String,
    pub amount: i64,
    pub balance: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LedgerReport {
    pub ledger_id: i64,
    pub ledger_name: String,
    pub group_name: String,
    pub from: String,
    pub to: String,
    pub opening_balance: i64,
    pub closing_balance: i64,
    pub rows: Vec<LedgerReportRow>,
}

// ---------- GST ----------

#[derive(Debug, Clone, Copy, Serialize)]
pub struct GstBracket {
    pub invoices: i64,
    pub taxable: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub igst: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GstRateRow {
    pub gst_rate: f64,
    pub taxable: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub igst: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GstSummary {
    pub from: String,
    pub to: String,
    pub outward: GstBracket,
    pub inward: GstBracket,
    pub outward_returns: GstBracket,
    pub inward_returns: GstBracket,
    pub outward_rates: Vec<GstRateRow>,
    pub inward_rates: Vec<GstRateRow>,
    /// Positive = tax payable; negative = input credit carried forward.
    pub net_cgst: i64,
    pub net_sgst: i64,
    pub net_igst: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GstRegisterRow {
    pub voucher_id: i64,
    pub voucher_type: String,
    pub voucher_no: i64,
    pub date: String,
    pub party_name: String,
    pub party_gstin: String,
    pub place_of_supply: String,
    pub interstate: bool,
    pub taxable: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub igst: i64,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GstRegister {
    pub kind: String,
    pub from: String,
    pub to: String,
    pub rows: Vec<GstRegisterRow>,
    pub total_taxable: i64,
    pub total_cgst: i64,
    pub total_sgst: i64,
    pub total_igst: i64,
    pub total_invoice: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct HsnRow {
    pub hsn: String,
    pub gst_rate: f64,
    pub unit: String,
    pub qty: f64,
    pub taxable: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub igst: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct HsnSummary {
    pub kind: String,
    pub from: String,
    pub to: String,
    pub rows: Vec<HsnRow>,
    pub total_taxable: i64,
    pub total_cgst: i64,
    pub total_sgst: i64,
    pub total_igst: i64,
}

// ---------- Returns ----------

#[derive(Debug, Clone, Serialize)]
pub struct InvoiceOption {
    pub id: i64,
    pub voucher_no: i64,
    pub date: String,
    pub party_name: String,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReturnableItem {
    pub voucher_item_id: i64,
    pub item_id: i64,
    pub item_name: String,
    pub unit_name: String,
    pub unit_decimals: i64,
    pub hsn: String,
    pub gst_rate: f64,
    pub rate: i64,
    pub amount: i64,
    pub sold_qty: f64,
    pub returned_qty: f64,
    pub returnable_qty: f64,
    pub discount_amount: i64,
    pub batch_no: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutstandingRow {
    pub party_ledger_id: i64,
    pub party_name: String,
    pub bill_voucher_id: i64,
    pub bill_voucher_type: String,
    pub bill_voucher_no: i64,
    pub bill_date: String,
    pub due_date: String,
    pub total: i64,
    pub returns: i64,
    pub allocated: i64,
    pub outstanding: i64,
    pub days: i64,
    pub bucket: String,
    pub overdue_days: i64,
    pub interest_rate: i64,
    pub interest: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutstandingReport {
    pub kind: String,
    pub as_on: String,
    pub rows: Vec<OutstandingRow>,
    pub total: i64,
    pub total_interest: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReturnSource {
    pub voucher_id: i64,
    pub voucher_type: String,
    pub voucher_no: i64,
    pub date: String,
    pub party_ledger_id: i64,
    pub party_name: String,
    pub item_ledger_id: i64,
    pub item_ledger_name: String,
    pub is_interstate: bool,
    pub items: Vec<ReturnableItem>,
}

// ---------- Party statement and outstanding summary ----------

#[derive(Debug, Clone, Serialize)]
pub struct PartyStatementRow {
    pub date: String,
    pub voucher_type: String,
    pub voucher_no: i64,
    pub voucher_id: i64,
    pub particulars: String,
    pub amount: i64,
    pub balance: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PartyStatement {
    pub ledger_id: i64,
    pub ledger_name: String,
    pub group_name: String,
    pub address: String,
    pub gstin: String,
    pub state: String,
    pub from: String,
    pub to: String,
    pub opening_balance: i64,
    pub closing_balance: i64,
    pub rows: Vec<PartyStatementRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutstandingSummaryRow {
    pub party_ledger_id: i64,
    pub party_name: String,
    pub bills: i64,
    pub total_outstanding: i64,
    pub overdue_amount: i64,
    pub interest: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutstandingSummary {
    pub kind: String,
    pub as_on: String,
    pub rows: Vec<OutstandingSummaryRow>,
    pub total_outstanding: i64,
    pub total_overdue: i64,
    pub total_interest: i64,
}

// ---------- Interest posting ----------

#[derive(Debug, Clone, Serialize)]
pub struct ExpiredBatchRow {
    pub item_id: i64,
    pub item_name: String,
    pub batch_no: String,
    pub expiry_date: String,
    pub qty: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct InterestPostingRow {
    pub party_ledger_id: i64,
    pub party_name: String,
    pub interest: i64,
    /// "posted" or "already_posted".
    pub status: String,
    pub voucher_id: Option<i64>,
    pub voucher_no: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InterestPostingResult {
    pub kind: String,
    pub as_on: String,
    pub rows: Vec<InterestPostingRow>,
    pub total_interest: i64,
    pub posted_total: i64,
    pub posted_count: i64,
    pub skipped_count: i64,
    pub interest_ledger_name: String,
}

// ---------- Voucher numbering ----------

#[derive(Debug, Clone, Serialize)]
pub struct VoucherPrefix {
    pub voucher_type: String,
    pub title: String,
    pub prefix: String,
}

// ---------- CSV import ----------

#[derive(Debug, Clone, Serialize)]
pub struct ImportFileList {
    pub dir: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportRow {
    pub row_number: i64,
    pub values: Vec<String>,
    /// "create", "update" or "error".
    pub action: String,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportPreview {
    pub kind: String,
    pub file_name: String,
    pub header: Vec<String>,
    pub rows: Vec<ImportRow>,
    pub valid_count: i64,
    pub error_count: i64,
    pub create_count: i64,
    pub update_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportResult {
    pub kind: String,
    pub file_name: String,
    pub imported: i64,
    pub created: i64,
    pub updated: i64,
}

// ---------- Bank statement import ----------

#[derive(Debug, Clone, Serialize)]
pub struct BankStatementRow {
    pub row_number: i64,
    pub date: String,
    pub description: String,
    pub reference: String,
    pub withdrawal: i64,
    pub deposit: i64,
    pub error: String,
    pub already_applied: bool,
    pub matched_entry_id: Option<i64>,
    pub matched_voucher: String,
    pub matched_amount: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BankStatementCandidate {
    pub entry_id: i64,
    pub voucher_type: String,
    pub voucher_no: i64,
    pub date: String,
    /// Signed paise: positive = debit, negative = credit.
    pub amount: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BankStatementManualMatch {
    pub row_number: i64,
    pub entry_id: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BankStatementPreview {
    pub file_name: String,
    pub ledger_id: i64,
    pub ledger_name: String,
    pub rows: Vec<BankStatementRow>,
    pub total_rows: i64,
    pub error_count: i64,
    pub matched_rows: i64,
    pub unmatched_rows: i64,
    pub withdrawals: i64,
    pub deposits: i64,
    /// Uncleared entries of this bank ledger that a row can be matched to by hand.
    pub candidates: Vec<BankStatementCandidate>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BankStatementResult {
    pub file_name: String,
    pub total_rows: i64,
    pub matched: i64,
    pub unmatched: i64,
}

// ---------- Batches, godowns and reorder ----------

#[derive(Debug, Clone, Serialize)]
pub struct BatchSummaryRow {
    pub item_id: i64,
    pub item_name: String,
    pub unit_name: String,
    pub unit_decimals: i64,
    pub batch_no: String,
    pub expiry_date: String,
    pub opening_qty: f64,
    pub in_qty: f64,
    pub out_qty: f64,
    pub closing_qty: f64,
    pub closing_rate: i64,
    pub closing_value: i64,
    pub expired: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchSummary {
    pub as_on: String,
    pub rows: Vec<BatchSummaryRow>,
    pub total_closing_value: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StockReorderRow {
    pub item_id: i64,
    pub name: String,
    pub group_name: String,
    pub unit_name: String,
    pub unit_decimals: i64,
    pub closing_qty: f64,
    pub reorder_level: f64,
    pub shortage: f64,
    pub closing_value: i64,
    pub negative: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StockReorder {
    pub as_on: String,
    pub rows: Vec<StockReorderRow>,
}

// ---------- Bank reconciliation ----------

#[derive(Debug, Clone, Serialize)]
pub struct BankReconRow {
    pub entry_id: i64,
    pub voucher_id: i64,
    pub voucher_type: String,
    pub voucher_no: i64,
    pub date: String,
    pub particulars: String,
    pub narration: String,
    /// Signed paise: positive = debit, negative = credit.
    pub amount: i64,
    pub reconciled: bool,
    pub cleared_date: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BankReconReport {
    pub ledger_id: i64,
    pub ledger_name: String,
    pub as_on: String,
    pub opening_balance: i64,
    pub book_balance: i64,
    pub cleared_balance: i64,
    pub uncleared_total: i64,
    pub rows: Vec<BankReconRow>,
}


// ---------- Phase 6: orders, manufacturing and cost centres ----------

#[derive(Debug, Clone, Serialize)]
pub struct CostCategory {
    pub id: i64,
    pub company_id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CostCategoryInput {
    pub company_id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostCentre {
    pub id: i64,
    pub company_id: i64,
    pub name: String,
    pub category_id: Option<i64>,
    pub category_name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CostCentreInput {
    pub company_id: i64,
    pub name: String,
    #[serde(default)]
    pub category_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BomLine {
    pub component_item_id: i64,
    pub component_name: String,
    pub unit_name: String,
    pub unit_decimals: i64,
    pub qty: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BomView {
    pub parent_item_id: i64,
    pub parent_name: String,
    pub unit_name: String,
    pub unit_decimals: i64,
    pub lines: Vec<BomLine>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BomLineInput {
    pub component_item_id: i64,
    pub qty: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BomSaveInput {
    pub company_id: i64,
    pub parent_item_id: i64,
    pub lines: Vec<BomLineInput>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderOptionItem {
    pub voucher_item_id: i64,
    pub item_id: i64,
    pub item_name: String,
    pub unit_name: String,
    pub unit_decimals: i64,
    pub ordered_qty: f64,
    pub done_qty: f64,
    pub pending_qty: f64,
    pub rate: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderOption {
    pub voucher_id: i64,
    pub voucher_no: i64,
    pub voucher_prefix: String,
    pub date: String,
    pub party_ledger_id: i64,
    pub party_name: String,
    pub items: Vec<OrderOptionItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderBookRow {
    pub voucher_id: i64,
    pub voucher_no: i64,
    pub voucher_prefix: String,
    pub date: String,
    pub party_name: String,
    pub item_id: i64,
    pub item_name: String,
    pub unit_name: String,
    pub unit_decimals: i64,
    pub ordered_qty: f64,
    pub done_qty: f64,
    pub invoiced_qty: f64,
    pub pending_qty: f64,
    pub rate: i64,
    pub amount: i64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderBook {
    pub from: String,
    pub to: String,
    pub kind: String,
    pub rows: Vec<OrderBookRow>,
    pub total_order_value: i64,
    pub total_pending_value: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostCentreSummaryRow {
    pub cost_centre_id: i64,
    pub cost_centre_name: String,
    pub category_name: String,
    pub debit: i64,
    pub credit: i64,
    pub net: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostCentreSummary {
    pub from: String,
    pub to: String,
    pub rows: Vec<CostCentreSummaryRow>,
    pub total_debit: i64,
    pub total_credit: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostCentreAllocationRow {
    pub date: String,
    pub voucher_id: i64,
    pub voucher_type: String,
    pub voucher_no: i64,
    pub voucher_prefix: String,
    pub ledger_name: String,
    pub group_name: String,
    pub cost_centre_name: String,
    pub category_name: String,
    pub debit: i64,
    pub credit: i64,
    pub narration: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostCentreAllocation {
    pub from: String,
    pub to: String,
    pub rows: Vec<CostCentreAllocationRow>,
    pub total_debit: i64,
    pub total_credit: i64,
}


// ---------- Phase 7: year-end close and GST filing preparation ----------

#[derive(Debug, Clone, Serialize)]
pub struct FinancialYear {
    pub from: String,
    pub to: String,
    pub closed: bool,
    pub current: bool,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct YearCloseRow {
    pub id: i64,
    pub fy_start: String,
    pub fy_end: String,
    pub next_books_from: String,
    pub closed_at: String,
    pub backup_path: String,
    pub ledger_count: i64,
    pub stock_item_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CloseYearResult {
    pub company: Company,
    pub backup_path: String,
    pub fy_start: String,
    pub fy_end: String,
    pub next_books_from: String,
    pub ledger_count: i64,
    pub stock_item_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gstr1Item {
    pub hsn: String,
    pub item_name: String,
    pub qty: f64,
    pub unit: String,
    pub rate: i64,
    pub gst_rate: f64,
    pub taxable_value: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub igst: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gstr1Invoice {
    pub voucher_id: i64,
    pub voucher_type: String,
    pub invoice_no: String,
    pub invoice_date: String,
    pub party_gstin: String,
    pub party_name: String,
    pub place_of_supply: String,
    pub taxable_value: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub igst: i64,
    pub total: i64,
    pub items: Vec<Gstr1Item>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gstr1B2cRow {
    pub place_of_supply: String,
    pub gst_rate: f64,
    pub taxable_value: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub igst: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gstr1NoteRow {
    pub voucher_id: i64,
    pub note_type: String,
    pub note_no: String,
    pub note_date: String,
    pub party_gstin: String,
    pub party_name: String,
    pub original_invoice_no: String,
    pub place_of_supply: String,
    pub taxable_value: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub igst: i64,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gstr1HsnRow {
    pub hsn: String,
    pub unit: String,
    pub qty: f64,
    pub gst_rate: f64,
    pub taxable_value: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub igst: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gstr1Report {
    pub company_name: String,
    pub gstin: String,
    pub from: String,
    pub to: String,
    pub b2b: Vec<Gstr1Invoice>,
    pub b2c: Vec<Gstr1B2cRow>,
    pub credit_notes: Vec<Gstr1NoteRow>,
    pub debit_notes: Vec<Gstr1NoteRow>,
    pub hsn: Vec<Gstr1HsnRow>,
    pub gross_taxable: i64,
    pub gross_cgst: i64,
    pub gross_sgst: i64,
    pub gross_igst: i64,
    pub returns_taxable: i64,
    pub returns_cgst: i64,
    pub returns_sgst: i64,
    pub returns_igst: i64,
    pub net_taxable: i64,
    pub net_cgst: i64,
    pub net_sgst: i64,
    pub net_igst: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gstr3bSummary {
    pub from: String,
    pub to: String,
    pub outward_taxable: i64,
    pub outward_cgst: i64,
    pub outward_sgst: i64,
    pub outward_igst: i64,
    pub inward_taxable: i64,
    pub inward_cgst: i64,
    pub inward_sgst: i64,
    pub inward_igst: i64,
    pub net_cgst: i64,
    pub net_sgst: i64,
    pub net_igst: i64,
    pub net_payable: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EInvoiceFile {
    pub kind: String,
    pub valid: bool,
    pub errors: Vec<String>,
    pub json: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExceptionRow {
    pub kind: String,
    pub date: String,
    pub voucher_id: Option<i64>,
    pub voucher_type: String,
    pub voucher_no: i64,
    pub party_name: String,
    pub item_name: String,
    pub detail: String,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExceptionReport {
    pub as_on: String,
    pub rows: Vec<ExceptionRow>,
    pub negative_stock_count: i64,
    pub missing_gstin_count: i64,
    pub missing_hsn_count: i64,
    pub tax_mismatch_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthCheckRow {
    pub key: String,
    pub title: String,
    /// "critical", "high", "medium", "low", or "ok".
    pub severity: String,
    pub count: i64,
    pub amount: i64,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthCheckReport {
    pub as_on: String,
    pub score: i64,
    pub critical_count: i64,
    pub warning_count: i64,
    pub checks: Vec<HealthCheckRow>,
}

// ---------------- Phase 8: Payroll ----------------

#[derive(Debug, Clone, Serialize)]
pub struct PayHead {
    pub id: i64,
    pub company_id: i64,
    pub name: String,
    pub kind: String,
    pub statutory: String,
    pub calc_type: String,
    pub amount: i64,
    pub percent: f64,
    pub percent_of: String,
    pub ledger_id: Option<i64>,
    /// True for employer contributions (PF/ESI): expense and liability, not
    /// deducted from the employee's pay.
    pub employer_paid: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PayHeadInput {
    pub company_id: i64,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub statutory: Option<String>,
    pub calc_type: String,
    #[serde(default)]
    pub amount: i64,
    #[serde(default)]
    pub percent: f64,
    #[serde(default)]
    pub percent_of: Option<String>,
    #[serde(default)]
    pub employer_paid: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Employee {
    pub id: i64,
    pub company_id: i64,
    pub code: String,
    pub name: String,
    pub department: String,
    pub designation: String,
    pub doj: String,
    pub basic_pay: i64,
    pub pan: String,
    pub uan: String,
    pub esi_no: String,
    pub bank_name: String,
    pub bank_account: String,
    pub bank_ifsc: String,
    pub active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EmployeeInput {
    pub company_id: i64,
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub department: Option<String>,
    #[serde(default)]
    pub designation: Option<String>,
    #[serde(default)]
    pub doj: Option<String>,
    pub basic_pay: i64,
    #[serde(default)]
    pub pan: Option<String>,
    #[serde(default)]
    pub uan: Option<String>,
    #[serde(default)]
    pub esi_no: Option<String>,
    #[serde(default)]
    pub bank_name: Option<String>,
    #[serde(default)]
    pub bank_account: Option<String>,
    #[serde(default)]
    pub bank_ifsc: Option<String>,
    #[serde(default)]
    pub active: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AttendanceRow {
    pub employee_id: i64,
    pub code: String,
    pub name: String,
    pub paid_days: f64,
    pub leave_days: f64,
    pub days_in_month: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AttendanceSaveRow {
    pub employee_id: i64,
    pub paid_days: f64,
    pub leave_days: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AttendanceSaveInput {
    pub company_id: i64,
    pub month: String,
    pub rows: Vec<AttendanceSaveRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PayrollLineView {
    pub employee_id: i64,
    pub code: String,
    pub name: String,
    pub paid_days: f64,
    pub leave_days: f64,
    pub basic_pay: i64,
    pub gross_earnings: i64,
    pub total_deductions: i64,
    pub net_pay: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PayrollMonthView {
    pub month: String,
    pub posted: bool,
    pub voucher_id: Option<i64>,
    pub voucher_no: Option<i64>,
    pub date: String,
    pub lines: Vec<PayrollLineView>,
    pub total_gross: i64,
    pub total_deductions: i64,
    pub total_net: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PayrollRunResult {
    pub month: String,
    pub voucher_id: i64,
    pub voucher_no: i64,
    pub date: String,
    pub employee_count: i64,
    pub gross: i64,
    pub deductions: i64,
    pub net: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PayslipItem {
    pub name: String,
    pub kind: String,
    pub statutory: String,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Payslip {
    pub company_name: String,
    pub company_address: String,
    pub month: String,
    pub employee_id: i64,
    pub code: String,
    pub name: String,
    pub department: String,
    pub designation: String,
    pub doj: String,
    pub pan: String,
    pub uan: String,
    pub esi_no: String,
    pub bank_name: String,
    pub bank_account: String,
    pub bank_ifsc: String,
    pub paid_days: f64,
    pub leave_days: f64,
    pub days_in_month: i64,
    pub earnings: Vec<PayslipItem>,
    pub deductions: Vec<PayslipItem>,
    /// Employer PF/ESI contributions for this month. Not part of net pay.
    pub employer: Vec<PayslipItem>,
    pub gross: i64,
    pub total_deductions: i64,
    pub net: i64,
    pub ytd_gross: i64,
    pub ytd_deductions: i64,
    pub ytd_net: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SalaryRegisterRow {
    pub month: String,
    pub employee_code: String,
    pub employee_name: String,
    pub paid_days: f64,
    pub leave_days: f64,
    pub gross: i64,
    pub deductions: i64,
    pub net: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SalaryRegister {
    pub from_month: String,
    pub to_month: String,
    pub rows: Vec<SalaryRegisterRow>,
    pub total_gross: i64,
    pub total_deductions: i64,
    pub total_net: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PayHeadBreakupRow {
    pub pay_head_id: i64,
    pub name: String,
    pub kind: String,
    pub statutory: String,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PayHeadBreakup {
    pub month: String,
    pub rows: Vec<PayHeadBreakupRow>,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmployeeLedgerRow {
    pub month: String,
    pub paid_days: f64,
    pub leave_days: f64,
    pub gross: i64,
    pub deductions: i64,
    pub net: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmployeeLedger {
    pub employee_id: i64,
    pub code: String,
    pub name: String,
    pub rows: Vec<EmployeeLedgerRow>,
    pub total_gross: i64,
    pub total_deductions: i64,
    pub total_net: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatutoryRow {
    pub month: String,
    pub employee_code: String,
    pub employee_name: String,
    pub pan: String,
    pub uan: String,
    pub esi_no: String,
    pub paid_days: f64,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatutoryMonthTotal {
    pub month: String,
    pub employee_count: i64,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatutoryReport {
    pub kind: String,
    pub rows: Vec<StatutoryRow>,
    pub totals: Vec<StatutoryMonthTotal>,
}
