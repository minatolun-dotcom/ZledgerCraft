import { invoke } from "@tauri-apps/api/core";

export { errMsg } from "./format";

export type VoucherType =
  | "payment"
  | "receipt"
  | "contra"
  | "journal"
  | "sales"
  | "purchase"
  | "sales_return"
  | "purchase_return"
  | "stock_journal"
  | "sales_order"
  | "purchase_order"
  | "delivery_note"
  | "receipt_note"
  | "manufacturing_journal"
  | "payroll";

export interface Company {
  id: number;
  name: string;
  books_from: string;
  fy_end: string;
  address: string;
  currency: string;
  state: string;
  gstin: string;
  created_at: string;
  lock_date: string;
  cost_centres_enabled: boolean;
  year_closed_until: string;
}

export interface Group {
  id: number;
  company_id: number;
  name: string;
  primary_id: number | null;
  primary_name: string | null;
  nature: string;
  is_primary: boolean;
  system_key: string | null;
}

export interface Ledger {
  id: number;
  company_id: number;
  name: string;
  group_id: number;
  group_name: string;
  group_key: string | null;
  nature: string;
  opening_balance: number;
  is_cash: boolean;
  is_bank: boolean;
  gstin: string;
  state: string;
  gst_type: string | null;
  address: string;
  credit_days: number;
  bank_name: string;
  bank_account: string;
  bank_ifsc: string;
  bank_branch: string;
  interest_rate: number;
  interest_grace_days: number;
}

export interface StockGroup {
  id: number;
  company_id: number;
  name: string;
  is_primary: boolean;
}

export interface Unit {
  id: number;
  company_id: number;
  name: string;
  decimals: number;
}

export interface StockItem {
  id: number;
  company_id: number;
  name: string;
  stock_group_id: number;
  stock_group_name: string;
  unit_id: number;
  unit_name: string;
  unit_decimals: number;
  opening_qty: number;
  opening_rate: number;
  opening_value: number;
  hsn: string;
  gst_rate: number;
  track_batches: boolean;
  reorder_level: number;
}

export interface Godown {
  id: number;
  company_id: number;
  name: string;
  is_primary: boolean;
}

export interface VoucherEntryView {
  ledger_id: number;
  ledger_name: string;
  group_name: string;
  amount: number;
  cost_centre_id: number | null;
  cost_centre_name: string;
  cost_centre_category: string;
}

export interface VoucherItemView {
  id: number;
  item_id: number;
  item_name: string;
  unit_name: string;
  unit_decimals: number;
  qty: number;
  rate: number;
  amount: number;
  hsn: string;
  gst_rate: number;
  cgst_amount: number;
  sgst_amount: number;
  igst_amount: number;
  ref_item_id: number | null;
  gross_amount: number;
  discount_amount: number;
  batch_no: string;
  expiry_date: string;
  godown_id: number | null;
  godown_name: string;
  to_godown_id: number | null;
  to_godown_name: string;
  item_role: string;
  to_item_id: number | null;
  to_item_name: string;
  to_batch_no: string;
  to_expiry_date: string;
  ref_voucher_id: number | null;
  ref_voucher_no: number | null;
  ref_voucher_type: string | null;
}

export interface VoucherChargeView {
  ledger_id: number;
  ledger_name: string;
  amount: number;
  gst_rate: number;
  cgst_amount: number;
  sgst_amount: number;
  igst_amount: number;
}

/** Result of merging companies from another backup file. */
export interface MergeResult {
  merged: string[];
  skipped: string[];
  safety: string;
}

export interface BillAllocationInput {
  bill_voucher_id: number;
  amount: number;
}

export interface BillAllocationView {
  bill_voucher_id: number;
  ledger_id: number;
  bill_voucher_type: VoucherType;
  bill_voucher_no: number;
  bill_date: string;
  amount: number;
}

export interface OpenBill {
  bill_voucher_id: number;
  bill_voucher_type: VoucherType;
  bill_voucher_no: number;
  bill_date: string;
  total: number;
  returns: number;
  allocated: number;
  outstanding: number;
}

export interface VoucherDetail {
  id: number;
  company_id: number;
  voucher_type: VoucherType;
  voucher_no: number;
  voucher_prefix: string;
  date: string;
  narration: string;
  due_date: string;
  instrument_type: string;
  instrument_no: string;
  instrument_date: string;
  party_ledger_id: number | null;
  item_ledger_id: number | null;
  ref_voucher_id: number | null;
  ref_voucher_no: number | null;
  ref_voucher_type: string | null;
  party_name: string | null;
  party_gstin: string | null;
  party_state: string | null;
  item_ledger_name: string | null;
  total: number;
  taxable_value: number;
  cgst_amount: number;
  sgst_amount: number;
  igst_amount: number;
  is_interstate: boolean;
  entries: VoucherEntryView[];
  items: VoucherItemView[];
  charges: VoucherChargeView[];
  bill_allocations: BillAllocationView[];
}

export interface CompanyOverview {
  ledgers: number;
  stock_items: number;
  vouchers: number;
  fy_start: string;
  fy_end: string;
  books_from: string;
}

export interface BackupInfo {
  name: string;
  size_bytes: number;
  modified: number;
  encrypted: boolean;
}

export interface DbHealth {
  ok: boolean;
  detail: string;
  companies: number;
  vouchers: number;
}

export interface AuditRow {
  id: number;
  ts: string;
  user_name: string;
  action: string;
  entity: string;
  entity_id: number | null;
  detail: string;
}

export type UserRole = "owner" | "operator" | "viewer";

export interface User {
  id: number;
  name: string;
  role: UserRole;
  active: boolean;
  created_at: string;
}

export interface SessionUser {
  id: number;
  name: string;
  role: UserRole;
}

export interface AuthStatus {
  needs_setup: boolean;
  session: SessionUser | null;
  idle_minutes: number;
}

export interface AppSettings {
  idle_minutes: number;
  auto_backup_keep: number;
  auto_backup_hours: number;
  update_check_on_startup: boolean;
  update_beta_channel: boolean;
}

/// State of the local network (LAN) sharing server.
export interface LanInfo {
  enabled: boolean;
  port: number;
  urls: string[];
  error: string;
}

/** One signed-in screen or LAN browser client. */
export interface LanClient {
  id: string;
  user: string;
  role: string;
  client: string;
  last_active_secs: number;
  current: boolean;
}

export interface UpdateInfo {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  release_url: string;
  release_name: string;
  asset_name: string;
  asset_size: number;
  message: string;
  rollback_available: boolean;
}

export interface UpdateInstallResult {
  version: string;
  installed: boolean;
  needs_restart: boolean;
  path: string;
  sha256: string;
  message: string;
}

export function roleLabel(role: string): string {
  switch (role) {
    case "owner":
      return "Owner";
    case "operator":
      return "Operator";
    case "viewer":
      return "Viewer";
    default:
      return role;
  }
}

export interface TrialBalanceRow {
  group_name: string;
  ledger_name: string;
  debit: number;
  credit: number;
}

export interface TrialBalance {
  as_on: string;
  rows: TrialBalanceRow[];
  total_debit: number;
  total_credit: number;
}

export interface ReportLine {
  label: string;
  amount: number;
}

export interface PLSide {
  debit: ReportLine[];
  credit: ReportLine[];
  debit_total: number;
  credit_total: number;
}

export interface ProfitAndLoss {
  from: string;
  to: string;
  trading: PLSide;
  pnl: PLSide;
  gross_profit: number;
  net_profit: number;
  opening_stock: number;
  closing_stock: number;
  sales: number;
  purchases: number;
  direct_incomes: number;
  direct_expenses: number;
  indirect_incomes: number;
  indirect_expenses: number;
}

export interface BSGroup {
  group_name: string;
  lines: ReportLine[];
  total: number;
}

export interface BalanceSheet {
  as_on: string;
  assets: BSGroup[];
  liabilities: BSGroup[];
  total_assets: number;
  total_liabilities: number;
  net_profit: number;
}

export interface StockSummaryRow {
  item_id: number;
  name: string;
  group_name: string;
  unit_name: string;
  unit_decimals: number;
  opening_qty: number;
  opening_value: number;
  in_qty: number;
  in_value: number;
  out_qty: number;
  out_value: number;
  closing_qty: number;
  closing_value: number;
  closing_rate: number;
  negative: boolean;
}

export interface StockSummary {
  as_on: string;
  rows: StockSummaryRow[];
  total_opening_value: number;
  total_in_value: number;
  total_out_value: number;
  total_closing_value: number;
}

export interface BatchSummaryRow {
  item_id: number;
  item_name: string;
  unit_name: string;
  unit_decimals: number;
  batch_no: string;
  expiry_date: string;
  opening_qty: number;
  in_qty: number;
  out_qty: number;
  closing_qty: number;
  closing_rate: number;
  closing_value: number;
  expired: boolean;
}

export interface BatchSummary {
  as_on: string;
  rows: BatchSummaryRow[];
  total_closing_value: number;
}

export interface StockReorderRow {
  item_id: number;
  name: string;
  group_name: string;
  unit_name: string;
  unit_decimals: number;
  closing_qty: number;
  reorder_level: number;
  shortage: number;
  closing_value: number;
  negative: boolean;
}

export interface StockReorder {
  as_on: string;
  rows: StockReorderRow[];
}

export interface LedgerReportRow {
  date: string;
  voucher_type: string;
  voucher_no: number;
  voucher_id: number;
  particulars: string;
  narration: string;
  amount: number;
  balance: number;
}

export interface LedgerReport {
  ledger_id: number;
  ledger_name: string;
  group_name: string;
  from: string;
  to: string;
  opening_balance: number;
  closing_balance: number;
  rows: LedgerReportRow[];
}

export interface GstBracket {
  invoices: number;
  taxable: number;
  cgst: number;
  sgst: number;
  igst: number;
}

export interface GstRateRow {
  gst_rate: number;
  taxable: number;
  cgst: number;
  sgst: number;
  igst: number;
}

export interface GstSummary {
  from: string;
  to: string;
  outward: GstBracket;
  inward: GstBracket;
  outward_returns: GstBracket;
  inward_returns: GstBracket;
  outward_rates: GstRateRow[];
  inward_rates: GstRateRow[];
  net_cgst: number;
  net_sgst: number;
  net_igst: number;
}

export interface GstRegisterRow {
  voucher_id: number;
  voucher_type: VoucherType;
  voucher_no: number;
  date: string;
  party_name: string;
  party_gstin: string;
  place_of_supply: string;
  interstate: boolean;
  taxable: number;
  cgst: number;
  sgst: number;
  igst: number;
  total: number;
}

export interface GstRegister {
  kind: GstKind;
  from: string;
  to: string;
  rows: GstRegisterRow[];
  total_taxable: number;
  total_cgst: number;
  total_sgst: number;
  total_igst: number;
  total_invoice: number;
}

export interface HsnRow {
  hsn: string;
  gst_rate: number;
  unit: string;
  qty: number;
  taxable: number;
  cgst: number;
  sgst: number;
  igst: number;
}

export interface HsnSummary {
  kind: GstKind;
  from: string;
  to: string;
  rows: HsnRow[];
  total_taxable: number;
  total_cgst: number;
  total_sgst: number;
  total_igst: number;
}

export type GstKind = "sales" | "purchase" | "credit_note" | "debit_note";

export interface InvoiceOption {
  id: number;
  voucher_no: number;
  date: string;
  party_name: string;
  total: number;
}

export interface ReturnableItem {
  voucher_item_id: number;
  item_id: number;
  item_name: string;
  unit_name: string;
  unit_decimals: number;
  hsn: string;
  gst_rate: number;
  rate: number;
  amount: number;
  sold_qty: number;
  returned_qty: number;
  returnable_qty: number;
  discount_amount: number;
  batch_no: string;
}

export interface ReturnSource {
  voucher_id: number;
  voucher_type: string;
  voucher_no: number;
  date: string;
  party_ledger_id: number;
  party_name: string;
  item_ledger_id: number;
  item_ledger_name: string;
  is_interstate: boolean;
  items: ReturnableItem[];
}

export interface OutstandingRow {
  party_ledger_id: number;
  party_name: string;
  bill_voucher_id: number;
  bill_voucher_type: VoucherType;
  bill_voucher_no: number;
  bill_date: string;
  due_date: string;
  total: number;
  returns: number;
  allocated: number;
  outstanding: number;
  days: number;
  bucket: string;
  overdue_days: number;
  interest_rate: number;
  interest: number;
}

export interface BankReconRow {
  entry_id: number;
  voucher_id: number;
  voucher_type: VoucherType;
  voucher_no: number;
  date: string;
  particulars: string;
  narration: string;
  amount: number;
  reconciled: boolean;
  cleared_date: string;
}

export interface BankReconReport {
  ledger_id: number;
  ledger_name: string;
  as_on: string;
  opening_balance: number;
  book_balance: number;
  cleared_balance: number;
  uncleared_total: number;
  rows: BankReconRow[];
}

export interface OutstandingReport {
  kind: "receivable" | "payable";
  as_on: string;
  rows: OutstandingRow[];
  total: number;
  total_interest: number;
}

export interface OutstandingSummaryRow {
  party_ledger_id: number;
  party_name: string;
  bills: number;
  total_outstanding: number;
  overdue_amount: number;
  interest: number;
}

export interface OutstandingSummary {
  kind: "receivable" | "payable";
  as_on: string;
  rows: OutstandingSummaryRow[];
  total_outstanding: number;
  total_overdue: number;
  total_interest: number;
}

export interface ExpiredBatchRow {
  item_id: number;
  item_name: string;
  batch_no: string;
  expiry_date: string;
  qty: number;
}

export interface InterestPostingRow {
  party_ledger_id: number;
  party_name: string;
  interest: number;
  status: "posted" | "already_posted";
  voucher_id: number | null;
  voucher_no: number | null;
}

export interface InterestPostingResult {
  kind: "receivable" | "payable";
  as_on: string;
  rows: InterestPostingRow[];
  total_interest: number;
  posted_total: number;
  posted_count: number;
  skipped_count: number;
  interest_ledger_name: string;
}

export interface PartyStatementRow {
  date: string;
  voucher_type: VoucherType;
  voucher_no: number;
  voucher_id: number;
  particulars: string;
  amount: number;
  balance: number;
}

export interface PartyStatement {
  ledger_id: number;
  ledger_name: string;
  group_name: string;
  address: string;
  gstin: string;
  state: string;
  from: string;
  to: string;
  opening_balance: number;
  closing_balance: number;
  rows: PartyStatementRow[];
}

export interface VoucherPrefix {
  voucher_type: VoucherType;
  title: string;
  prefix: string;
}

export interface ImportFileList {
  dir: string;
  files: string[];
}

export interface ImportRow {
  row_number: number;
  values: string[];
  action: "create" | "update" | "error";
  errors: string[];
}

export interface ImportPreview {
  kind: "ledgers" | "stock_items";
  file_name: string;
  header: string[];
  rows: ImportRow[];
  valid_count: number;
  error_count: number;
  create_count: number;
  update_count: number;
}

export interface ImportResult {
  kind: "ledgers" | "stock_items";
  file_name: string;
  imported: number;
  created: number;
  updated: number;
}

export interface BankStatementRow {
  row_number: number;
  date: string;
  description: string;
  reference: string;
  withdrawal: number;
  deposit: number;
  error: string;
  already_applied: boolean;
  matched_entry_id: number | null;
  matched_voucher: string;
  matched_amount: number;
}

export interface BankStatementCandidate {
  entry_id: number;
  voucher_type: VoucherType;
  voucher_no: number;
  date: string;
  /** Signed paise: positive = debit, negative = credit. */
  amount: number;
}

export interface BankStatementManualMatch {
  row_number: number;
  entry_id: number;
}

export interface BankStatementPreview {
  file_name: string;
  ledger_id: number;
  ledger_name: string;
  rows: BankStatementRow[];
  total_rows: number;
  error_count: number;
  matched_rows: number;
  unmatched_rows: number;
  withdrawals: number;
  deposits: number;
  candidates: BankStatementCandidate[];
}

export interface BankStatementResult {
  file_name: string;
  total_rows: number;
  matched: number;
  unmatched: number;
}

export interface CostCategory {
  id: number;
  company_id: number;
  name: string;
}

export interface CostCentre {
  id: number;
  company_id: number;
  name: string;
  category_id: number | null;
  category_name: string;
}

export interface BomLine {
  component_item_id: number;
  component_name: string;
  unit_name: string;
  unit_decimals: number;
  qty: number;
}

export interface BomView {
  parent_item_id: number;
  parent_name: string;
  unit_name: string;
  unit_decimals: number;
  lines: BomLine[];
}

export interface BomLineInput {
  component_item_id: number;
  qty: number;
}

export interface BomSaveInput {
  company_id: number;
  parent_item_id: number;
  lines: BomLineInput[];
}

export interface OrderOptionItem {
  voucher_item_id: number;
  item_id: number;
  item_name: string;
  unit_name: string;
  unit_decimals: number;
  ordered_qty: number;
  done_qty: number;
  pending_qty: number;
  rate: number;
}

export interface OrderOption {
  voucher_id: number;
  voucher_no: number;
  voucher_prefix: string;
  date: string;
  party_ledger_id: number;
  party_name: string;
  items: OrderOptionItem[];
}

export interface OrderBookRow {
  voucher_id: number;
  voucher_no: number;
  voucher_prefix: string;
  date: string;
  party_name: string;
  item_id: number;
  item_name: string;
  unit_name: string;
  unit_decimals: number;
  ordered_qty: number;
  done_qty: number;
  invoiced_qty: number;
  pending_qty: number;
  rate: number;
  amount: number;
  status: string;
}

export interface OrderBook {
  from: string;
  to: string;
  kind: string;
  rows: OrderBookRow[];
  total_order_value: number;
  total_pending_value: number;
}

export interface CostCentreSummaryRow {
  cost_centre_id: number;
  cost_centre_name: string;
  category_name: string;
  debit: number;
  credit: number;
  net: number;
}

export interface CostCentreSummary {
  from: string;
  to: string;
  rows: CostCentreSummaryRow[];
  total_debit: number;
  total_credit: number;
}

export interface CostCentreAllocationRow {
  date: string;
  voucher_id: number;
  voucher_type: string;
  voucher_no: number;
  voucher_prefix: string;
  ledger_name: string;
  group_name: string;
  cost_centre_name: string;
  category_name: string;
  debit: number;
  credit: number;
  narration: string;
}

export interface CostCentreAllocation {
  from: string;
  to: string;
  rows: CostCentreAllocationRow[];
  total_debit: number;
  total_credit: number;
}


export interface FinancialYear {
  from: string;
  to: string;
  closed: boolean;
  current: boolean;
  label: string;
}

export interface CloseYearResult {
  company: Company;
  backup_path: string;
  fy_start: string;
  fy_end: string;
  next_books_from: string;
  ledger_count: number;
  stock_item_count: number;
}

export interface Gstr1Item {
  hsn: string;
  item_name: string;
  qty: number;
  unit: string;
  rate: number;
  gst_rate: number;
  taxable_value: number;
  cgst: number;
  sgst: number;
  igst: number;
}

export interface Gstr1Invoice {
  voucher_id: number;
  voucher_type: string;
  invoice_no: string;
  invoice_date: string;
  party_gstin: string;
  party_name: string;
  place_of_supply: string;
  taxable_value: number;
  cgst: number;
  sgst: number;
  igst: number;
  total: number;
  items: Gstr1Item[];
}

export interface Gstr1B2cRow {
  place_of_supply: string;
  gst_rate: number;
  taxable_value: number;
  cgst: number;
  sgst: number;
  igst: number;
}

export interface Gstr1NoteRow {
  voucher_id: number;
  note_type: string;
  note_no: string;
  note_date: string;
  party_gstin: string;
  party_name: string;
  original_invoice_no: string;
  place_of_supply: string;
  taxable_value: number;
  cgst: number;
  sgst: number;
  igst: number;
  total: number;
}

export interface Gstr1HsnRow {
  hsn: string;
  unit: string;
  qty: number;
  gst_rate: number;
  taxable_value: number;
  cgst: number;
  sgst: number;
  igst: number;
}

export interface Gstr1Report {
  company_name: string;
  gstin: string;
  from: string;
  to: string;
  b2b: Gstr1Invoice[];
  b2c: Gstr1B2cRow[];
  credit_notes: Gstr1NoteRow[];
  debit_notes: Gstr1NoteRow[];
  hsn: Gstr1HsnRow[];
  gross_taxable: number;
  gross_cgst: number;
  gross_sgst: number;
  gross_igst: number;
  returns_taxable: number;
  returns_cgst: number;
  returns_sgst: number;
  returns_igst: number;
  net_taxable: number;
  net_cgst: number;
  net_sgst: number;
  net_igst: number;
}

export interface Gstr3bSummary {
  from: string;
  to: string;
  outward_taxable: number;
  outward_cgst: number;
  outward_sgst: number;
  outward_igst: number;
  inward_taxable: number;
  inward_cgst: number;
  inward_sgst: number;
  inward_igst: number;
  net_cgst: number;
  net_sgst: number;
  net_igst: number;
  net_payable: number;
}

export interface EInvoiceFile {
  kind: string;
  valid: boolean;
  errors: string[];
  json: string;
}

export interface ExceptionRow {
  kind: string;
  date: string;
  voucher_id: number | null;
  voucher_type: string;
  voucher_no: number;
  party_name: string;
  item_name: string;
  detail: string;
  amount: number;
}

export interface ExceptionReport {
  as_on: string;
  rows: ExceptionRow[];
  negative_stock_count: number;
  missing_gstin_count: number;
  missing_hsn_count: number;
  tax_mismatch_count: number;
}

export interface HealthCheckRow {
  key: string;
  title: string;
  severity: "critical" | "high" | "medium" | "low" | "ok";
  count: number;
  amount: number;
  detail: string;
}

export interface HealthCheckReport {
  as_on: string;
  score: number;
  critical_count: number;
  warning_count: number;
  checks: HealthCheckRow[];
}

export interface VoucherInput {
  company_id: number;
  voucher_type: VoucherType;
  cost_centre_id?: number | null;
  date: string;
  narration?: string | null;
  party_ledger_id?: number | null;
  item_ledger_id?: number | null;
  ref_voucher_id?: number | null;
  bill_allocations?: BillAllocationInput[] | null;
  instrument_type?: string | null;
  instrument_no?: string | null;
  instrument_date?: string | null;
  voucher_no?: number | null;
  entries?: { ledger_id: number; amount: number; cost_centre_id?: number | null }[] | null;
  items?: {
    item_id: number;
    qty: number;
    rate: number;
    item_role?: string | null;
    ref_item_id?: number | null;
    discount_percent?: number | null;
    discount_amount?: number | null;
    batch_no?: string | null;
    expiry_date?: string | null;
    godown_id?: number | null;
    to_godown_id?: number | null;
    to_item_id?: number | null;
    to_batch_no?: string | null;
    to_expiry_date?: string | null;
  }[] | null;
  charges?: { ledger_id: number; amount: number; gst_rate?: number | null }[] | null;
}

// True in the desktop window. False in a browser on the local network (LAN share).
const inDesktop = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    if (!inDesktop) {
      const res = await fetch(`/api/${cmd}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ args: args ?? {} }),
        credentials: "same-origin",
      });
      let data: { ok?: boolean; data?: T; error?: string } | null = null;
      try {
        data = await res.json();
      } catch {
        data = null;
      }
      if (!data) throw new Error("The host did not answer. Check that it is still open.");
      if (!data.ok) throw new Error(data.error || "The action failed.");
      return data.data as T;
    }
    return await invoke<T>(cmd, args ?? {});
  } catch (e) {
    const text = typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
    // A number that is too large fails input conversion before the command runs.
    if (/^invalid args\b/.test(text) || text.includes("expected i64") || text.includes("floating point")) {
      throw new Error("Enter a valid amount or number. It may be too large.");
    }
    throw new Error(text);
  }
}


// ---------------- Phase 8: Payroll ----------------

export type PayHeadKind = "earning" | "deduction";
export type StatutoryKind = "none" | "pf" | "esi" | "tds";
export type PayHeadCalc = "fixed" | "percent";
export type PercentBase = "basic" | "gross";

export interface PayHead {
  id: number;
  company_id: number;
  name: string;
  kind: PayHeadKind;
  statutory: StatutoryKind;
  calc_type: PayHeadCalc;
  amount: number;
  percent: number;
  percent_of: PercentBase;
  ledger_id: number | null;
  employer_paid: boolean;
}

export interface PayHeadInput {
  company_id: number;
  name: string;
  kind: PayHeadKind;
  statutory?: StatutoryKind;
  calc_type: PayHeadCalc;
  amount: number;
  percent: number;
  percent_of?: PercentBase;
  employer_paid?: boolean;
}

export interface Employee {
  id: number;
  company_id: number;
  code: string;
  name: string;
  department: string;
  designation: string;
  doj: string;
  basic_pay: number;
  pan: string;
  uan: string;
  esi_no: string;
  bank_name: string;
  bank_account: string;
  bank_ifsc: string;
  active: boolean;
  created_at: string;
}

export interface EmployeeInput {
  company_id: number;
  code: string;
  name: string;
  department?: string;
  designation?: string;
  doj?: string;
  basic_pay: number;
  pan?: string;
  uan?: string;
  esi_no?: string;
  bank_name?: string;
  bank_account?: string;
  bank_ifsc?: string;
  active?: boolean;
}

export interface AttendanceRow {
  employee_id: number;
  code: string;
  name: string;
  paid_days: number;
  leave_days: number;
  days_in_month: number;
}

export interface AttendanceSaveInput {
  company_id: number;
  month: string;
  rows: { employee_id: number; paid_days: number; leave_days: number }[];
}

export interface PayrollLineView {
  employee_id: number;
  code: string;
  name: string;
  paid_days: number;
  leave_days: number;
  basic_pay: number;
  gross_earnings: number;
  total_deductions: number;
  net_pay: number;
}

export interface PayrollMonthView {
  month: string;
  posted: boolean;
  voucher_id: number | null;
  voucher_no: number | null;
  date: string;
  lines: PayrollLineView[];
  total_gross: number;
  total_deductions: number;
  total_net: number;
}

export interface PayrollRunResult {
  month: string;
  voucher_id: number;
  voucher_no: number;
  date: string;
  employee_count: number;
  gross: number;
  deductions: number;
  net: number;
}

export interface PayslipItem {
  name: string;
  kind: string;
  statutory: string;
  amount: number;
}

export interface Payslip {
  company_name: string;
  company_address: string;
  month: string;
  employee_id: number;
  code: string;
  name: string;
  department: string;
  designation: string;
  doj: string;
  pan: string;
  uan: string;
  esi_no: string;
  bank_name: string;
  bank_account: string;
  bank_ifsc: string;
  paid_days: number;
  leave_days: number;
  days_in_month: number;
  earnings: PayslipItem[];
  deductions: PayslipItem[];
  employer: PayslipItem[];
  gross: number;
  total_deductions: number;
  net: number;
  ytd_gross: number;
  ytd_deductions: number;
  ytd_net: number;
}

export interface SalaryRegisterRow {
  month: string;
  employee_code: string;
  employee_name: string;
  paid_days: number;
  leave_days: number;
  gross: number;
  deductions: number;
  net: number;
}

export interface SalaryRegister {
  from_month: string;
  to_month: string;
  rows: SalaryRegisterRow[];
  total_gross: number;
  total_deductions: number;
  total_net: number;
}

export interface PayHeadBreakupRow {
  pay_head_id: number;
  name: string;
  kind: string;
  statutory: string;
  amount: number;
}

export interface PayHeadBreakup {
  month: string;
  rows: PayHeadBreakupRow[];
  total: number;
}

export interface EmployeeLedgerRow {
  month: string;
  paid_days: number;
  leave_days: number;
  gross: number;
  deductions: number;
  net: number;
}

export interface EmployeeLedger {
  employee_id: number;
  code: string;
  name: string;
  rows: EmployeeLedgerRow[];
  total_gross: number;
  total_deductions: number;
  total_net: number;
}

export interface StatutoryRow {
  month: string;
  employee_code: string;
  employee_name: string;
  pan: string;
  uan: string;
  esi_no: string;
  paid_days: number;
  amount: number;
}

export interface StatutoryMonthTotal {
  month: string;
  employee_count: number;
  amount: number;
}

export interface StatutoryReport {
  kind: string;
  rows: StatutoryRow[];
  totals: StatutoryMonthTotal[];
}

// Ask for an export folder on the desktop app. Returns undefined in a browser
// client (use the default exports folder), null when the user cancels, or the
// chosen folder path.
export async function chooseExportFolder(): Promise<string | null | undefined> {
  const w = window as unknown as { __TAURI_INTERNALS__?: unknown };
  if (!w.__TAURI_INTERNALS__) return undefined;
  try {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ directory: true, multiple: false, title: "Choose export folder" });
    return typeof picked === "string" ? picked : null;
  } catch {
    return undefined;
  }
}

export const api = {
  // Phase 9: sign in, users and updates
  authStatus: () => call<AuthStatus>("auth_status"),
  setupOwner: (input: { name: string; password: string }) =>
    call<SessionUser>("setup_owner", { input }),
  login: (input: { name: string; password: string }) => call<SessionUser>("login", { input }),
  logout: () => call<void>("logout"),
  listUsers: () => call<User[]>("list_users"),
  createUser: (input: { name: string; role: UserRole; password: string; active?: boolean | null }) =>
    call<User>("create_user", { input }),
  updateUser: (
    user_id: number,
    input: { name: string; role: UserRole; active: boolean; password?: string | null }
  ) => call<User>("update_user", { user_id, input }),
  deleteUser: (user_id: number) => call<void>("delete_user", { user_id }),
  changePassword: (old_password: string, new_password: string) =>
    call<void>("change_password", { old_password, new_password }),
  createRecoveryCode: (user_id: number) => call<string>("create_recovery_code", { user_id }),
  recoverPassword: (name: string, code: string, new_password: string) =>
    call<void>("recover_password", { name, code, new_password }),
  getAppSettings: () => call<AppSettings>("get_app_settings"),
  setAppSettings: (
    idle_minutes: number,
    auto_backup_keep: number,
    auto_backup_hours: number,
    update_check_on_startup: boolean,
    update_beta_channel: boolean
  ) =>
    call<AppSettings>("set_app_settings", {
      idle_minutes,
      auto_backup_keep,
      auto_backup_hours,
      update_check_on_startup,
      update_beta_channel,
    }),
  scheduledBackup: () => call<string | null>("scheduled_backup"),
  lanInfo: () => call<LanInfo>("lan_info"),
  setLanShare: (enabled: boolean) => call<LanInfo>("set_lan_share", { enabled }),
  listLanClients: () => call<LanClient[]>("list_lan_clients"),
  signOutClient: (id: string) => call<void>("sign_out_client", { id }),
  checkUpdates: (online: boolean) => call<UpdateInfo>("check_updates", { online }),
  installUpdate: () => call<UpdateInstallResult>("install_update"),
  rollbackUpdate: () => call<UpdateInstallResult>("rollback_update"),
  restartApp: () => call<void>("restart_app"),
  openUpdatePage: () => call<void>("open_update_page"),

  // companies
  listCompanies: () => call<Company[]>("list_companies"),
  createCompany: (input: {
    name: string;
    books_from: string;
    address?: string;
    currency?: string;
    state?: string;
    gstin?: string;
  }) => call<Company>("create_company", { input }),
  deleteCompany: (company_id: number) => call<void>("delete_company", { company_id }),
  createDemoCompany: () => call<Company>("create_demo_company"),
  companyOverview: (company_id: number) => call<CompanyOverview>("company_overview", { company_id }),
  setLockDate: (company_id: number, lock_date: string) =>
    call<Company>("set_lock_date", { company_id, lock_date }),
  backupDatabase: () => call<string>("backup_database"),
  backupDatabaseEncrypted: (passphrase: string) =>
    call<string>("backup_database_encrypted", { passphrase }),
  listBackups: () => call<BackupInfo[]>("list_backups"),
  restoreBackup: (name: string) => call<string>("restore_backup", { name }),
  mergeBackup: (name: string) => call<MergeResult>("merge_backup", { name }),
  restoreEncryptedBackup: (name: string, passphrase: string) =>
    call<string>("restore_encrypted_backup", { name, passphrase }),
  verifyDatabase: () => call<DbHealth>("verify_database"),
  exportCsv: (file_stem: string, header: string[], rows: string[][], folder?: string | null) =>
    call<string>("export_csv", { file_stem, header, rows, folder: folder ?? null }),

  // Phase 7
  listFinancialYears: (company_id: number) =>
    call<FinancialYear[]>("list_financial_years", { company_id }),
  closeFinancialYear: (company_id: number) =>
    call<CloseYearResult>("close_financial_year", { company_id }),
  gstr1WorkingFile: (company_id: number, from: string, to: string) =>
    call<Gstr1Report>("gstr1_working_file", { company_id, from, to }),
  exportGstr1Json: (company_id: number, from: string, to: string) =>
    call<string>("export_gstr1_json", { company_id, from, to }),
  gstr3bSummary: (company_id: number, from: string, to: string) =>
    call<Gstr3bSummary>("gstr3b_summary", { company_id, from, to }),
  einvoiceFile: (company_id: number, voucher_id: number, kind: "einvoice" | "ewaybill") =>
    call<EInvoiceFile>("einvoice_file", { company_id, voucher_id, kind }),
  exceptionReport: (company_id: number, as_on: string) =>
    call<ExceptionReport>("exception_report", { company_id, as_on }),
  healthCheck: (company_id: number, as_on: string) =>
    call<HealthCheckReport>("health_check", { company_id, as_on }),
  exportJson: (file_stem: string, content: string, folder?: string | null) =>
    call<string>("export_json", { file_stem, content, folder: folder ?? null }),
  savePdf: (
    file_stem: string,
    title: string,
    lines: string[],
    tables: { header: string[]; rows: string[][] }[],
    folder?: string | null
  ) =>
    call<string>("save_pdf", { file_stem, title, lines, tables, folder: folder ?? null }),


  // groups
  listGroups: (company_id: number) => call<Group[]>("list_groups", { company_id }),
  createGroup: (input: { company_id: number; name: string; primary_id: number }) =>
    call<Group>("create_group", { input }),
  deleteGroup: (group_id: number) => call<void>("delete_group", { group_id }),

  // ledgers
  listLedgers: (company_id: number) => call<Ledger[]>("list_ledgers", { company_id }),
  createLedger: (input: {
    company_id: number;
    name: string;
    group_id: number;
    opening_balance: number;
    gstin?: string;
    state?: string;
    gst_type?: string;
    address?: string;
    credit_days?: number;
    bank_name?: string;
    bank_account?: string;
    bank_ifsc?: string;
    bank_branch?: string;
    interest_rate?: number;
    interest_grace_days?: number;
  }) => call<Ledger>("create_ledger", { input }),
  updateLedger: (
    ledger_id: number,
    input: {
      company_id: number;
      name: string;
      group_id: number;
      opening_balance: number;
      gstin?: string;
      state?: string;
      gst_type?: string;
      address?: string;
      credit_days?: number;
      bank_name?: string;
      bank_account?: string;
      bank_ifsc?: string;
      bank_branch?: string;
      interest_rate?: number;
      interest_grace_days?: number;
    }
  ) => call<Ledger>("update_ledger", { ledger_id, input }),
  deleteLedger: (ledger_id: number) => call<void>("delete_ledger", { ledger_id }),

  // stock groups / units / items
  listStockGroups: (company_id: number) => call<StockGroup[]>("list_stock_groups", { company_id }),
  createStockGroup: (input: { company_id: number; name: string }) =>
    call<StockGroup>("create_stock_group", { input }),
  deleteStockGroup: (group_id: number) => call<void>("delete_stock_group", { group_id }),
  listUnits: (company_id: number) => call<Unit[]>("list_units", { company_id }),
  createUnit: (input: { company_id: number; name: string; decimals: number }) =>
    call<Unit>("create_unit", { input }),
  deleteUnit: (unit_id: number) => call<void>("delete_unit", { unit_id }),
  listStockItems: (company_id: number) => call<StockItem[]>("list_stock_items", { company_id }),
  createStockItem: (input: {
    company_id: number;
    name: string;
    stock_group_id: number;
    unit_id: number;
    opening_qty: number;
    opening_rate: number;
    hsn?: string;
    gst_rate?: number;
    track_batches?: boolean;
    reorder_level?: number;
  }) => call<StockItem>("create_stock_item", { input }),
  updateStockItem: (
    item_id: number,
    input: {
      company_id: number;
      name: string;
      stock_group_id: number;
      unit_id: number;
      opening_qty: number;
      opening_rate: number;
      hsn?: string;
      gst_rate?: number;
      track_batches?: boolean;
      reorder_level?: number;
    }
  ) => call<StockItem>("update_stock_item", { item_id, input }),
  deleteStockItem: (item_id: number) => call<void>("delete_stock_item", { item_id }),
  listGodowns: (company_id: number) => call<Godown[]>("list_godowns", { company_id }),
  createGodown: (input: { company_id: number; name: string }) =>
    call<Godown>("create_godown", { input }),
  deleteGodown: (godown_id: number) => call<void>("delete_godown", { godown_id }),

  // vouchers
  nextVoucherNo: (company_id: number, voucher_type: VoucherType) =>
    call<number>("next_voucher_no", { company_id, voucher_type }),
  createVoucher: (input: VoucherInput) => call<VoucherDetail>("create_voucher", { input }),
  updateVoucher: (voucher_id: number, input: VoucherInput) =>
    call<VoucherDetail>("update_voucher", { voucher_id, input }),
  deleteVoucher: (voucher_id: number) => call<void>("delete_voucher", { voucher_id }),
  getVoucher: (voucher_id: number) => call<VoucherDetail>("get_voucher", { voucher_id }),
  openBills: (company_id: number, kind: "receivable" | "payable", ledger_id: number) =>
    call<OpenBill[]>("open_bills", { company_id, kind, ledger_id }),
  dayBook: (company_id: number, from: string, to: string) =>
    call<VoucherDetail[]>("day_book", { company_id, from, to }),
  listInvoiceOptions: (company_id: number, kind: "sales" | "purchase") =>
    call<InvoiceOption[]>("list_invoice_options", { company_id, kind }),
  returnSource: (voucher_id: number, exclude_voucher_id?: number | null) =>
    call<ReturnSource>("return_source", { voucher_id, exclude_voucher_id: exclude_voucher_id ?? null }),

  // reports
  trialBalance: (company_id: number, as_on: string) =>
    call<TrialBalance>("trial_balance", { company_id, as_on }),
  profitAndLoss: (company_id: number, from: string, to: string) =>
    call<ProfitAndLoss>("profit_and_loss", { company_id, from, to }),
  balanceSheet: (company_id: number, as_on: string) =>
    call<BalanceSheet>("balance_sheet", { company_id, as_on }),
  stockSummary: (company_id: number, as_on: string) =>
    call<StockSummary>("stock_summary", { company_id, as_on }),
  batchSummary: (company_id: number, as_on: string) =>
    call<BatchSummary>("batch_summary", { company_id, as_on }),
  stockReorder: (company_id: number, as_on: string) =>
    call<StockReorder>("stock_reorder", { company_id, as_on }),
  ledgerReport: (company_id: number, ledger_id: number, from: string, to: string) =>
    call<LedgerReport>("ledger_report", { company_id, ledger_id, from, to }),
  outstanding: (company_id: number, as_on: string, kind: "receivable" | "payable") =>
    call<OutstandingReport>("outstanding", { company_id, as_on, kind }),
  bankReconciliation: (company_id: number, ledger_id: number, as_on: string) =>
    call<BankReconReport>("bank_reconciliation", { company_id, ledger_id, as_on }),
  setBankReconciled: (entry_id: number, reconciled: boolean, cleared_date: string) =>
    call<void>("set_bank_reconciled", { entry_id, reconciled, cleared_date }),
  listAudit: (
    company_id: number,
    limit: number,
    user_name?: string,
    from?: string,
    to?: string
  ) =>
    call<AuditRow[]>("list_audit", {
      company_id,
      limit,
      user_name: user_name || null,
      from: from || null,
      to: to || null,
    }),
  partyStatement: (company_id: number, ledger_id: number, from: string, to: string) =>
    call<PartyStatement>("party_statement", { company_id, ledger_id, from, to }),
  outstandingSummary: (company_id: number, as_on: string, kind: "receivable" | "payable") =>
    call<OutstandingSummary>("outstanding_summary", { company_id, as_on, kind }),
  postInterest: (company_id: number, as_on: string, kind: "receivable" | "payable") =>
    call<InterestPostingResult>("post_interest", { company_id, as_on, kind }),
  saleExpiredBatches: (
    company_id: number,
    date: string,
    items: {
      item_id: number;
      qty: number;
      rate: number;
      batch_no?: string | null;
      expiry_date?: string | null;
      godown_id?: number | null;
      discount_percent?: number | null;
      discount_amount?: number | null;
    }[],
    voucher_id?: number | null
  ) =>
    call<ExpiredBatchRow[]>("sale_expired_batches", {
      company_id,
      date,
      items,
      voucher_id: voucher_id ?? null,
    }),
  voucherExpiredBatches: (
    company_id: number,
    date: string,
    items: {
      item_id: number;
      qty: number;
      rate: number;
      batch_no?: string | null;
      expiry_date?: string | null;
      godown_id?: number | null;
      discount_percent?: number | null;
      discount_amount?: number | null;
    }[],
    voucher_id?: number | null
  ) =>
    call<ExpiredBatchRow[]>("voucher_expired_batches", {
      company_id,
      date,
      items,
      voucher_id: voucher_id ?? null,
    }),
  purchaseExpiredBatches: (
    company_id: number,
    date: string,
    items: {
      item_id: number;
      qty: number;
      rate: number;
      batch_no?: string | null;
      expiry_date?: string | null;
      godown_id?: number | null;
      discount_percent?: number | null;
      discount_amount?: number | null;
    }[]
  ) =>
    call<ExpiredBatchRow[]>("purchase_expired_batches", {
      company_id,
      date,
      items,
    }),
  inboundExpiredBatches: (
    company_id: number,
    date: string,
    items: {
      item_id: number;
      qty: number;
      rate: number;
      batch_no?: string | null;
      expiry_date?: string | null;
      godown_id?: number | null;
      discount_percent?: number | null;
      discount_amount?: number | null;
    }[]
  ) =>
    call<ExpiredBatchRow[]>("inbound_expired_batches", {
      company_id,
      date,
      items,
    }),
  returnExpiredBatches: (
    company_id: number,
    vtype: "sales_return" | "purchase_return",
    date: string,
    items: { item_id: number; qty: number; rate: number; ref_item_id: number }[]
  ) =>
    call<ExpiredBatchRow[]>("return_expired_batches", {
      company_id,
      vtype,
      date,
      items,
    }),
  stockJournalExpiredBatches: (
    company_id: number,
    date: string,
    items: {
      item_id: number;
      qty: number;
      rate: number;
      batch_no?: string | null;
      expiry_date?: string | null;
      godown_id?: number | null;
      to_godown_id?: number | null;
      to_item_id?: number | null;
      to_batch_no?: string | null;
      to_expiry_date?: string | null;
    }[]
  ) =>
    call<ExpiredBatchRow[]>("stock_journal_expired_batches", {
      company_id,
      date,
      items,
    }),
  manufacturingExpiredBatches: (
    company_id: number,
    date: string,
    items: {
      item_id: number;
      qty: number;
      rate: number;
      batch_no?: string | null;
      expiry_date?: string | null;
      godown_id?: number | null;
      item_role?: string | null;
    }[],
    voucher_id?: number | null
  ) =>
    call<ExpiredBatchRow[]>("manufacturing_expired_batches", {
      company_id,
      date,
      items,
      voucher_id: voucher_id ?? null,
    }),

  // voucher numbering
  listVoucherPrefixes: (company_id: number) =>
    call<VoucherPrefix[]>("list_voucher_prefixes", { company_id }),
  setVoucherPrefix: (company_id: number, voucher_type: VoucherType, prefix: string) =>
    call<VoucherPrefix>("set_voucher_prefix", { company_id, voucher_type, prefix }),

  // CSV import
  listImportFiles: () => call<ImportFileList>("list_import_files"),
  previewImportCsv: (
    company_id: number,
    kind: "ledgers" | "stock_items",
    file_name: string,
    update_existing: boolean
  ) =>
    call<ImportPreview>("preview_import_csv", { company_id, kind, file_name, update_existing }),
  importCsv: (
    company_id: number,
    kind: "ledgers" | "stock_items",
    file_name: string,
    update_existing: boolean
  ) =>
    call<ImportResult>("import_csv", { company_id, kind, file_name, update_existing }),
  previewBankStatement: (company_id: number, ledger_id: number, file_name: string) =>
    call<BankStatementPreview>("preview_bank_statement", { company_id, ledger_id, file_name }),
  applyBankStatement: (
    company_id: number,
    ledger_id: number,
    file_name: string,
    manual_matches: BankStatementManualMatch[]
  ) =>
    call<BankStatementResult>("apply_bank_statement", {
      company_id,
      ledger_id,
      file_name,
      manual_matches,
    }),

  // GST reports
  gstSummary: (company_id: number, from: string, to: string) =>
    call<GstSummary>("gst_summary", { company_id, from, to }),
  gstRegister: (company_id: number, from: string, to: string, kind: GstKind) =>
    call<GstRegister>("gst_register", { company_id, from, to, kind }),
  hsnSummary: (company_id: number, from: string, to: string, kind: GstKind) =>
    call<HsnSummary>("hsn_summary", { company_id, from, to, kind }),

  // Phase 6
  setCostCentresEnabled: (company_id: number, enabled: boolean) =>
    call<Company>("set_cost_centres_enabled", { company_id, enabled }),
  listCostCategories: (company_id: number) =>
    call<CostCategory[]>("list_cost_categories", { company_id }),
  createCostCategory: (input: { company_id: number; name: string }) =>
    call<CostCategory>("create_cost_category", { input }),
  deleteCostCategory: (category_id: number) =>
    call<void>("delete_cost_category", { category_id }),
  listCostCentres: (company_id: number) =>
    call<CostCentre[]>("list_cost_centres", { company_id }),
  createCostCentre: (input: { company_id: number; name: string; category_id?: number | null }) =>
    call<CostCentre>("create_cost_centre", { input }),
  deleteCostCentre: (centre_id: number) => call<void>("delete_cost_centre", { centre_id }),
  getBom: (company_id: number, parent_item_id: number) =>
    call<BomView>("get_bom", { company_id, parent_item_id }),
  saveBom: (input: BomSaveInput) => call<BomView>("save_bom", { input }),
  listOrderOptions: (company_id: number, kind: "sales" | "purchase") =>
    call<OrderOption[]>("list_order_options", { company_id, kind }),
  orderBook: (company_id: number, from: string, to: string, kind: "sales" | "purchase") =>
    call<OrderBook>("order_book", { company_id, from, to, kind }),
  costCentreSummary: (company_id: number, from: string, to: string) =>
    call<CostCentreSummary>("cost_centre_summary", { company_id, from, to }),
  costCentreAllocation: (
    company_id: number,
    from: string,
    to: string,
    cost_centre_id?: number | null
  ) =>
    call<CostCentreAllocation>("cost_centre_allocation", {
      company_id,
      from,
      to,
      cost_centre_id: cost_centre_id ?? null,
    }),
  listPayHeads: (company_id: number) => call<PayHead[]>("list_pay_heads", { company_id }),
  createPayHead: (input: PayHeadInput) => call<PayHead>("create_pay_head", { input }),
  updatePayHead: (pay_head_id: number, input: PayHeadInput) =>
    call<PayHead>("update_pay_head", { pay_head_id, input }),
  deletePayHead: (pay_head_id: number) => call<void>("delete_pay_head", { pay_head_id }),
  listEmployees: (company_id: number) => call<Employee[]>("list_employees", { company_id }),
  createEmployee: (input: EmployeeInput) => call<Employee>("create_employee", { input }),
  updateEmployee: (employee_id: number, input: EmployeeInput) =>
    call<Employee>("update_employee", { employee_id, input }),
  deleteEmployee: (employee_id: number) => call<void>("delete_employee", { employee_id }),
  getAttendance: (company_id: number, month: string) =>
    call<AttendanceRow[]>("get_attendance", { company_id, month }),
  saveAttendance: (input: AttendanceSaveInput) =>
    call<AttendanceRow[]>("save_attendance", { input }),
  runPayroll: (company_id: number, month: string) =>
    call<PayrollRunResult>("run_payroll", { company_id, month }),
  payrollMonthView: (company_id: number, month: string) =>
    call<PayrollMonthView>("payroll_month_view", { company_id, month }),
  payslip: (company_id: number, employee_id: number, month: string) =>
    call<Payslip>("payslip", { company_id, employee_id, month }),
  salaryRegister: (company_id: number, from_month: string, to_month: string) =>
    call<SalaryRegister>("salary_register", { company_id, from_month, to_month }),
  payHeadBreakup: (company_id: number, month: string) =>
    call<PayHeadBreakup>("pay_head_breakup", { company_id, month }),
  employeeLedger: (company_id: number, employee_id: number, from_month: string, to_month: string) =>
    call<EmployeeLedger>("employee_ledger", { company_id, employee_id, from_month, to_month }),
  statutoryReport: (company_id: number, kind: "pf" | "esi" | "tds", from_month: string, to_month: string) =>
    call<StatutoryReport>("statutory_report", { company_id, kind, from_month, to_month }),
};

export function voucherNoText(prefix: string | null | undefined, no: number): string {
  return `${prefix ?? ""}${no}`;
}

export function voucherTitle(t: string): string {
  switch (t) {
    case "payment":
      return "Payment";
    case "receipt":
      return "Receipt";
    case "contra":
      return "Contra";
    case "journal":
      return "Journal";
    case "sales":
      return "Sales";
    case "purchase":
      return "Purchase";
    case "sales_return":
      return "Credit Note";
    case "purchase_return":
      return "Debit Note";
    case "stock_journal":
      return "Stock Journal";
    case "sales_order":
      return "Sales Order";
    case "purchase_order":
      return "Purchase Order";
    case "delivery_note":
      return "Delivery Note";
    case "receipt_note":
      return "Receipt Note";
    case "manufacturing_journal":
      return "Manufacturing Journal";
    case "payroll":
      return "Payroll";
    default:
      return "Voucher";
  }
}
