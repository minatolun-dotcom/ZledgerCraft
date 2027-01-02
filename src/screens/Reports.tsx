import { Fragment, useCallback, useEffect, useRef, useState } from "react";
import {
  api,
  chooseExportFolder,
  errMsg,
  voucherTitle,
  type AuditRow,
  type BalanceSheet,
  type BankReconReport,
  type BankStatementPreview,
  type BatchSummary,
  type BankReconRow,
  type ImportFileList,
  type BSGroup,
  type Company,
  type CostCentre,
  type CostCentreAllocation,
  type CostCentreSummary,
  type EInvoiceFile,
  type ExceptionReport,
  type FinancialYear,
  type Gstr1Report,
  type Gstr3bSummary,
  type InvoiceOption,
  type OrderBook,
  type GstKind,
  type GstRegister,
  type GstSummary,
  type HsnSummary,
  type Ledger,
  type LedgerReport,
  type OutstandingReport,
  type OutstandingSummary,
  type PartyStatement,
  type PLSide,
  type ProfitAndLoss,
  type StockReorder,
  type StockSummary,
  type TrialBalance,
} from "../api";
import { Combobox, DateInput, Loading, Modal, Screen, isTyping, useGlobalKeys, useScrollSel } from "../components";
import { defaultDate, drCr, formatDate, formatPaise, formatQty, formatRateBp } from "../format";
import { amountInWords } from "../amountInWords";
import { saveScreenPdf } from "../pdf";
import DayBook from "./DayBook";
import StatementView from "./StatementView";
import HealthCheckView from "./HealthCheck";

type ReportKind =
  | "daybook"
  | "ledger"
  | "trial"
  | "pl"
  | "bs"
  | "stock"
  | "batch"
  | "reorder"
  | "audit"
  | "gst"
  | "gst_sales"
  | "gst_purchase"
  | "gst_credit_note"
  | "gst_debit_note"
  | "hsn"
  | "receivables"
  | "payables"
  | "bank_recon"
  | "order_book"
  | "cc_summary"
  | "cc_allocation"
  | "gstr1"
  | "gstr3b"
  | "einvoice"
  | "exceptions"
  | "health";

interface ReportsProps {
  company: Company;
  onBack: () => void;
  notify: (t: string) => void;
  fail: (t: string) => void;
}

interface ViewProps {
  company: Company;
  onBack: () => void;
}

let activeFy: FinancialYear | null = null;

function reportFrom(company: Company): string {
  return activeFy?.from ?? company.books_from;
}

function reportTo(company: Company): string {
  return activeFy?.to ?? defaultDate(company);
}

function useEscapeBack(onBack: () => void) {
  useGlobalKeys(
    (e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onBack();
      }
    },
    [onBack]
  );
}

export default function Reports({ company, onBack, notify, fail }: ReportsProps) {
  const [kind, setKind] = useState<ReportKind | null>(null);
  const [sel, setSel] = useState(0);
  const [q, setQ] = useState("");
  const qRef = useRef<HTMLInputElement | null>(null);
  const query = q.trim().toLowerCase();
  const [years, setYears] = useState<FinancialYear[]>([]);
  const [fyIdx, setFyIdx] = useState(0);
  useEffect(() => {
    setSel(0);
  }, [q]);
  useEffect(() => {
    let cancelled = false;
    api
      .listFinancialYears(company.id)
      .then((ys) => {
        if (cancelled) return;
        setYears(ys);
        setFyIdx(Math.max(ys.length - 1, 0));
      })
      .catch(() => {
        if (cancelled) return;
        setYears([]);
        setFyIdx(0);
      });
    return () => {
      cancelled = true;
    };
  }, [company.id]);
  const items: { key: string; label: string; kind: ReportKind; group: string }[] = [
    { key: "D", label: "Day Book", kind: "daybook", group: "Books" },
    { key: "L", label: "Ledger", kind: "ledger", group: "Books" },
    { key: "T", label: "Trial Balance", kind: "trial", group: "Books" },
    { key: "P", label: "Profit & Loss A/c", kind: "pl", group: "Books" },
    { key: "B", label: "Balance Sheet", kind: "bs", group: "Books" },
    { key: "S", label: "Stock Summary", kind: "stock", group: "Inventory" },
    { key: "E", label: "Batch Summary", kind: "batch", group: "Inventory" },
    { key: "Q", label: "Stock Reorder", kind: "reorder", group: "Inventory" },
    { key: "M", label: "Order Book", kind: "order_book", group: "Inventory" },
    { key: "G", label: "GST Summary", kind: "gst", group: "GST" },
    { key: "O", label: "GST Sales Register", kind: "gst_sales", group: "GST" },
    { key: "I", label: "GST Purchase Register", kind: "gst_purchase", group: "GST" },
    { key: "C", label: "GST Credit Note Register", kind: "gst_credit_note", group: "GST" },
    { key: "N", label: "GST Debit Note Register", kind: "gst_debit_note", group: "GST" },
    { key: "H", label: "HSN Summary", kind: "hsn", group: "GST" },
    { key: "F", label: "GSTR-1 Working File", kind: "gstr1", group: "GST" },
    { key: "U", label: "GSTR-3B Summary", kind: "gstr3b", group: "GST" },
    { key: "W", label: "e-Invoice / e-Way Bill", kind: "einvoice", group: "GST" },
    { key: "V", label: "Exception Report", kind: "exceptions", group: "GST" },
    { key: "R", label: "Receivables", kind: "receivables", group: "Parties & Banking" },
    { key: "Y", label: "Payables", kind: "payables", group: "Parties & Banking" },
    { key: "K", label: "Bank Reconciliation", kind: "bank_recon", group: "Parties & Banking" },
    { key: "X", label: "Books Health Check", kind: "health", group: "Control" },
    { key: "A", label: "Audit Log", kind: "audit", group: "Control" },
    { key: "J", label: "Cost Centre Summary", kind: "cc_summary", group: "Control" },
    { key: "Z", label: "Cost Centre Allocation", kind: "cc_allocation", group: "Control" },
  ];
  const filtered = query
    ? items.filter((it) => it.label.toLowerCase().includes(query))
    : items;
  const menuRef = useScrollSel<HTMLUListElement>(sel, "li.menu-item", q);
  const groups: { name: string; rows: { it: (typeof items)[number]; idx: number }[] }[] = [];
  filtered.forEach((it, idx) => {
    let g = groups.find((x) => x.name === it.group);
    if (!g) {
      g = { name: it.group, rows: [] };
      groups.push(g);
    }
    g.rows.push({ it, idx });
  });

  useGlobalKeys(
    (e) => {
      if (kind !== null) return;
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        qRef.current?.focus();
        qRef.current?.select();
        return;
      }
      if (isTyping(e)) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, Math.max(filtered.length - 1, 0)));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if ((e.key === "Enter" || e.key === "Return")) {
        e.preventDefault();
        const pick = filtered[sel];
        if (pick) setKind(pick.kind);
      } else if (e.key === "Escape") {
        e.preventDefault();
        if (q) setQ("");
        else onBack();
      } else {
        const idx = items.findIndex((it) => it.key === e.key.toUpperCase());
        if (idx >= 0) {
          e.preventDefault();
          setQ("");
          setSel(idx);
          setKind(items[idx].kind);
        }
      }
    },
    [kind, sel, q, filtered]
  );

  const back = () => setKind(null);
  activeFy = years[fyIdx] ?? null;

  if (kind === "daybook") {
    return (
      <DayBook
        company={company}
        onBack={back}
        canModify={false}
        notify={notify}
        fail={fail}
        initialFrom={reportFrom(company)}
        initialTo={reportTo(company)}
      />
    );
  }
  if (kind === "ledger") return <LedgerReportView company={company} onBack={back} />;
  if (kind === "trial") return <TrialBalanceView company={company} onBack={back} />;
  if (kind === "pl") return <PLView company={company} onBack={back} />;
  if (kind === "bs") return <BSView company={company} onBack={back} />;
  if (kind === "stock") return <StockSummaryView company={company} onBack={back} />;
  if (kind === "batch") return <BatchSummaryView company={company} onBack={back} />;
  if (kind === "reorder") return <StockReorderView company={company} onBack={back} />;
  if (kind === "gst") return <GstSummaryView company={company} onBack={back} />;
  if (kind === "gst_sales") return <GstRegisterView company={company} kind="sales" onBack={back} />;
  if (kind === "gst_purchase") return <GstRegisterView company={company} kind="purchase" onBack={back} />;
  if (kind === "gst_credit_note") return <GstRegisterView company={company} kind="credit_note" onBack={back} />;
  if (kind === "gst_debit_note") return <GstRegisterView company={company} kind="debit_note" onBack={back} />;
  if (kind === "hsn") return <HsnView company={company} onBack={back} />;
  if (kind === "receivables") return <OutstandingView company={company} onBack={back} kind="receivable" />;
  if (kind === "payables") return <OutstandingView company={company} onBack={back} kind="payable" />;
  if (kind === "bank_recon") return <BankReconView company={company} onBack={back} />;
  if (kind === "audit") return <AuditView company={company} onBack={back} />;
  if (kind === "order_book") return <OrderBookView company={company} onBack={back} />;
  if (kind === "cc_summary") return <CostCentreSummaryView company={company} onBack={back} />;
  if (kind === "cc_allocation") return <CostCentreAllocationView company={company} onBack={back} />;
  if (kind === "gstr1") return <Gstr1View company={company} onBack={back} />;
  if (kind === "gstr3b") return <Gstr3bView company={company} onBack={back} />;
  if (kind === "einvoice") return <EInvoiceView company={company} onBack={back} />;
  if (kind === "exceptions") return <ExceptionView company={company} onBack={back} />;
  if (kind === "health") return <HealthCheckView company={company} onBack={back} />;

  return (
    <Screen
      title="Reports"
      hints={[
        { key: "↑↓", label: "Move" },
        { key: "Enter", label: "Open" },
        { key: "Ctrl+K", label: "Find" },
        { key: "Esc", label: "Back" },
      ]}
    >
      {years.length > 0 && (
        <div className="doc-head no-print">
          <div className="inline-field">
            <label>Fiscal Year</label>
            <select
              aria-label="Fiscal Year"
              value={fyIdx}
              onChange={(e) => setFyIdx(Number(e.target.value))}
              style={{ minWidth: 280 }}
            >
              {years.map((y, i) => (
                <option key={`${y.from}-${y.to}`} value={i}>
                  {y.label}
                </option>
              ))}
            </select>
          </div>
          <span className="plain">Reports open with this year&apos;s dates. You can change dates inside each report.</span>
        </div>
      )}
      <div className="menu-filter no-print">
        <input
          ref={qRef}
          type="text"
          autoComplete="off"
          spellCheck={false}
          value={q}
          onChange={(e) => setQ(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") {
              e.preventDefault();
              setSel((s) => Math.min(s + 1, Math.max(filtered.length - 1, 0)));
            } else if (e.key === "ArrowUp") {
              e.preventDefault();
              setSel((s) => Math.max(s - 1, 0));
            } else if ((e.key === "Enter" || e.key === "Return")) {
              e.preventDefault();
              const pick = filtered[sel];
              if (pick) setKind(pick.kind);
            } else if (e.key === "Escape") {
              e.preventDefault();
              if (q) setQ("");
              (e.target as HTMLInputElement).blur();
            }
          }}
          placeholder="Filter reports... (Ctrl+K)"
          aria-label="Filter reports"
        />
        {q && (
          <button
            className="small"
            onClick={() => {
              setQ("");
              qRef.current?.focus();
            }}
          >
            Clear
          </button>
        )}
      </div>
      <ul className="menu" role="listbox" aria-label="Reports" ref={menuRef}>
        {groups.map((g) => (
          <Fragment key={g.name}>
            <li className="menu-group" role="presentation">
              {g.name}
            </li>
            {g.rows.map(({ it, idx }) => (
              <li
                key={it.key}
                role="option"
                aria-selected={idx === sel}
                tabIndex={0}
                className={"menu-item" + (idx === sel ? " sel" : "")}
                onFocus={() => setSel(idx)}
                onClick={() => {
                  setSel(idx);
                  setKind(it.kind);
                }}
                onKeyDown={(e) => {
                  if (e.key === " ") {
                    e.preventDefault();
                    setSel(idx);
                    setKind(it.kind);
                  }
                }}
              >
                <span className="key">{it.key}</span>
                <span>{it.label}</span>
              </li>
            ))}
          </Fragment>
        ))}
        {filtered.length === 0 && (
          <li className="menu-empty" role="presentation">
            No report matches &quot;{q.trim()}&quot;.
          </li>
        )}
      </ul>
    </Screen>
  );
}

// ---------------- Day helpers ----------------

function AsOnHead({
  asOn,
  setAsOn,
  onPrint,
}: {
  asOn: string;
  setAsOn: (v: string) => void;
  onPrint?: () => void;
}) {
  return (
    <div className="doc-head no-print">
      <div className="inline-field">
        <label>As on</label>
        <DateInput aria-label="As on" value={asOn} onChange={setAsOn} />
      </div>
      <button onClick={onPrint ?? (() => window.print())}>Print / PDF</button>
    </div>
  );
}

function RangeHead({
  from,
  to,
  setFrom,
  setTo,
}: {
  from: string;
  to: string;
  setFrom: (v: string) => void;
  setTo: (v: string) => void;
}) {
  return (
    <div className="doc-head no-print">
      <div className="inline-field">
        <label>From</label>
        <DateInput aria-label="From" value={from} onChange={setFrom} />
      </div>
      <div className="inline-field">
        <label>To</label>
        <DateInput aria-label="To" value={to} onChange={setTo} />
      </div>
      <button onClick={() => window.print()}>Print / PDF</button>
    </div>
  );
}

// ---------------- Trial Balance ----------------

function csvAmt(paise: number): string {
  return (paise / 100).toFixed(2);
}

function safeStem(text: string): string {
  const s = text
    .replace(/[^A-Za-z0-9_-]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 60);
  return s || "report";
}

function CsvExport({
  fileStem,
  header,
  rows,
}: {
  fileStem: string;
  header: string[];
  rows: string[][];
}) {
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState(false);
  const [pdfBusy, setPdfBusy] = useState(false);
  const run = useCallback(async () => {
    if (busy) return;
    setBusy(true);
    setMsg("");
    try {
      const folder = await chooseExportFolder();
      if (folder === null) return;
      const path = await api.exportCsv(fileStem, header, rows, folder ?? null);
      setMsg(`CSV saved: ${path}`);
    } catch (e) {
      setMsg(errMsg(e));
    } finally {
      setBusy(false);
    }
  }, [busy, fileStem, header, rows]);
  const runPdf = useCallback(async () => {
    if (pdfBusy) return;
    setPdfBusy(true);
    setMsg("");
    try {
      const path = await saveScreenPdf(fileStem);
      if (path) setMsg(`PDF saved: ${path}`);
    } catch (e) {
      setMsg(errMsg(e));
    } finally {
      setPdfBusy(false);
    }
  }, [pdfBusy, fileStem]);
  useGlobalKeys(
    (e) => {
      if (isTyping(e)) return;
      if (e.key.toLowerCase() === "x" && !e.ctrlKey && !e.altKey && !e.metaKey) {
        e.preventDefault();
        void run();
      }
    },
    [run]
  );
  return (
    <div className="no-print" style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
      <button onClick={() => void run()} disabled={busy}>
        Export CSV (X)
      </button>
      <button onClick={() => void runPdf()} disabled={pdfBusy}>
        Save PDF
      </button>
      {msg && (
        <span className="plain" style={{ fontSize: 12 }}>
          {msg}
        </span>
      )}
    </div>
  );
}


function TrialBalanceView({ company, onBack }: ViewProps) {
  const [asOn, setAsOn] = useState(reportTo(company));
  const [data, setData] = useState<TrialBalance | null>(null);
  const [err, setErr] = useState("");
  useEscapeBack(onBack);

  useEffect(() => {
    let cancelled = false;
    api
      .trialBalance(company.id, asOn)
      .then((d) => {
        if (!cancelled) {
          setData(d);
          setErr("");
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(errMsg(e));
          setData(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, asOn]);

  return (
    <Screen title="Trial Balance" hints={[{ key: "Esc", label: "Back" }]}>
      <AsOnHead asOn={asOn} setAsOn={setAsOn} />
      {data && (
        <div className="row no-print" style={{ marginBottom: 8 }}>
          <CsvExport
            fileStem={`trial-balance-${data.as_on}`}
            header={["Group", "Ledger", "Debit", "Credit"]}
            rows={data.rows.map((r) => [r.group_name, r.ledger_name, csvAmt(r.debit), csvAmt(r.credit)])}
          />
        </div>
      )}
      {err && <div className="formerror">{err}</div>}
      {data && (
        <>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Group</th>
                  <th>Ledger</th>
                  <th className="num">Debit</th>
                  <th className="num">Credit</th>
                </tr>
              </thead>
              <tbody>
                {data.rows.map((r, i) => (
                  <tr key={i}>
                    <td>{r.group_name}</td>
                    <td>{r.ledger_name}</td>
                    <td className="num">{r.debit ? formatPaise(r.debit, company.currency) : ""}</td>
                    <td className="num">{r.credit ? formatPaise(r.credit, company.currency) : ""}</td>
                  </tr>
                ))}
                <tr className="total">
                  <td colSpan={2}>Total</td>
                  <td className="num">{formatPaise(data.total_debit, company.currency)}</td>
                  <td className="num">{formatPaise(data.total_credit, company.currency)}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div className="state-msg">
            Ledger balances only. Closing stock is derived from inventory vouchers and appears in
            the Stock Summary and Balance Sheet. Any opening mismatch (for example opening stock,
            which is not posted to a ledger) appears as Difference in Opening Balances.{" "}
            {data.total_debit === data.total_credit ? "Total Dr = Total Cr." : "Out of balance!"}
          </div>
        </>
      )}
      {!data && !err && <Loading />}
    </Screen>
  );
}

// ---------------- Profit & Loss ----------------

function TAccount({ title, side, currency }: { title: string; side: PLSide; currency: string }) {
  return (
    <div style={{ marginBottom: 18 }}>
      <h4 style={{ margin: "6px 0", color: "var(--peacock)" }}>{title}</h4>
      <div className="taccount">
        <table className="grid">
          <thead>
            <tr>
              <th>Debit</th>
              <th className="num">Amount</th>
            </tr>
          </thead>
          <tbody>
            {side.debit.map((l, i) => (
              <tr key={i}>
                <td>{l.label}</td>
                <td className="num">{formatPaise(l.amount, currency)}</td>
              </tr>
            ))}
            <tr className="total">
              <td>Total</td>
              <td className="num">{formatPaise(side.debit_total, currency)}</td>
            </tr>
          </tbody>
        </table>
        <table className="grid">
          <thead>
            <tr>
              <th>Credit</th>
              <th className="num">Amount</th>
            </tr>
          </thead>
          <tbody>
            {side.credit.map((l, i) => (
              <tr key={i}>
                <td>{l.label}</td>
                <td className="num">{formatPaise(l.amount, currency)}</td>
              </tr>
            ))}
            <tr className="total">
              <td>Total</td>
              <td className="num">{formatPaise(side.credit_total, currency)}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  );
}

function PLView({ company, onBack }: ViewProps) {
  const [from, setFrom] = useState(reportFrom(company));
  const [to, setTo] = useState(reportTo(company));
  const [data, setData] = useState<ProfitAndLoss | null>(null);
  const [err, setErr] = useState("");
  useEscapeBack(onBack);

  useEffect(() => {
    let cancelled = false;
    api
      .profitAndLoss(company.id, from, to)
      .then((d) => {
        if (!cancelled) {
          setData(d);
          setErr("");
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(errMsg(e));
          setData(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, from, to]);

  return (
    <Screen title="Profit & Loss A/c" hints={[{ key: "Esc", label: "Back" }]}>
      <RangeHead from={from} to={to} setFrom={setFrom} setTo={setTo} />
      {data && (
        <div className="row no-print" style={{ marginBottom: 8 }}>
          <CsvExport
            fileStem={`profit-and-loss-${from}-to-${to}`}
            header={["Section", "Particulars", "Amount"]}
            rows={[
              ...data.trading.debit.map((l) => ["Trading Debit", l.label, csvAmt(l.amount)]),
              ...data.trading.credit.map((l) => ["Trading Credit", l.label, csvAmt(l.amount)]),
              ["Trading Debit Total", "Total", csvAmt(data.trading.debit_total)],
              ["Trading Credit Total", "Total", csvAmt(data.trading.credit_total)],
              ...data.pnl.debit.map((l) => ["P&L Debit", l.label, csvAmt(l.amount)]),
              ...data.pnl.credit.map((l) => ["P&L Credit", l.label, csvAmt(l.amount)]),
              ["P&L Debit Total", "Total", csvAmt(data.pnl.debit_total)],
              ["P&L Credit Total", "Total", csvAmt(data.pnl.credit_total)],
              ["Summary", "Gross Profit", csvAmt(data.gross_profit)],
              ["Summary", "Net Profit", csvAmt(data.net_profit)],
            ]}
          />
        </div>
      )}
      {err && <div className="formerror">{err}</div>}
      {data && (
        <>
          <TAccount title="Trading Account" side={data.trading} currency={company.currency} />
          <TAccount title="Profit & Loss Account" side={data.pnl} currency={company.currency} />
          <div className="summary-chips">
            <span>
              Sales: <b>{formatPaise(data.sales, company.currency)}</b>
            </span>
            <span>
              COGS (Opening {formatPaise(data.opening_stock, company.currency)} + Purchases{" "}
              {formatPaise(data.purchases, company.currency)} - Closing{" "}
              {formatPaise(data.closing_stock, company.currency)}):{" "}
              <b>
                {formatPaise(
                  data.opening_stock + data.purchases - data.closing_stock,
                  company.currency
                )}
              </b>
            </span>
            <span>
              Gross Profit: <b>{formatPaise(data.gross_profit, company.currency)}</b>
            </span>
            <span>
              Net {data.net_profit >= 0 ? "Profit" : "Loss"}:{" "}
              <b>{formatPaise(Math.abs(data.net_profit), company.currency)}</b>
            </span>
          </div>
        </>
      )}
      {!data && !err && <Loading />}
    </Screen>
  );
}

// ---------------- Balance Sheet ----------------

function BSColumn({
  title,
  groups,
  total,
  currency,
}: {
  title: string;
  groups: BSGroup[];
  total: number;
  currency: string;
}) {
  return (
    <div className="bs-col">
      <h4>{title}</h4>
      {groups.map((g) => (
        <div key={g.group_name} style={{ marginBottom: 8 }}>
          <div className="bs-line" style={{ paddingLeft: 0, color: "var(--peacock-soft)" }}>
            <span>{g.group_name}</span>
            <span>{formatPaise(g.total, currency)}</span>
          </div>
          {g.lines.map((l, i) => (
            <div className="bs-line" key={i}>
              <span>{l.label}</span>
              <span>{formatPaise(l.amount, currency)}</span>
            </div>
          ))}
        </div>
      ))}
      <table className="grid">
        <tbody>
          <tr className="total">
            <td>Total</td>
            <td className="num">{formatPaise(total, currency)}</td>
          </tr>
        </tbody>
      </table>
    </div>
  );
}

function BSView({ company, onBack }: ViewProps) {
  const [asOn, setAsOn] = useState(reportTo(company));
  const [data, setData] = useState<BalanceSheet | null>(null);
  const [err, setErr] = useState("");
  useEscapeBack(onBack);

  useEffect(() => {
    let cancelled = false;
    api
      .balanceSheet(company.id, asOn)
      .then((d) => {
        if (!cancelled) {
          setData(d);
          setErr("");
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(errMsg(e));
          setData(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, asOn]);

  return (
    <Screen title="Balance Sheet" hints={[{ key: "Esc", label: "Back" }]}>
      <AsOnHead asOn={asOn} setAsOn={setAsOn} />
      {data && (
        <div className="row no-print" style={{ marginBottom: 8 }}>
          <CsvExport
            fileStem={`balance-sheet-${data.as_on}`}
            header={["Side", "Group", "Ledger", "Amount"]}
            rows={[
              ...data.liabilities.flatMap((g) => [
                ["Liability", g.group_name, "", csvAmt(g.total)],
                ...g.lines.map((l) => ["Liability", g.group_name, l.label, csvAmt(l.amount)]),
              ]),
              ["Liability", "Total", "", csvAmt(data.total_liabilities)],
              ...data.assets.flatMap((g) => [
                ["Asset", g.group_name, "", csvAmt(g.total)],
                ...g.lines.map((l) => ["Asset", g.group_name, l.label, csvAmt(l.amount)]),
              ]),
              ["Asset", "Total", "", csvAmt(data.total_assets)],
            ]}
          />
        </div>
      )}
      {err && <div className="formerror">{err}</div>}
      {data && (
        <>
          <div className="cols2">
            <BSColumn
              title="Liabilities & Capital"
              groups={data.liabilities}
              total={data.total_liabilities}
              currency={company.currency}
            />
            <BSColumn
              title="Assets"
              groups={data.assets}
              total={data.total_assets}
              currency={company.currency}
            />
          </div>
          <div className="summary-chips">
            <span>
              Net {data.net_profit >= 0 ? "Profit" : "Loss"} for the period:{" "}
              <b>{formatPaise(Math.abs(data.net_profit), company.currency)}</b>
            </span>
            <span className={data.total_assets === data.total_liabilities ? "pos" : "neg"}>
              {data.total_assets === data.total_liabilities
                ? "Balance Sheet tallies"
                : "Balance Sheet does not tally"}
            </span>
          </div>
        </>
      )}
      {!data && !err && <Loading />}
    </Screen>
  );
}

// ---------------- Stock Summary ----------------

function StockSummaryView({ company, onBack }: ViewProps) {
  const [asOn, setAsOn] = useState(reportTo(company));
  const [data, setData] = useState<StockSummary | null>(null);
  const [err, setErr] = useState("");
  useEscapeBack(onBack);

  useEffect(() => {
    let cancelled = false;
    api
      .stockSummary(company.id, asOn)
      .then((d) => {
        if (!cancelled) {
          setData(d);
          setErr("");
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(errMsg(e));
          setData(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, asOn]);

  return (
    <Screen title="Stock Summary" hints={[{ key: "Esc", label: "Back" }]}>
      <AsOnHead asOn={asOn} setAsOn={setAsOn} />
      {data && (
        <div className="row no-print" style={{ marginBottom: 8 }}>
          <CsvExport
            fileStem={`stock-summary-${data.as_on}`}
            header={[
              "Stock Item",
              "Unit",
              "Opening Qty",
              "Opening Value",
              "In Qty",
              "In Value",
              "Out Qty",
              "Out Value",
              "Closing Qty",
              "Closing Rate",
              "Closing Value",
              "Negative",
            ]}
            rows={data.rows.map((r) => [
              r.name,
              r.unit_name,
              String(r.opening_qty),
              csvAmt(r.opening_value),
              String(r.in_qty),
              csvAmt(r.in_value),
              String(r.out_qty),
              csvAmt(r.out_value),
              String(r.closing_qty),
              csvAmt(r.closing_rate),
              csvAmt(r.closing_value),
              r.negative ? "Yes" : "",
            ])}
          />
        </div>
      )}
      {err && <div className="formerror">{err}</div>}
      {data && (
        <>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Stock Item</th>
                  <th>Unit</th>
                  <th className="num">Opening Qty</th>
                  <th className="num">Inwards</th>
                  <th className="num">Outwards</th>
                  <th className="num">Closing Qty</th>
                  <th className="num">Rate</th>
                  <th className="num">Closing Value</th>
                </tr>
              </thead>
              <tbody>
                {data.rows.map((r) => (
                  <tr key={r.item_id} className={r.negative ? "negative" : ""}>
                    <td>
                      {r.name} <span className="plain">({r.group_name})</span>
                    </td>
                    <td>{r.unit_name}</td>
                    <td className="num">{formatQty(r.opening_qty, r.unit_decimals)}</td>
                    <td className="num">{formatQty(r.in_qty, r.unit_decimals)}</td>
                    <td className="num">{formatQty(r.out_qty, r.unit_decimals)}</td>
                    <td className="num">
                      {formatQty(r.closing_qty, r.unit_decimals)}
                      {r.negative && <b> Negative</b>}
                    </td>
                    <td className="num">{formatPaise(r.closing_rate, company.currency)}</td>
                    <td className="num">{formatPaise(r.closing_value, company.currency)}</td>
                  </tr>
                ))}
                {data.rows.length === 0 && (
                  <tr>
                    <td colSpan={8} className="plain">
                      No stock items.
                    </td>
                  </tr>
                )}
                <tr className="total">
                  <td colSpan={7}>Total Closing Stock (FIFO)</td>
                  <td className="num">{formatPaise(data.total_closing_value, company.currency)}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div className="summary-chips">
            <span>
              Opening value: <b>{formatPaise(data.total_opening_value, company.currency)}</b>
            </span>
            <span>
              Inwards: <b>{formatPaise(data.total_in_value, company.currency)}</b>
            </span>
            <span>
              Outwards (COGS): <b>{formatPaise(data.total_out_value, company.currency)}</b>
            </span>
            <span>
              Closing value: <b>{formatPaise(data.total_closing_value, company.currency)}</b>
            </span>
            <span className={data.rows.some((r) => r.negative) ? "neg" : ""}>
              Negative items: <b>{data.rows.filter((r) => r.negative).length}</b>
            </span>
          </div>
        </>
      )}
      {!data && !err && <Loading />}
    </Screen>
  );
}

function BatchSummaryView({ company, onBack }: ViewProps) {
  const [asOn, setAsOn] = useState(reportTo(company));
  const [data, setData] = useState<BatchSummary | null>(null);
  const [err, setErr] = useState("");
  useEscapeBack(onBack);

  useEffect(() => {
    let cancelled = false;
    api
      .batchSummary(company.id, asOn)
      .then((d) => {
        if (!cancelled) {
          setData(d);
          setErr("");
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(errMsg(e));
          setData(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, asOn]);

  return (
    <Screen title="Batch Summary" hints={[{ key: "Esc", label: "Back" }]}>
      <AsOnHead asOn={asOn} setAsOn={setAsOn} />
      {data && (
        <div className="row no-print" style={{ marginBottom: 8 }}>
          <CsvExport
            fileStem={`batch-summary-${data.as_on}`}
            header={[
              "Stock Item", "Unit", "Batch", "Expiry", "Opening Qty", "In Qty", "Out Qty",
              "Closing Qty", "Closing Rate", "Closing Value", "Expired",
            ]}
            rows={data.rows.map((r) => [
              r.item_name, r.unit_name, r.batch_no, r.expiry_date, String(r.opening_qty),
              String(r.in_qty), String(r.out_qty), String(r.closing_qty),
              csvAmt(r.closing_rate), csvAmt(r.closing_value), r.expired ? "Yes" : "",
            ])}
          />
        </div>
      )}
      {err && <div className="formerror">{err}</div>}
      {data && (
        <>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Stock Item</th>
                  <th>Batch</th>
                  <th>Expiry</th>
                  <th className="num">Opening Qty</th>
                  <th className="num">Inwards</th>
                  <th className="num">Outwards</th>
                  <th className="num">Closing Qty</th>
                  <th className="num">Rate</th>
                  <th className="num">Closing Value</th>
                </tr>
              </thead>
              <tbody>
                {data.rows.map((r, i) => (
                  <tr key={`${r.item_id}:${r.batch_no}:${r.expiry_date}:${i}`} className={r.expired ? "negative" : ""}>
                    <td>{r.item_name}</td>
                    <td>{r.batch_no || "—"}</td>
                    <td>{r.expiry_date ? formatDate(r.expiry_date) : "—"}{r.expired && <b> Expired</b>}</td>
                    <td className="num">{formatQty(r.opening_qty, r.unit_decimals)}</td>
                    <td className="num">{formatQty(r.in_qty, r.unit_decimals)}</td>
                    <td className="num">{formatQty(r.out_qty, r.unit_decimals)}</td>
                    <td className="num">{formatQty(r.closing_qty, r.unit_decimals)} {r.unit_name}</td>
                    <td className="num">{formatPaise(r.closing_rate, company.currency)}</td>
                    <td className="num">{formatPaise(r.closing_value, company.currency)}</td>
                  </tr>
                ))}
                {data.rows.length === 0 && (
                  <tr>
                    <td colSpan={9} className="plain">
                      No batch-wise stock items have stock movements.
                    </td>
                  </tr>
                )}
                <tr className="total">
                  <td colSpan={8}>Total Batch Closing Value</td>
                  <td className="num">{formatPaise(data.total_closing_value, company.currency)}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div className="state-msg">
            Batch-wise items only. Sales consume the earliest expiry first (FEFO). Empty expiry sorts last.
          </div>
        </>
      )}
      {!data && !err && <Loading />}
    </Screen>
  );
}

function StockReorderView({ company, onBack }: ViewProps) {
  const [asOn, setAsOn] = useState(reportTo(company));
  const [data, setData] = useState<StockReorder | null>(null);
  const [err, setErr] = useState("");
  useEscapeBack(onBack);

  useEffect(() => {
    let cancelled = false;
    api
      .stockReorder(company.id, asOn)
      .then((d) => {
        if (!cancelled) {
          setData(d);
          setErr("");
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(errMsg(e));
          setData(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, asOn]);

  return (
    <Screen title="Stock Reorder" hints={[{ key: "Esc", label: "Back" }]}>
      <AsOnHead asOn={asOn} setAsOn={setAsOn} />
      {err && <div className="formerror">{err}</div>}
      {data && (
        <>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Stock Item</th>
                  <th>Group</th>
                  <th className="num">Closing Qty</th>
                  <th className="num">Reorder Level</th>
                  <th className="num">Shortage</th>
                  <th className="num">Closing Value</th>
                </tr>
              </thead>
              <tbody>
                {data.rows.map((r) => (
                  <tr key={r.item_id} className={r.negative ? "negative" : ""}>
                    <td>{r.name}{r.negative && <b> Negative</b>}</td>
                    <td>{r.group_name}</td>
                    <td className="num">{formatQty(r.closing_qty, r.unit_decimals)} {r.unit_name}</td>
                    <td className="num">{formatQty(r.reorder_level, r.unit_decimals)}</td>
                    <td className="num">{formatQty(r.shortage, r.unit_decimals)}</td>
                    <td className="num">{formatPaise(r.closing_value, company.currency)}</td>
                  </tr>
                ))}
                {data.rows.length === 0 && (
                  <tr>
                    <td colSpan={6} className="plain">
                      No item is at or below its reorder level.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
          <div className="state-msg">
            Lists items with a reorder level when closing stock is at or below it. Set the level on the stock item.
          </div>
        </>
      )}
      {!data && !err && <Loading />}
    </Screen>
  );
}

// ---------------- Ledger report ----------------

function LedgerReportView({ company, onBack }: ViewProps) {
  const [ledgers, setLedgers] = useState<Ledger[]>([]);
  const [ledgerId, setLedgerId] = useState<number | null>(null);
  const [from, setFrom] = useState(reportFrom(company));
  const [to, setTo] = useState(reportTo(company));
  const [report, setReport] = useState<LedgerReport | null>(null);
  const [err, setErr] = useState("");
  const [statement, setStatement] = useState<PartyStatement | null>(null);
  const [statementBusy, setStatementBusy] = useState(false);

  async function openStatement() {
    if (ledgerId == null || statementBusy) return;
    setStatementBusy(true);
    setErr("");
    try {
      setStatement(await api.partyStatement(company.id, ledgerId, from, to));
    } catch (e) {
      setErr(errMsg(e));
    } finally {
      setStatementBusy(false);
    }
  }

  useGlobalKeys(
    (e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        if (statement) setStatement(null);
        else onBack();
        return;
      }
      if (statement || isTyping(e)) return;
      if (e.key.toLowerCase() === "s") {
        e.preventDefault();
        void openStatement();
      }
    },
    [statement, ledgerId, from, to, onBack, statementBusy]
  );

  useEffect(() => {
    api
      .listLedgers(company.id)
      .then((ls) => {
        setLedgers(ls);
        if (ls.length > 0) setLedgerId((prev) => prev ?? ls[0].id);
      })
      .catch((e) => setErr(errMsg(e)));
  }, [company.id]);

  useEffect(() => {
    if (ledgerId == null) {
      setReport(null);
      return;
    }
    let cancelled = false;
    api
      .ledgerReport(company.id, ledgerId, from, to)
      .then((r) => {
        if (!cancelled) {
          setReport(r);
          setErr("");
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(errMsg(e));
          setReport(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, ledgerId, from, to]);

  const options = ledgers.map((l) => ({ id: l.id, label: l.name, sub: l.group_name }));

  if (statement) {
    return (
      <StatementView
        company={company}
        statement={statement}
        onBack={() => setStatement(null)}
      />
    );
  }

  return (
    <Screen
      title="Ledger"
      hints={[
        { key: "S", label: "Party Statement" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <div className="doc-head no-print">
        <div className="inline-field">
          <label>Ledger</label>
          <Combobox
            options={options}
            value={ledgerId}
            onChange={setLedgerId}
            placeholder="Type ledger name..."
          />
        </div>
        <div className="inline-field">
          <label>From</label>
          <DateInput aria-label="From" value={from} onChange={setFrom} />
        </div>
        <div className="inline-field">
          <label>To</label>
          <DateInput aria-label="To" value={to} onChange={setTo} />
        </div>
        {report && (
          <CsvExport
            fileStem={`ledger-${safeStem(report.ledger_name)}-${report.from}-to-${report.to}`}
            header={["Date", "Particulars", "Voucher", "Debit", "Credit", "Balance"]}
            rows={[
              ["", "Opening Balance", "", "", "", csvAmt(report.opening_balance)],
              ...report.rows.map((r) => [
                r.date,
                r.particulars,
                `${voucherTitle(r.voucher_type)} #${r.voucher_no}`,
                r.amount > 0 ? csvAmt(r.amount) : "",
                r.amount < 0 ? csvAmt(-r.amount) : "",
                csvAmt(r.balance),
              ]),
              ["", "Closing Balance", "", "", "", csvAmt(report.closing_balance)],
            ]}
          />
        )}
        <button
          onClick={() => void openStatement()}
          disabled={!ledgerId || statementBusy}
        >
          Statement (S)
        </button>
        <button onClick={() => window.print()}>Print / PDF</button>
      </div>
      {err && <div className="formerror">{err}</div>}
      {ledgers.length === 0 && !err && (
        <div className="state-msg">No ledgers yet. Create ledgers from Masters first.</div>
      )}
      {report && (
        <>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Date</th>
                  <th>Particulars</th>
                  <th>Voucher</th>
                  <th className="num">Debit</th>
                  <th className="num">Credit</th>
                  <th className="num">Balance</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td colSpan={5} className="plain">
                    Opening Balance
                  </td>
                  <td className="num">{drCr(report.opening_balance, company.currency)}</td>
                </tr>
                {report.rows.map((r, i) => (
                  <tr key={`${r.voucher_id}-${i}`}>
                    <td>{formatDate(r.date)}</td>
                    <td>{r.particulars}</td>
                    <td>
                      {voucherTitle(r.voucher_type)} #{r.voucher_no}
                    </td>
                    <td className="num">{r.amount > 0 ? formatPaise(r.amount, company.currency) : ""}</td>
                    <td className="num">{r.amount < 0 ? formatPaise(-r.amount, company.currency) : ""}</td>
                    <td className="num">{drCr(r.balance, company.currency)}</td>
                  </tr>
                ))}
                <tr className="total">
                  <td colSpan={5}>Closing Balance</td>
                  <td className="num">{drCr(report.closing_balance, company.currency)}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div className="summary-chips">
            <span>
              {report.ledger_name} <span className="plain">({report.group_name})</span>
            </span>
            <span>
              Entries: <b>{report.rows.length}</b>
            </span>
          </div>
        </>
      )}
      {!report && !err && ledgers.length > 0 && <Loading />}
    </Screen>
  );
}

// ---------------- GST Summary ----------------

function netLabel(v: number): string {
  if (v > 0) return "Payable";
  if (v < 0) return "Credit";
  return "Nil";
}

function RateTable({ rows, currency }: { rows: GstSummary["outward_rates"]; currency: string }) {
  return (
    <table className="grid">
      <thead>
        <tr>
          <th>Rate</th>
          <th className="num">Taxable</th>
          <th className="num">CGST</th>
          <th className="num">SGST</th>
          <th className="num">IGST</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => (
          <tr key={r.gst_rate}>
            <td>{r.gst_rate}%</td>
            <td className="num">{formatPaise(r.taxable, currency)}</td>
            <td className="num">{formatPaise(r.cgst, currency)}</td>
            <td className="num">{formatPaise(r.sgst, currency)}</td>
            <td className="num">{formatPaise(r.igst, currency)}</td>
          </tr>
        ))}
        {rows.length === 0 && (
          <tr>
            <td colSpan={5} className="plain">
              No items in this period.
            </td>
          </tr>
        )}
      </tbody>
    </table>
  );
}

function GstSummaryView({ company, onBack }: ViewProps) {
  const [from, setFrom] = useState(reportFrom(company));
  const [to, setTo] = useState(reportTo(company));
  const [data, setData] = useState<GstSummary | null>(null);
  const [err, setErr] = useState("");
  useEscapeBack(onBack);

  useEffect(() => {
    let cancelled = false;
    api
      .gstSummary(company.id, from, to)
      .then((d) => {
        if (!cancelled) {
          setData(d);
          setErr("");
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(errMsg(e));
          setData(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, from, to]);

  const cur = company.currency;
  return (
    <Screen title="GST Summary" hints={[{ key: "Esc", label: "Back" }]}>
      <RangeHead from={from} to={to} setFrom={setFrom} setTo={setTo} />
      {data && (
        <div className="row no-print" style={{ marginBottom: 8 }}>
          <CsvExport
            fileStem={`gst-summary-${from}-to-${to}`}
            header={["Particulars", "Invoices", "Taxable", "CGST", "SGST", "IGST"]}
            rows={[
              [
                "Outward supplies (Sales)",
                String(data.outward.invoices),
                csvAmt(data.outward.taxable),
                csvAmt(data.outward.cgst),
                csvAmt(data.outward.sgst),
                csvAmt(data.outward.igst),
              ],
              [
                "Less: Credit Notes (Sales Returns)",
                String(data.outward_returns.invoices),
                csvAmt(data.outward_returns.taxable),
                csvAmt(data.outward_returns.cgst),
                csvAmt(data.outward_returns.sgst),
                csvAmt(data.outward_returns.igst),
              ],
              [
                "Inward supplies (Purchases)",
                String(data.inward.invoices),
                csvAmt(data.inward.taxable),
                csvAmt(data.inward.cgst),
                csvAmt(data.inward.sgst),
                csvAmt(data.inward.igst),
              ],
              [
                "Less: Debit Notes (Purchase Returns)",
                String(data.inward_returns.invoices),
                csvAmt(data.inward_returns.taxable),
                csvAmt(data.inward_returns.cgst),
                csvAmt(data.inward_returns.sgst),
                csvAmt(data.inward_returns.igst),
              ],
              ["Net CGST", "", "", csvAmt(data.net_cgst), "", ""],
              ["Net SGST", "", "", "", csvAmt(data.net_sgst), ""],
              ["Net IGST", "", "", "", "", csvAmt(data.net_igst)],
            ]}
          />
        </div>
      )}
      {err && <div className="formerror">{err}</div>}
      {data && (
        <>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Particulars</th>
                  <th className="num">Invoices</th>
                  <th className="num">Taxable Value</th>
                  <th className="num">CGST</th>
                  <th className="num">SGST</th>
                  <th className="num">IGST</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td>Outward supplies (Sales)</td>
                  <td className="num">{data.outward.invoices}</td>
                  <td className="num">{formatPaise(data.outward.taxable, cur)}</td>
                  <td className="num">{formatPaise(data.outward.cgst, cur)}</td>
                  <td className="num">{formatPaise(data.outward.sgst, cur)}</td>
                  <td className="num">{formatPaise(data.outward.igst, cur)}</td>
                </tr>
                <tr>
                  <td>Less: Credit Notes (Sales Returns)</td>
                  <td className="num">{data.outward_returns.invoices}</td>
                  <td className="num">{formatPaise(data.outward_returns.taxable, cur)}</td>
                  <td className="num">{formatPaise(data.outward_returns.cgst, cur)}</td>
                  <td className="num">{formatPaise(data.outward_returns.sgst, cur)}</td>
                  <td className="num">{formatPaise(data.outward_returns.igst, cur)}</td>
                </tr>
                <tr>
                  <td>Inward supplies (Purchases)</td>
                  <td className="num">{data.inward.invoices}</td>
                  <td className="num">{formatPaise(data.inward.taxable, cur)}</td>
                  <td className="num">{formatPaise(data.inward.cgst, cur)}</td>
                  <td className="num">{formatPaise(data.inward.sgst, cur)}</td>
                  <td className="num">{formatPaise(data.inward.igst, cur)}</td>
                </tr>
                <tr>
                  <td>Less: Debit Notes (Purchase Returns)</td>
                  <td className="num">{data.inward_returns.invoices}</td>
                  <td className="num">{formatPaise(data.inward_returns.taxable, cur)}</td>
                  <td className="num">{formatPaise(data.inward_returns.cgst, cur)}</td>
                  <td className="num">{formatPaise(data.inward_returns.sgst, cur)}</td>
                  <td className="num">{formatPaise(data.inward_returns.igst, cur)}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div className="summary-chips">
            <span>
              Net CGST: <b>{formatPaise(Math.abs(data.net_cgst), cur)}</b> {netLabel(data.net_cgst)}
            </span>
            <span>
              Net SGST: <b>{formatPaise(Math.abs(data.net_sgst), cur)}</b> {netLabel(data.net_sgst)}
            </span>
            <span>
              Net IGST: <b>{formatPaise(Math.abs(data.net_igst), cur)}</b> {netLabel(data.net_igst)}
            </span>
          </div>
          <h4 style={{ margin: "14px 0 6px", color: "var(--peacock)" }}>Outward supplies by rate</h4>
          <div className="table-wrap">
            <RateTable rows={data.outward_rates} currency={cur} />
          </div>
          <h4 style={{ margin: "14px 0 6px", color: "var(--peacock)" }}>Inward supplies by rate</h4>
          <div className="table-wrap">
            <RateTable rows={data.inward_rates} currency={cur} />
          </div>
          <div className="state-msg">
            GST is computed from stock item rates and party state. Outward = sales less credit
            notes. Inward = purchases less debit notes. Negative net values are input credit.
            CGST/SGST appear for same-state parties; IGST appears for other-state parties.
          </div>
        </>
      )}
      {!data && !err && <Loading />}
    </Screen>
  );
}

// ---------------- GST Register ----------------

function GstRegisterView({
  company,
  kind,
  onBack,
}: ViewProps & { kind: GstKind }) {
  const [from, setFrom] = useState(reportFrom(company));
  const [to, setTo] = useState(reportTo(company));
  const [data, setData] = useState<GstRegister | null>(null);
  const [err, setErr] = useState("");
  useEscapeBack(onBack);

  useEffect(() => {
    let cancelled = false;
    api
      .gstRegister(company.id, from, to, kind)
      .then((d) => {
        if (!cancelled) {
          setData(d);
          setErr("");
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(errMsg(e));
          setData(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, from, to, kind]);

  const cur = company.currency;
  const title =
    kind === "sales"
      ? "GST Sales Register"
      : kind === "purchase"
        ? "GST Purchase Register"
        : kind === "credit_note"
          ? "GST Credit Note Register"
          : "GST Debit Note Register";
  const emptyWord =
    kind === "sales"
      ? "sales vouchers"
      : kind === "purchase"
        ? "purchase vouchers"
        : kind === "credit_note"
          ? "credit notes"
          : "debit notes";
  return (
    <Screen title={title} hints={[{ key: "Esc", label: "Back" }]}>
      <RangeHead from={from} to={to} setFrom={setFrom} setTo={setTo} />
      {data && (
        <div className="row no-print" style={{ marginBottom: 8 }}>
          <CsvExport
            fileStem={`gst-${kind}-register-${from}-to-${to}`}
            header={[
              "Date",
              "Voucher",
              "Party",
              "GSTIN",
              "Place of Supply",
              "Type",
              "Taxable",
              "CGST",
              "SGST",
              "IGST",
              "Invoice Total",
            ]}
            rows={data.rows.map((r) => [
              r.date,
              `${voucherTitle(r.voucher_type)} #${r.voucher_no}`,
              r.party_name,
              r.party_gstin,
              r.place_of_supply,
              r.interstate ? "Inter-state" : "Intra-state",
              csvAmt(r.taxable),
              csvAmt(r.cgst),
              csvAmt(r.sgst),
              csvAmt(r.igst),
              csvAmt(r.total),
            ])}
          />
        </div>
      )}
      {err && <div className="formerror">{err}</div>}
      {data && (
        <>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Date</th>
                  <th>Voucher</th>
                  <th>Party</th>
                  <th>GSTIN</th>
                  <th>Place of Supply</th>
                  <th>Type</th>
                  <th className="num">Taxable</th>
                  <th className="num">CGST</th>
                  <th className="num">SGST</th>
                  <th className="num">IGST</th>
                  <th className="num">Invoice Total</th>
                </tr>
              </thead>
              <tbody>
                {data.rows.map((r) => (
                  <tr key={r.voucher_id}>
                    <td>{formatDate(r.date)}</td>
                    <td>
                      {voucherTitle(r.voucher_type)} #{r.voucher_no}
                    </td>
                    <td>{r.party_name}</td>
                    <td>{r.party_gstin || "—"}</td>
                    <td>{r.place_of_supply || "—"}</td>
                    <td>{r.interstate ? "Inter-state" : "Intra-state"}</td>
                    <td className="num">{formatPaise(r.taxable, cur)}</td>
                    <td className="num">{formatPaise(r.cgst, cur)}</td>
                    <td className="num">{formatPaise(r.sgst, cur)}</td>
                    <td className="num">{formatPaise(r.igst, cur)}</td>
                    <td className="num">{formatPaise(r.total, cur)}</td>
                  </tr>
                ))}
                {data.rows.length === 0 && (
                  <tr>
                    <td colSpan={11} className="plain">
                      No {emptyWord} in this period.
                    </td>
                  </tr>
                )}
                <tr className="total">
                  <td colSpan={6}>Total</td>
                  <td className="num">{formatPaise(data.total_taxable, cur)}</td>
                  <td className="num">{formatPaise(data.total_cgst, cur)}</td>
                  <td className="num">{formatPaise(data.total_sgst, cur)}</td>
                  <td className="num">{formatPaise(data.total_igst, cur)}</td>
                  <td className="num">{formatPaise(data.total_invoice, cur)}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div className="state-msg">
            Tax is taken from each saved voucher, so old invoices keep the rate used on that day.
          </div>
        </>
      )}
      {!data && !err && <Loading />}
    </Screen>
  );
}

// ---------------- HSN Summary ----------------

function HsnView({ company, onBack }: ViewProps) {
  const [kind, setKind] = useState<GstKind>("sales");
  const [from, setFrom] = useState(reportFrom(company));
  const [to, setTo] = useState(reportTo(company));
  const [data, setData] = useState<HsnSummary | null>(null);
  const [err, setErr] = useState("");

  useGlobalKeys(
    (e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onBack();
        return;
      }
      if (isTyping(e)) return;
      const k = e.key.toUpperCase();
      if (k === "S") {
        e.preventDefault();
        setKind("sales");
      } else if (k === "P") {
        e.preventDefault();
        setKind("purchase");
      } else if (k === "C") {
        e.preventDefault();
        setKind("credit_note");
      } else if (k === "D") {
        e.preventDefault();
        setKind("debit_note");
      }
    },
    [onBack]
  );

  useEffect(() => {
    let cancelled = false;
    api
      .hsnSummary(company.id, from, to, kind)
      .then((d) => {
        if (!cancelled) {
          setData(d);
          setErr("");
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(errMsg(e));
          setData(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, from, to, kind]);

  const cur = company.currency;
  const emptyWord =
    kind === "sales"
      ? "sales items"
      : kind === "purchase"
        ? "purchase items"
        : kind === "credit_note"
          ? "credit note items"
          : "debit note items";
  return (
    <Screen
      title="HSN Summary"
      hints={[
        { key: "S", label: "Sales" },
        { key: "P", label: "Purchases" },
        { key: "C", label: "Credit Notes" },
        { key: "D", label: "Debit Notes" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <div className="doc-head no-print">
        <div className="inline-field">
          <label>From</label>
          <DateInput aria-label="From" value={from} onChange={setFrom} />
        </div>
        <div className="inline-field">
          <label>To</label>
          <DateInput aria-label="To" value={to} onChange={setTo} />
        </div>
        <div className="row" style={{ margin: 0 }}>
          <button
            className={kind === "sales" ? "primary" : ""}
            onClick={() => setKind("sales")}
          >
            Sales
          </button>
          <button
            className={kind === "purchase" ? "primary" : ""}
            onClick={() => setKind("purchase")}
          >
            Purchases
          </button>
          <button
            className={kind === "credit_note" ? "primary" : ""}
            onClick={() => setKind("credit_note")}
          >
            Credit Notes (C)
          </button>
          <button
            className={kind === "debit_note" ? "primary" : ""}
            onClick={() => setKind("debit_note")}
          >
            Debit Notes (D)
          </button>
        </div>
        {data && (
          <CsvExport
            fileStem={`hsn-${kind}-${from}-to-${to}`}
            header={["HSN", "GST Rate", "Unit", "Qty", "Taxable", "CGST", "SGST", "IGST"]}
            rows={data.rows.map((r) => [
              r.hsn,
              `${r.gst_rate}%`,
              r.unit,
              String(r.qty),
              csvAmt(r.taxable),
              csvAmt(r.cgst),
              csvAmt(r.sgst),
              csvAmt(r.igst),
            ])}
          />
        )}
        <button onClick={() => window.print()}>Print / PDF</button>
      </div>
      {err && <div className="formerror">{err}</div>}
      {data && (
        <>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>HSN / SAC</th>
                  <th className="num">Rate</th>
                  <th>Unit</th>
                  <th className="num">Qty</th>
                  <th className="num">Taxable</th>
                  <th className="num">CGST</th>
                  <th className="num">SGST</th>
                  <th className="num">IGST</th>
                </tr>
              </thead>
              <tbody>
                {data.rows.map((r, i) => (
                  <tr key={i}>
                    <td>{r.hsn || "—"}</td>
                    <td className="num">{r.gst_rate}%</td>
                    <td>{r.unit || "—"}</td>
                    <td className="num">{formatQty(r.qty, 2)}</td>
                    <td className="num">{formatPaise(r.taxable, cur)}</td>
                    <td className="num">{formatPaise(r.cgst, cur)}</td>
                    <td className="num">{formatPaise(r.sgst, cur)}</td>
                    <td className="num">{formatPaise(r.igst, cur)}</td>
                  </tr>
                ))}
                {data.rows.length === 0 && (
                  <tr>
                    <td colSpan={8} className="plain">
                      No {emptyWord} in this period.
                    </td>
                  </tr>
                )}
                <tr className="total">
                  <td colSpan={4}>Total</td>
                  <td className="num">{formatPaise(data.total_taxable, cur)}</td>
                  <td className="num">{formatPaise(data.total_cgst, cur)}</td>
                  <td className="num">{formatPaise(data.total_sgst, cur)}</td>
                  <td className="num">{formatPaise(data.total_igst, cur)}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div className="state-msg">
            {kind === "sales"
              ? "Outward supply summary by HSN/SAC and GST rate, net of credit notes."
              : kind === "purchase"
                ? "Inward supply summary by HSN/SAC and GST rate, net of debit notes."
                : kind === "credit_note"
                  ? "Credit notes (sales returns) by HSN/SAC and GST rate."
                  : "Debit notes (purchase returns) by HSN/SAC and GST rate."}
          </div>
        </>
      )}
      {!data && !err && <Loading />}
    </Screen>
  );
}

// ---------------- Bank Reconciliation ----------------

function BankReconView({ company, onBack }: ViewProps) {
  const [banks, setBanks] = useState<Ledger[]>([]);
  const [ledgerId, setLedgerId] = useState<number | null>(null);
  const [asOn, setAsOn] = useState(reportTo(company));
  const [data, setData] = useState<BankReconReport | null>(null);
  const [sel, setSel] = useState(0);
  const [err, setErr] = useState("");
  const [toggleErr, setToggleErr] = useState("");
  const [clearing, setClearing] = useState<BankReconRow | null>(null);
  const [clearDate, setClearDate] = useState("");
  const [busy, setBusy] = useState(false);
  const [loadedBanks, setLoadedBanks] = useState(false);
  const [showImport, setShowImport] = useState(false);
  const [importFiles, setImportFiles] = useState<ImportFileList | null>(null);
  const [stmtFile, setStmtFile] = useState("");
  const [stmtPreview, setStmtPreview] = useState<BankStatementPreview | null>(null);
  const [stmtMsg, setStmtMsg] = useState("");
  const [stmtErr, setStmtErr] = useState("");
  const [stmtBusy, setStmtBusy] = useState(false);
  const [manualPicks, setManualPicks] = useState<Record<number, number>>({});

  useEffect(() => {
    setStmtPreview(null);
    setStmtMsg("");
    setStmtErr("");
    setManualPicks({});
  }, [ledgerId]);

  async function refreshStatementFiles() {
    try {
      const l = await api.listImportFiles();
      setImportFiles(l);
      if (stmtFile && !l.files.includes(stmtFile)) {
        setStmtFile("");
        setStmtPreview(null);
      }
      setStmtErr("");
    } catch (e) {
      setStmtErr(errMsg(e));
    }
  }

  function openStatement() {
    setShowImport(true);
    setStmtErr("");
    void refreshStatementFiles();
  }

  async function previewStatement(name: string) {
    if (!ledgerId) return;
    setStmtFile(name);
    setStmtPreview(null);
    setStmtErr("");
    setStmtMsg("");
    setManualPicks({});
    setStmtBusy(true);
    try {
      setStmtPreview(await api.previewBankStatement(company.id, ledgerId, name));
    } catch (e) {
      setStmtErr(errMsg(e));
    } finally {
      setStmtBusy(false);
    }
  }

  async function applyStatement() {
    if (!ledgerId || !stmtPreview || stmtPreview.error_count > 0 || stmtBusy) return;
    setStmtBusy(true);
    setStmtErr("");
    setStmtMsg("");
    try {
      const picks = Object.entries(manualPicks).map(([row, entry]) => ({
        row_number: Number(row),
        entry_id: Number(entry),
      }));
      const res = await api.applyBankStatement(company.id, ledgerId, stmtPreview.file_name, picks);
      await reload();
      await previewStatement(res.file_name);
      setStmtMsg(
        `Marked ${res.matched} entr${res.matched === 1 ? "y" : "ies"} cleared. ${res.unmatched} statement row${
          res.unmatched === 1 ? "" : "s"
        } had no match.`
      );
    } catch (e) {
      setStmtErr(errMsg(e));
    } finally {
      setStmtBusy(false);
    }
  }

  useEffect(() => {
    let cancelled = false;
    api
      .listLedgers(company.id)
      .then((ls) => {
        if (cancelled) return;
        const list = ls.filter((l) => l.is_bank);
        setBanks(list);
        if (list.length > 0) setLedgerId((cur) => cur ?? list[0].id);
        setLoadedBanks(true);
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(errMsg(e));
          setLoadedBanks(true);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [company.id]);

  const reload = useCallback(async () => {
    if (!ledgerId) {
      setData(null);
      return;
    }
    try {
      const d = await api.bankReconciliation(company.id, ledgerId, asOn);
      setData(d);
      setErr("");
      setSel((s) => Math.min(s, Math.max(d.rows.length - 1, 0)));
    } catch (e) {
      setErr(errMsg(e));
      setData(null);
    }
  }, [company.id, ledgerId, asOn]);

  useEffect(() => {
    void reload();
  }, [reload]);

  const bankOptions = banks.map((l) => ({ id: l.id, label: l.name, sub: l.group_name }));
  const row = data?.rows[sel];

  async function doToggle(r: BankReconRow, reconciled: boolean, cleared: string) {
    if (busy) return;
    setBusy(true);
    try {
      await api.setBankReconciled(r.entry_id, reconciled, cleared);
      setClearing(null);
      setToggleErr("");
      await reload();
    } catch (e) {
      setToggleErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  function toggleSelected() {
    if (!row) return;
    if (row.reconciled) {
      void doToggle(row, false, "");
    } else {
      setClearDate(asOn);
      setToggleErr("");
      setClearing(row);
    }
  }

  useGlobalKeys(
    (e) => {
      if (clearing) {
        if (e.key === "Escape") {
          e.preventDefault();
          setClearing(null);
        }
        return;
      }
      if (isTyping(e)) return;
      if (e.key === "Escape") {
        e.preventDefault();
        if (showImport) {
          setShowImport(false);
        } else {
          onBack();
        }
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, Math.max((data?.rows.length ?? 1) - 1, 0)));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key.toLowerCase() === "t") {
        e.preventDefault();
        toggleSelected();
      }
    },
    [clearing, data, sel, asOn, busy, row, showImport, stmtPreview, stmtBusy]
  );

  return (
    <Screen
      title="Bank Reconciliation"
      hints={[
        { key: "↑↓", label: "Select Entry" },
        { key: "T", label: "Toggle Cleared" },
        { key: "X", label: "Export CSV" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <div className="doc-head no-print">
        <div className="inline-field">
          <label>Bank Ledger</label>
          <Combobox
            options={bankOptions}
            value={ledgerId}
            onChange={setLedgerId}
            placeholder="Select bank ledger..."
          />
        </div>
        <div className="inline-field">
          <label>As on</label>
          <DateInput aria-label="As on" value={asOn} onChange={setAsOn} />
        </div>
      </div>
      {loadedBanks && banks.length === 0 && (
        <div className="state-msg">No bank ledgers. Create a ledger under Bank Accounts first.</div>
      )}
      {err && <div className="formerror">{err}</div>}
      {toggleErr && <div className="formerror">{toggleErr}</div>}
      {data && (
        <>
          <div className="row no-print" style={{ marginBottom: 8 }}>
            <button
              className="small"
              onClick={() => toggleSelected()}
              disabled={!row || busy}
            >
              T {row?.reconciled ? "Mark Uncleared" : "Mark Cleared"}
            </button>
            <button
              className="small"
              onClick={() => (showImport ? setShowImport(false) : openStatement())}
              disabled={!ledgerId || busy}
            >
              I {showImport ? "Hide Import" : "Import Statement"}
            </button>
            <CsvExport
              fileStem={safeStem(`bank-recon-${data.ledger_name}-${data.as_on}`)}
              header={["Date", "Voucher", "Particulars", "Debit", "Credit", "Status", "Cleared Date"]}
              rows={data.rows.map((r) => [
                r.date,
                `${voucherTitle(r.voucher_type)} #${r.voucher_no}`,
                r.particulars,
                r.amount > 0 ? csvAmt(r.amount) : "",
                r.amount < 0 ? csvAmt(-r.amount) : "",
                r.reconciled ? "Cleared" : "Uncleared",
                r.cleared_date,
              ])}
            />
          </div>
          {showImport && (
            <div className="panel no-print" style={{ marginBottom: 12 }}>
              <h3>Import Bank Statement (CSV, Excel, OFX or QIF)</h3>
              {stmtErr && <div className="formerror">{stmtErr}</div>}
              {stmtMsg && (
                <div className="state-msg" style={{ marginTop: 0 }}>
                  {stmtMsg}
                </div>
              )}
              <div className="state-msg" style={{ marginTop: 0 }}>
                Folder: <b>{importFiles?.dir ?? "..."}</b>. For CSV or Excel, columns are
                Date, Description, Reference, Withdrawal, Deposit and the first row is the
                header. OFX/QFX bank downloads and QIF files are read as they are. Deposits
                match debits and withdrawals match credits in {data.ledger_name}, same
                amount, within 7 days. Pick another entry in the Match column to override
                the automatic match; a manual pick needs the same amount and direction. If
                any row has an error, nothing is marked.
              </div>
              <div className="row" style={{ alignItems: "center" }}>
                <span className="plain">Files:</span>
                {importFiles?.files.map((f) => (
                  <button
                    key={f}
                    className={f === stmtFile ? "primary" : ""}
                    disabled={stmtBusy}
                    onClick={() => void previewStatement(f)}
                  >
                    {f}
                  </button>
                ))}
                {importFiles && importFiles.files.length === 0 && (
                  <span className="state-msg" style={{ marginTop: 0 }}>
                    No .csv, .xlsx, .ofx or .qif files in the imports folder. Put a
                    statement file in the folder shown above.
                  </span>
                )}
                <button onClick={() => void refreshStatementFiles()} disabled={stmtBusy}>
                  Refresh List
                </button>
              </div>
              {stmtBusy && <div className="state-msg">Working...</div>}
              {stmtPreview && (
                <>
                  <div className="summary-chips">
                    <span>
                      File: <b>{stmtPreview.file_name}</b>
                    </span>
                    <span>
                      Rows: <b>{stmtPreview.total_rows}</b>
                    </span>
                    <span>
                      Matched: <b>{stmtPreview.matched_rows}</b>
                    </span>
                    <span>
                      Unmatched: <b>{stmtPreview.unmatched_rows}</b>
                    </span>
                    <span>
                      Already Applied: <b>{stmtPreview.rows.filter((r) => r.already_applied).length}</b>
                    </span>
                    <span className={stmtPreview.error_count > 0 ? "neg" : ""}>
                      Errors: <b>{stmtPreview.error_count}</b>
                    </span>
                    <span>
                      Withdrawals: <b>{formatPaise(stmtPreview.withdrawals, company.currency)}</b>
                    </span>
                    <span>
                      Deposits: <b>{formatPaise(stmtPreview.deposits, company.currency)}</b>
                    </span>
                  </div>
                  <div className="table-wrap" style={{ maxHeight: 300, overflowY: "auto" }}>
                    <table className="grid">
                      <thead>
                        <tr>
                          <th>Row</th>
                          <th>Date</th>
                          <th>Description</th>
                          <th>Reference</th>
                          <th className="num">Withdrawal</th>
                          <th className="num">Deposit</th>
                          <th>Match</th>
                          <th>Status</th>
                        </tr>
                      </thead>
                      <tbody>
                        {stmtPreview.rows.map((r) => {
                          const pickedId = manualPicks[r.row_number];
                          const picked = pickedId
                            ? stmtPreview.candidates.find((c) => c.entry_id === pickedId)
                            : undefined;
                          const target = r.deposit > 0 ? r.deposit : -r.withdrawal;
                          return (
                          <tr
                            key={r.row_number}
                            className={
                              r.error
                                ? "negative"
                                : !r.matched_entry_id && !picked && !r.already_applied
                                ? "negative"
                                : ""
                            }
                          >
                            <td>{r.row_number}</td>
                            <td>{r.date ? formatDate(r.date) : "—"}</td>
                            <td>{r.description || "—"}</td>
                            <td>{r.reference || "—"}</td>
                            <td className="num">
                              {r.withdrawal > 0 ? formatPaise(r.withdrawal, company.currency) : ""}
                            </td>
                            <td className="num">
                              {r.deposit > 0 ? formatPaise(r.deposit, company.currency) : ""}
                            </td>
                            <td>
                              {r.error || r.already_applied ? (
                                <span className="plain">—</span>
                              ) : (
                                <select
                                  aria-label={`Match row ${r.row_number}`}
                                  value={pickedId ?? ""}
                                  onChange={(e) => {
                                    const v = e.target.value ? Number(e.target.value) : 0;
                                    setManualPicks((p) => {
                                      const n = { ...p };
                                      if (v) n[r.row_number] = v;
                                      else delete n[r.row_number];
                                      return n;
                                    });
                                  }}
                                >
                                  <option value="">
                                    {r.matched_entry_id ? `Auto: ${r.matched_voucher}` : "No match"}
                                  </option>
                                  {stmtPreview.candidates
                                    .filter((c) => target !== 0 && c.amount === target)
                                    .map((c) => (
                                      <option key={c.entry_id} value={c.entry_id}>
                                        {voucherTitle(c.voucher_type)} #{c.voucher_no} ·{" "}
                                        {formatDate(c.date)} ·{" "}
                                        {formatPaise(Math.abs(c.amount), company.currency)}
                                      </option>
                                    ))}
                                </select>
                              )}
                            </td>
                            <td>
                              {r.error
                                ? r.error
                                : picked
                                ? `Manual: ${voucherTitle(picked.voucher_type)} #${picked.voucher_no} on ${formatDate(picked.date)}`
                                : r.matched_entry_id
                                ? `Match: ${r.matched_voucher}`
                                : r.already_applied
                                ? "Already applied"
                                : "No match"}
                            </td>
                          </tr>
                          );
                        })}
                      </tbody>
                    </table>
                  </div>
                  <div className="row">
                    <button
                      className="primary"
                      disabled={
                        stmtBusy ||
                        stmtPreview.error_count > 0 ||
                        (stmtPreview.matched_rows === 0 && Object.keys(manualPicks).length === 0)
                      }
                      onClick={() => void applyStatement()}
                    >
                      Match &amp; Mark Cleared
                    </button>
                  </div>
                </>
              )}
            </div>
          )}
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Date</th>
                  <th>Voucher</th>
                  <th>Particulars</th>
                  <th className="num">Debit</th>
                  <th className="num">Credit</th>
                  <th>Status</th>
                </tr>
              </thead>
              <tbody>
                {data.rows.map((r, i) => (
                  <tr
                    key={r.entry_id}
                    className={i === sel ? "sel" : ""}
                    onClick={() => setSel(i)}
                    onDoubleClick={() => toggleSelected()}
                  >
                    <td>{formatDate(r.date)}</td>
                    <td>
                      {voucherTitle(r.voucher_type)} #{r.voucher_no}
                    </td>
                    <td>
                      {r.particulars || "—"}
                      {r.narration ? <span className="plain"> — {r.narration}</span> : ""}
                    </td>
                    <td className="num">{r.amount > 0 ? formatPaise(r.amount, company.currency) : ""}</td>
                    <td className="num">{r.amount < 0 ? formatPaise(-r.amount, company.currency) : ""}</td>
                    <td>{r.reconciled ? `Cleared ${formatDate(r.cleared_date)}` : "Uncleared"}</td>
                  </tr>
                ))}
                {data.rows.length === 0 && (
                  <tr>
                    <td colSpan={6} className="plain">
                      No entries for this bank ledger up to this date.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
          <div className="summary-chips">
            <span>
              Ledger: <b>{data.ledger_name}</b>
            </span>
            <span>
              Opening: <b>{formatPaise(data.opening_balance, company.currency)}</b>
            </span>
            <span>
              Book Balance: <b>{formatPaise(data.book_balance, company.currency)}</b>
            </span>
            <span>
              Cleared Balance: <b>{formatPaise(data.cleared_balance, company.currency)}</b>
            </span>
            <span>
              Uncleared Total: <b>{formatPaise(data.uncleared_total, company.currency)}</b>
            </span>
            <span>
              Entries: <b>{data.rows.length}</b>
            </span>
          </div>
        </>
      )}
      {!data && !err && loadedBanks && banks.length > 0 && (
        <Loading />
      )}
      {clearing && (
        <Modal open onClose={() => setClearing(null)} labelledBy="clear-title">
          <h3 id="clear-title" style={{ marginTop: 0, color: "var(--peacock)" }}>
            Clear {voucherTitle(clearing.voucher_type)} #{clearing.voucher_no}
          </h3>
          <div className="field">
            <label>Cleared Date</label>
            <DateInput aria-label="Cleared Date" autoFocus value={clearDate} onChange={setClearDate} />
          </div>
          {toggleErr && <div className="formerror">{toggleErr}</div>}
          <div className="row">
            <button onClick={() => setClearing(null)}>Cancel</button>
            <button
              className="primary"
              disabled={busy}
              onClick={() => void doToggle(clearing, true, clearDate)}
            >
              Save
            </button>
          </div>
        </Modal>
      )}
    </Screen>
  );
}

// ---------------- Audit log ----------------

function AuditView({ company, onBack }: ViewProps) {
  const [rows, setRows] = useState<AuditRow[]>([]);
  const [err, setErr] = useState("");
  const [userName, setUserName] = useState("");
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  useEscapeBack(onBack);

  function load() {
    setErr("");
    api
      .listAudit(company.id, 200, userName, from, to)
      .then(setRows)
      .catch((e) => setErr(errMsg(e)));
  }

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [company.id]);

  return (
    <Screen title="Audit Log" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <div className="inline-field">
          <label>User</label>
          <input
            type="text"
            value={userName}
            onChange={(e) => setUserName(e.target.value)}
            placeholder="Any user"
            style={{ width: 160 }}
          />
        </div>
        <div className="inline-field">
          <label>From Date</label>
          <DateInput aria-label="From Date" value={from} onChange={setFrom} />
        </div>
        <div className="inline-field">
          <label>To Date</label>
          <DateInput aria-label="To Date" value={to} onChange={setTo} />
        </div>
        <button className="primary" onClick={() => load()}>
          Show
        </button>
        <button onClick={() => window.print()}>Print / PDF</button>
      </div>
      {err && <div className="formerror">{err}</div>}
      <div className="table-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th>Time (UTC)</th>
              <th>User</th>
              <th>Action</th>
              <th>Entity</th>
              <th>Details</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => (
              <tr key={r.id}>
                <td>{r.ts.replace("T", " ").slice(0, 19)}</td>
                <td>{r.user_name || "—"}</td>
                <td>{r.action}</td>
                <td>{r.entity}</td>
                <td>{r.detail}</td>
              </tr>
            ))}
            {rows.length === 0 && (
              <tr>
                <td colSpan={5} className="plain">
                  No audit entries for these filters.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
      <div className="state-msg">
        Only the last 200 entries are shown. Old entries made before version 2.0.0 have no user
        name.
      </div>
    </Screen>
  );
}

// ---------------- Outstanding (Receivables / Payables) ----------------

function OutstandingView({
  company,
  onBack,
  kind,
}: ViewProps & { kind: "receivable" | "payable" }) {
  const [asOn, setAsOn] = useState(reportTo(company));
  const [data, setData] = useState<OutstandingReport | null>(null);
  const [err, setErr] = useState("");
  const [showSummary, setShowSummary] = useState(false);
  const [summary, setSummary] = useState<OutstandingSummary | null>(null);
  const [postOpen, setPostOpen] = useState(false);
  const [postBusy, setPostBusy] = useState(false);
  const [postMsg, setPostMsg] = useState("");
  const [postErr, setPostErr] = useState("");
  const [visibleCount, setVisibleCount] = useState(200);

  useEffect(() => {
    setVisibleCount(200);
  }, [company.id, asOn, kind]);

  const postParties: { id: number; name: string; interest: number }[] = [];
  if (data) {
    for (const r of data.rows) {
      if (r.interest <= 0) continue;
      const found = postParties.find((p) => p.id === r.party_ledger_id);
      if (found) found.interest += r.interest;
      else postParties.push({ id: r.party_ledger_id, name: r.party_name, interest: r.interest });
    }
  }

  useEffect(() => {
    let cancelled = false;
    api
      .outstanding(company.id, asOn, kind)
      .then((d) => {
        if (!cancelled) {
          setData(d);
          setErr("");
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(errMsg(e));
          setData(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, asOn, kind]);

  useEffect(() => {
    if (!showSummary) return;
    let cancelled = false;
    api
      .outstandingSummary(company.id, asOn, kind)
      .then((d) => {
        if (!cancelled) {
          setSummary(d);
          setErr("");
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(errMsg(e));
          setSummary(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, asOn, kind, showSummary]);

  async function postInterest() {
    if (postBusy) return;
    setPostBusy(true);
    setPostErr("");
    try {
      const res = await api.postInterest(company.id, asOn, kind);
      const parts: string[] = [];
      if (res.posted_count > 0) {
        parts.push(
          `Posted ${res.posted_count} Journal voucher${res.posted_count === 1 ? "" : "s"} for ${formatPaise(res.posted_total, company.currency)}.`
        );
      }
      if (res.skipped_count > 0) {
        parts.push(
          `Skipped ${res.skipped_count} part${res.skipped_count === 1 ? "y" : "ies"} already posted for this date.`
        );
      }
      if (parts.length === 0) parts.push("No interest to post.");
      setPostMsg(parts.join(" "));
      setPostOpen(false);
    } catch (e) {
      setPostErr(errMsg(e));
    } finally {
      setPostBusy(false);
    }
  }

  useGlobalKeys(
    (e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        if (postOpen) {
          if (!postBusy) setPostOpen(false);
        } else if (showSummary) setShowSummary(false);
        else onBack();
        return;
      }
      if (isTyping(e)) return;
      if (e.key.toLowerCase() === "s") {
        e.preventDefault();
        if (showSummary) {
          setShowSummary(false);
        } else {
          setSummary(null);
          setShowSummary(true);
        }
        return;
      }
      if (e.key.toLowerCase() === "j" && !showSummary) {
        e.preventDefault();
        setPostErr("");
        setPostMsg("");
        setPostOpen(true);
      }
    },
    [showSummary, postOpen, postBusy, onBack]
  );

  const title = kind === "receivable" ? "Receivables" : "Payables";
  const cur = company.currency;

  if (showSummary) {
    return (
      <Screen
        title={`${title} Summary`}
        hints={[
          { key: "S", label: "Bill List" },
          { key: "Esc", label: "Back to Bills" },
        ]}
      >
        <AsOnHead asOn={asOn} setAsOn={setAsOn} />
        {err && <div className="formerror">{err}</div>}
        {summary && (
          <div className="invoice-print">
            <div className="inv-head">
              <div>
                <div className="inv-company">{company.name}</div>
                {company.address && <div className="inv-lines">{company.address}</div>}
                {(company.state || company.gstin) && (
                  <div className="inv-lines">
                    {company.state ? `State: ${company.state}` : ""}
                    {company.state && company.gstin ? " · " : ""}
                    {company.gstin ? `GSTIN: ${company.gstin}` : ""}
                  </div>
                )}
              </div>
              <div style={{ textAlign: "right" }}>
                <div className="inv-title">{title} Summary</div>
                <div>As on {formatDate(summary.as_on)}</div>
              </div>
            </div>
            <table className="grid inv-table">
              <thead>
                <tr>
                  <th>Party</th>
                  <th className="num">Bills</th>
                  <th className="num">Total Outstanding</th>
                  <th className="num">Overdue Amount</th>
                  <th className="num">Interest</th>
                </tr>
              </thead>
              <tbody>
                {summary.rows.map((r) => (
                  <tr key={r.party_ledger_id}>
                    <td>{r.party_name}</td>
                    <td className="num">{r.bills}</td>
                    <td className="num">{formatPaise(r.total_outstanding, cur)}</td>
                    <td className="num">{formatPaise(r.overdue_amount, cur)}</td>
                    <td className="num">{formatPaise(r.interest, cur)}</td>
                  </tr>
                ))}
                {summary.rows.length === 0 && (
                  <tr>
                    <td colSpan={5} className="plain">
                      No outstanding bills.
                    </td>
                  </tr>
                )}
                <tr className="total">
                  <td colSpan={2}>Total</td>
                  <td className="num">{formatPaise(summary.total_outstanding, cur)}</td>
                  <td className="num">{formatPaise(summary.total_overdue, cur)}</td>
                  <td className="num">{formatPaise(summary.total_interest, cur)}</td>
                </tr>
              </tbody>
            </table>
            <div className="inv-words">
              <b>Total outstanding in words:</b> {amountInWords(summary.total_outstanding)}
            </div>
            <div className="inv-words">
              <b>Total interest in words:</b> {amountInWords(summary.total_interest)}
            </div>
            <div className="inv-sign">
              For {company.name}
              <div className="inv-sign-line">Authorised Signatory</div>
            </div>
          </div>
        )}
        {!summary && !err && <Loading />}
      </Screen>
    );
  }

  return (
    <Screen
      title={title}
      hints={[
        { key: "S", label: "Summary" },
        { key: "J", label: "Post Interest" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <AsOnHead
        asOn={asOn}
        setAsOn={setAsOn}
        onPrint={() => {
          if (data && visibleCount < data.rows.length) {
            setVisibleCount(data.rows.length);
            setTimeout(() => window.print(), 200);
          } else {
            window.print();
          }
        }}
      />
      {data && (
        <div className="row no-print" style={{ marginBottom: 8 }}>
          <button
            onClick={() => {
              setSummary(null);
              setShowSummary(true);
            }}
          >
            Summary (S)
          </button>
          <button
            onClick={() => {
              setPostErr("");
              setPostMsg("");
              setPostOpen(true);
            }}
          >
            Post Interest (J)
          </button>
          <CsvExport
            fileStem={`${kind === "receivable" ? "receivables" : "payables"}-${data.as_on}`}
            header={["Party", "Bill", "Date", "Due Date", "Total", "Returns", "Adjusted", "Outstanding", "Days", "Bucket", "Overdue Days", "Interest Rate %", "Interest"]}
            rows={data.rows.map((r) => [
              r.party_name,
              `${voucherTitle(r.bill_voucher_type)} #${r.bill_voucher_no}`,
              r.bill_date,
              r.due_date,
              csvAmt(r.total),
              csvAmt(r.returns),
              csvAmt(r.allocated),
              csvAmt(r.outstanding),
              String(r.days),
              r.bucket,
              String(r.overdue_days),
              formatRateBp(r.interest_rate),
              csvAmt(r.interest),
            ])}
          />
        </div>
      )}
      {err && <div className="formerror">{err}</div>}
      {postMsg && (
        <div className="summary-chips" role="status">
          <span>{postMsg}</span>
        </div>
      )}
      {data && (
        <>
          {data.rows.length > 200 && (
            <div className="row no-print" style={{ marginBottom: 8 }}>
              <button
                onClick={() => setVisibleCount((c) => Math.min(c + 500, data.rows.length))}
                disabled={visibleCount >= data.rows.length}
              >
                Show 500 more
              </button>
              <span className="plain">
                Showing {Math.min(visibleCount, data.rows.length)} of {data.rows.length} bills.
                Export CSV has all bills. Print / PDF loads all bills first.
              </span>
            </div>
          )}
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Party</th>
                  <th>Bill</th>
                  <th>Date</th>
                  <th>Due Date</th>
                  <th className="num">Total</th>
                  <th className="num">Returns</th>
                  <th className="num">Adjusted</th>
                  <th className="num">Outstanding</th>
                  <th className="num">Days</th>
                  <th>Bucket</th>
                  <th className="num">Overdue Days</th>
                  <th className="num">Rate %</th>
                  <th className="num">Interest</th>
                </tr>
              </thead>
              <tbody>
                {data.rows.slice(0, visibleCount).map((r) => (
                  <tr key={r.bill_voucher_id} className={r.overdue_days > 0 ? "overdue" : ""}>
                    <td>{r.party_name}</td>
                    <td>
                      {voucherTitle(r.bill_voucher_type)} #{r.bill_voucher_no}
                    </td>
                    <td>{formatDate(r.bill_date)}</td>
                    <td>{formatDate(r.due_date)}</td>
                    <td className="num">{formatPaise(r.total, company.currency)}</td>
                    <td className="num">{r.returns ? formatPaise(r.returns, company.currency) : ""}</td>
                    <td className="num">{r.allocated ? formatPaise(r.allocated, company.currency) : ""}</td>
                    <td className="num">{formatPaise(r.outstanding, company.currency)}</td>
                    <td className="num">{r.days}</td>
                    <td>{r.bucket}</td>
                    <td className="num">{r.overdue_days > 0 ? r.overdue_days : ""}</td>
                    <td className="num">{r.interest_rate ? formatRateBp(r.interest_rate) : ""}</td>
                    <td className="num">{r.interest ? formatPaise(r.interest, company.currency) : ""}</td>
                  </tr>
                ))}
                {data.rows.length === 0 && (
                  <tr>
                    <td colSpan={13} className="plain">
                      No outstanding bills.
                    </td>
                  </tr>
                )}
                <tr className="total">
                  <td colSpan={7}>Total</td>
                  <td className="num">{formatPaise(data.total, company.currency)}</td>
                  <td colSpan={4}></td>
                  <td className="num">{formatPaise(data.total_interest, company.currency)}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div className="summary-chips">
            <span>
              {title} as on <b>{formatDate(data.as_on)}</b>
            </span>
            <span>
              Bills: <b>{data.rows.length}</b>
            </span>
            <span>
              Interest: simple, 365-day year, rate % on overdue bills after grace days.
            </span>
          </div>
        </>
      )}
      {!data && !err && <Loading />}
      {postOpen && (
        <Modal
          open
          onClose={() => !postBusy && setPostOpen(false)}
          width={640}
          maxWidth="94vw"
          labelledBy="post-interest-title"
        >
          <>
            <h3 id="post-interest-title" style={{ marginTop: 0 }}>
              Post Interest
            </h3>
            {postErr && <div className="formerror">{postErr}</div>}
            {postParties.length === 0 ? (
              <div className="state-msg" style={{ marginTop: 0 }}>
                No interest to post for {formatDate(asOn)}.
              </div>
            ) : (
              <>
                <div className="state-msg" style={{ marginTop: 0 }}>
                  One Journal voucher per party dated {formatDate(asOn)}.{" "}
                  {kind === "receivable"
                    ? "Dr party, Cr Interest Income."
                    : "Dr Interest Expense, Cr party."}{" "}
                  Parties already posted for this date are skipped.
                </div>
                <div className="table-wrap">
                  <table className="grid">
                    <thead>
                      <tr>
                        <th>Party</th>
                        <th className="num">Interest</th>
                      </tr>
                    </thead>
                    <tbody>
                      {postParties.map((p) => (
                        <tr key={p.id}>
                          <td>{p.name}</td>
                          <td className="num">{formatPaise(p.interest, cur)}</td>
                        </tr>
                      ))}
                      <tr className="total">
                        <td>Total</td>
                        <td className="num">{formatPaise(data?.total_interest ?? 0, cur)}</td>
                      </tr>
                    </tbody>
                  </table>
                </div>
              </>
            )}
            <div className="row" style={{ marginTop: 12 }}>
              <button disabled={postBusy} onClick={() => setPostOpen(false)}>
                Cancel (Esc)
              </button>
              <button
                className="primary"
                autoFocus
                disabled={postBusy || postParties.length === 0}
                onClick={() => void postInterest()}
              >
                {postBusy ? "Posting..." : "Post Interest"}
              </button>
            </div>
          </>
        </Modal>
      )}
    </Screen>
  );
}


// ---------------- Phase 6 reports: Order Book, Cost Centres ----------------

function statusLabel(s: string): string {
  if (s === "closed") return "Closed";
  if (s === "partly") return "Partly";
  return "Open";
}

function OrderBookView({ company, onBack }: ViewProps) {
  const [from, setFrom] = useState(reportFrom(company));
  const [to, setTo] = useState(reportTo(company));
  const [kind, setKind] = useState<"sales" | "purchase">("sales");
  const [book, setBook] = useState<OrderBook | null>(null);
  const [err, setErr] = useState("");

  useEffect(() => {
    let cancelled = false;
    api
      .orderBook(company.id, from, to, kind)
      .then((b) => {
        if (cancelled) return;
        setBook(b);
        setErr("");
      })
      .catch((e) => {
        if (cancelled) return;
        setBook(null);
        setErr(errMsg(e));
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, from, to, kind]);

  useEscapeBack(onBack);

  const rows = book?.rows ?? [];
  const csvHeader = [
    "Date",
    "Order",
    "Party",
    "Item",
    "Ordered",
    "Delivered/Received",
    "Invoiced",
    "Pending",
    "Rate",
    "Amount",
    "Status",
  ];
  const csvRows = rows.map((r) => [
    r.date,
    `${r.voucher_prefix}${r.voucher_no}`,
    r.party_name,
    r.item_name,
    formatQty(r.ordered_qty, r.unit_decimals),
    formatQty(r.done_qty, r.unit_decimals),
    formatQty(r.invoiced_qty, r.unit_decimals),
    formatQty(r.pending_qty, r.unit_decimals),
    csvAmt(r.rate),
    csvAmt(r.amount),
    r.status,
  ]);

  return (
    <Screen title="Order Book" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head">
        <RangeHead from={from} to={to} setFrom={setFrom} setTo={setTo} />
      </div>
      <div className="doc-head no-print">
        <button className={kind === "sales" ? "primary" : ""} onClick={() => setKind("sales")}>
          Sales Orders
        </button>
        <button className={kind === "purchase" ? "primary" : ""} onClick={() => setKind("purchase")}>
          Purchase Orders
        </button>
        <CsvExport fileStem={`order-book-${kind}`} header={csvHeader} rows={csvRows} />
        <span className="plain">
          Order value: <b>{formatPaise(book?.total_order_value ?? 0, company.currency)}</b> · Pending value:{" "}
          <b>{formatPaise(book?.total_pending_value ?? 0, company.currency)}</b>
        </span>
      </div>
      {err && <div className="state-msg">{err}</div>}
      <div className="table-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th>Date</th>
              <th>Order</th>
              <th>Party</th>
              <th>Item</th>
              <th className="num">Ordered</th>
              <th className="num">{kind === "sales" ? "Delivered" : "Received"}</th>
              <th className="num">Invoiced</th>
              <th className="num">Pending</th>
              <th className="num">Rate</th>
              <th className="num">Amount</th>
              <th>Status</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r, i) => (
              <tr key={i}>
                <td>{formatDate(r.date)}</td>
                <td>
                  {r.voucher_prefix}
                  {r.voucher_no}
                </td>
                <td>{r.party_name}</td>
                <td>{r.item_name}</td>
                <td className="num">
                  {formatQty(r.ordered_qty, r.unit_decimals)} {r.unit_name}
                </td>
                <td className="num">{formatQty(r.done_qty, r.unit_decimals)}</td>
                <td className="num">{formatQty(r.invoiced_qty, r.unit_decimals)}</td>
                <td className="num">{formatQty(r.pending_qty, r.unit_decimals)}</td>
                <td className="num">{formatPaise(r.rate, company.currency)}</td>
                <td className="num">{formatPaise(r.amount, company.currency)}</td>
                <td>{statusLabel(r.status)}</td>
              </tr>
            ))}
            {rows.length === 0 && !err && (
              <tr>
                <td colSpan={11} className="plain">
                  No orders in this period.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </Screen>
  );
}

function CostCentreSummaryView({ company, onBack }: ViewProps) {
  const [from, setFrom] = useState(reportFrom(company));
  const [to, setTo] = useState(reportTo(company));
  const [data, setData] = useState<CostCentreSummary | null>(null);
  const [err, setErr] = useState("");

  useEffect(() => {
    let cancelled = false;
    api
      .costCentreSummary(company.id, from, to)
      .then((d) => {
        if (cancelled) return;
        setData(d);
        setErr("");
      })
      .catch((e) => {
        if (cancelled) return;
        setData(null);
        setErr(errMsg(e));
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, from, to]);

  useEscapeBack(onBack);
  const rows = data?.rows ?? [];
  return (
    <Screen title="Cost Centre Summary" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head">
        <RangeHead from={from} to={to} setFrom={setFrom} setTo={setTo} />
      </div>
      <div className="doc-head no-print">
        <CsvExport
          fileStem="cost-centre-summary"
          header={["Cost Centre", "Category", "Debit", "Credit", "Net"]}
          rows={rows.map((r) => [r.cost_centre_name, r.category_name, csvAmt(r.debit), csvAmt(r.credit), csvAmt(r.net)])}
        />
        {!company.cost_centres_enabled && <span className="plain">Cost centres are disabled for this company.</span>}
      </div>
      {err && <div className="state-msg">{err}</div>}
      <div className="table-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th>Cost Centre</th>
              <th>Category</th>
              <th className="num">Debit</th>
              <th className="num">Credit</th>
              <th className="num">Net</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => (
              <tr key={r.cost_centre_id}>
                <td>{r.cost_centre_name}</td>
                <td>{r.category_name || "—"}</td>
                <td className="num">{formatPaise(r.debit, company.currency)}</td>
                <td className="num">{formatPaise(r.credit, company.currency)}</td>
                <td className="num">{formatPaise(r.net, company.currency)}</td>
              </tr>
            ))}
            {rows.length === 0 && !err && (
              <tr>
                <td colSpan={5} className="plain">
                  No cost centre activity in this period.
                </td>
              </tr>
            )}
            {rows.length > 0 && (
              <tr className="total">
                <td colSpan={2}>Total</td>
                <td className="num">{formatPaise(data?.total_debit ?? 0, company.currency)}</td>
                <td className="num">{formatPaise(data?.total_credit ?? 0, company.currency)}</td>
                <td className="num">
                  {formatPaise((data?.total_debit ?? 0) - (data?.total_credit ?? 0), company.currency)}
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </Screen>
  );
}

function CostCentreAllocationView({ company, onBack }: ViewProps) {
  const [from, setFrom] = useState(reportFrom(company));
  const [to, setTo] = useState(reportTo(company));
  const [centres, setCentres] = useState<CostCentre[]>([]);
  const [centreId, setCentreId] = useState<number | null>(null);
  const [data, setData] = useState<CostCentreAllocation | null>(null);
  const [err, setErr] = useState("");

  useEffect(() => {
    api
      .listCostCentres(company.id)
      .then(setCentres)
      .catch(() => setCentres([]));
  }, [company.id]);

  useEffect(() => {
    let cancelled = false;
    api
      .costCentreAllocation(company.id, from, to, centreId)
      .then((d) => {
        if (cancelled) return;
        setData(d);
        setErr("");
      })
      .catch((e) => {
        if (cancelled) return;
        setData(null);
        setErr(errMsg(e));
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, from, to, centreId]);

  useEscapeBack(onBack);
  const rows = data?.rows ?? [];
  return (
    <Screen title="Cost Centre Allocation" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head">
        <RangeHead from={from} to={to} setFrom={setFrom} setTo={setTo} />
      </div>
      <div className="doc-head no-print">
        <div className="inline-field">
          <label>Cost Centre</label>
          <select
            value={centreId ?? ""}
            onChange={(e) => setCentreId(e.target.value === "" ? null : Number(e.target.value))}
          >
            <option value="">All</option>
            {centres.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </select>
        </div>
        <CsvExport
          fileStem="cost-centre-allocation"
          header={[
            "Date",
            "Voucher",
            "No",
            "Ledger",
            "Group",
            "Cost Centre",
            "Category",
            "Debit",
            "Credit",
            "Narration",
          ]}
          rows={rows.map((r) => [
            r.date,
            voucherTitle(r.voucher_type),
            `${r.voucher_prefix}${r.voucher_no}`,
            r.ledger_name,
            r.group_name,
            r.cost_centre_name,
            r.category_name,
            csvAmt(r.debit),
            csvAmt(r.credit),
            r.narration,
          ])}
        />
      </div>
      {err && <div className="state-msg">{err}</div>}
      <div className="table-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th>Date</th>
              <th>Voucher</th>
              <th>Ledger</th>
              <th>Cost Centre</th>
              <th>Category</th>
              <th className="num">Debit</th>
              <th className="num">Credit</th>
              <th>Narration</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r, i) => (
              <tr key={i}>
                <td>{formatDate(r.date)}</td>
                <td>
                  {voucherTitle(r.voucher_type)} {r.voucher_prefix}
                  {r.voucher_no}
                </td>
                <td>
                  {r.ledger_name} <span className="plain">({r.group_name})</span>
                </td>
                <td>{r.cost_centre_name}</td>
                <td>{r.category_name || "—"}</td>
                <td className="num">{r.debit > 0 ? formatPaise(r.debit, company.currency) : ""}</td>
                <td className="num">{r.credit > 0 ? formatPaise(r.credit, company.currency) : ""}</td>
                <td>{r.narration}</td>
              </tr>
            ))}
            {rows.length === 0 && !err && (
              <tr>
                <td colSpan={8} className="plain">
                  No cost centre entries in this period.
                </td>
              </tr>
            )}
            {rows.length > 0 && (
              <tr className="total">
                <td colSpan={5}>Total</td>
                <td className="num">{formatPaise(data?.total_debit ?? 0, company.currency)}</td>
                <td className="num">{formatPaise(data?.total_credit ?? 0, company.currency)}</td>
                <td></td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </Screen>
  );
}

// ---------------- Phase 7 reports: GST filing preparation ----------------

function Gstr1View({ company, onBack }: ViewProps) {
  const [from, setFrom] = useState(reportFrom(company));
  const [to, setTo] = useState(reportTo(company));
  const [rep, setRep] = useState<Gstr1Report | null>(null);
  const [err, setErr] = useState("");
  const [jsonMsg, setJsonMsg] = useState("");

  useEffect(() => {
    let cancelled = false;
    api
      .gstr1WorkingFile(company.id, from, to)
      .then((r) => {
        if (cancelled) return;
        setRep(r);
        setErr("");
      })
      .catch((e) => {
        if (cancelled) return;
        setRep(null);
        setErr(errMsg(e));
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, from, to]);

  useEscapeBack(onBack);

  async function exportJson() {
    setJsonMsg("");
    try {
      const path = await api.exportGstr1Json(company.id, from, to);
      setJsonMsg(`JSON saved: ${path}`);
    } catch (e) {
      setErr(errMsg(e));
    }
  }

  const b2b = rep?.b2b ?? [];
  const b2c = rep?.b2c ?? [];
  const notes = [...(rep?.credit_notes ?? []), ...(rep?.debit_notes ?? [])];
  const hsn = rep?.hsn ?? [];
  const csvRows: string[][] = [];
  for (const inv of b2b) {
    if (inv.items.length === 0) {
      csvRows.push([
        "B2B",
        inv.invoice_date,
        inv.invoice_no,
        inv.party_name,
        inv.party_gstin,
        inv.place_of_supply,
        "",
        "",
        "",
        csvAmt(inv.taxable_value),
        csvAmt(inv.cgst),
        csvAmt(inv.sgst),
        csvAmt(inv.igst),
        csvAmt(inv.total),
      ]);
    }
    for (const it of inv.items) {
      csvRows.push([
        "B2B",
        inv.invoice_date,
        inv.invoice_no,
        inv.party_name,
        inv.party_gstin,
        it.hsn,
        `${it.gst_rate}%`,
        String(it.qty),
        it.unit,
        csvAmt(it.taxable_value),
        csvAmt(it.cgst),
        csvAmt(it.sgst),
        csvAmt(it.igst),
        csvAmt(it.taxable_value + it.cgst + it.sgst + it.igst),
      ]);
    }
  }
  for (const r of b2c) {
    csvRows.push([
      "B2C",
      `${from} to ${to}`,
      "",
      r.place_of_supply,
      "",
      "",
      `${r.gst_rate}%`,
      "",
      "",
      csvAmt(r.taxable_value),
      csvAmt(r.cgst),
      csvAmt(r.sgst),
      csvAmt(r.igst),
      csvAmt(r.taxable_value + r.cgst + r.sgst + r.igst),
    ]);
  }
  for (const n of notes) {
    csvRows.push([
      n.note_type === "credit" ? "Credit Note" : "Debit Note",
      n.note_date,
      `${n.note_no} (against ${n.original_invoice_no || "-"})`,
      n.party_name,
      n.party_gstin,
      n.place_of_supply,
      "",
      "",
      "",
      csvAmt(n.taxable_value),
      csvAmt(n.cgst),
      csvAmt(n.sgst),
      csvAmt(n.igst),
      csvAmt(n.total),
    ]);
  }
  for (const h of hsn) {
    csvRows.push([
      "HSN",
      `${from} to ${to}`,
      h.hsn,
      h.unit,
      "",
      "",
      `${h.gst_rate}%`,
      String(h.qty),
      h.unit,
      csvAmt(h.taxable_value),
      csvAmt(h.cgst),
      csvAmt(h.sgst),
      csvAmt(h.igst),
      csvAmt(h.taxable_value + h.cgst + h.sgst + h.igst),
    ]);
  }

  return (
    <Screen title="GSTR-1 Working File" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <RangeHead from={from} to={to} setFrom={setFrom} setTo={setTo} />
      </div>
      <div className="doc-head no-print">
        <button className="primary" onClick={() => void exportJson()}>
          Export JSON
        </button>
        <CsvExport
          fileStem="gstr1-working-file"
          header={[
            "Section",
            "Date/Period",
            "Reference",
            "Party/Place",
            "GSTIN",
            "Item/HSN",
            "Rate",
            "Qty",
            "Unit",
            "Taxable",
            "CGST",
            "SGST",
            "IGST",
            "Total",
          ]}
          rows={csvRows}
        />
        {jsonMsg && <span className="plain">{jsonMsg}</span>}
      </div>
      {err && <div className="state-msg">{err}</div>}
      {rep && (
        <>
          <div className="summary-chips">
            <span>
              GSTIN: <b>{rep.gstin || "—"}</b>
            </span>
            <span>
              Gross Taxable: <b>{formatPaise(rep.gross_taxable, company.currency)}</b>
            </span>
            <span>
              Returns: <b>{formatPaise(rep.returns_taxable, company.currency)}</b>
            </span>
            <span>
              Net Taxable: <b>{formatPaise(rep.net_taxable, company.currency)}</b>
            </span>
            <span>
              Net Tax:{" "}
              <b>
                {formatPaise(rep.net_cgst + rep.net_sgst + rep.net_igst, company.currency)}
              </b>
            </span>
          </div>
          <h3 style={{ color: "var(--peacock)" }}>B2B Invoices</h3>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Invoice</th>
                  <th>Date</th>
                  <th>Party</th>
                  <th>GSTIN</th>
                  <th>Item</th>
                  <th>HSN</th>
                  <th className="num">Qty</th>
                  <th className="num">Taxable</th>
                  <th className="num">CGST</th>
                  <th className="num">SGST</th>
                  <th className="num">IGST</th>
                </tr>
              </thead>
              <tbody>
                {b2b.map((inv) =>
                  (inv.items.length ? inv.items : [null]).map((it, i) => (
                    <tr key={`${inv.voucher_id}-${i}`}>
                      <td>{i === 0 ? inv.invoice_no : ""}</td>
                      <td>{i === 0 ? formatDate(inv.invoice_date) : ""}</td>
                      <td>{i === 0 ? inv.party_name : ""}</td>
                      <td>{i === 0 ? inv.party_gstin : ""}</td>
                      <td>{it ? it.item_name : "—"}</td>
                      <td>{it ? it.hsn || "—" : "—"}</td>
                      <td className="num">{it ? `${formatQty(it.qty, 2)} ${it.unit}` : ""}</td>
                      <td className="num">
                        {formatPaise(it ? it.taxable_value : inv.taxable_value, company.currency)}
                      </td>
                      <td className="num">{formatPaise(it ? it.cgst : inv.cgst, company.currency)}</td>
                      <td className="num">{formatPaise(it ? it.sgst : inv.sgst, company.currency)}</td>
                      <td className="num">{formatPaise(it ? it.igst : inv.igst, company.currency)}</td>
                    </tr>
                  ))
                )}
                {b2b.length === 0 && (
                  <tr>
                    <td colSpan={11} className="plain">
                      No B2B invoices in this period.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
          <h3 style={{ color: "var(--peacock)" }}>B2C Supplies (by rate)</h3>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Place of Supply</th>
                  <th className="num">GST Rate</th>
                  <th className="num">Taxable</th>
                  <th className="num">CGST</th>
                  <th className="num">SGST</th>
                  <th className="num">IGST</th>
                </tr>
              </thead>
              <tbody>
                {b2c.map((r, i) => (
                  <tr key={i}>
                    <td>{r.place_of_supply || "—"}</td>
                    <td className="num">{r.gst_rate}%</td>
                    <td className="num">{formatPaise(r.taxable_value, company.currency)}</td>
                    <td className="num">{formatPaise(r.cgst, company.currency)}</td>
                    <td className="num">{formatPaise(r.sgst, company.currency)}</td>
                    <td className="num">{formatPaise(r.igst, company.currency)}</td>
                  </tr>
                ))}
                {b2c.length === 0 && (
                  <tr>
                    <td colSpan={6} className="plain">
                      No B2C supplies in this period.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
          <h3 style={{ color: "var(--peacock)" }}>Credit / Debit Notes</h3>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Type</th>
                  <th>Note</th>
                  <th>Date</th>
                  <th>Party</th>
                  <th>GSTIN</th>
                  <th>Original Invoice</th>
                  <th className="num">Taxable</th>
                  <th className="num">CGST</th>
                  <th className="num">SGST</th>
                  <th className="num">IGST</th>
                </tr>
              </thead>
              <tbody>
                {notes.map((n) => (
                  <tr key={`${n.note_type}-${n.voucher_id}`}>
                    <td>{n.note_type === "credit" ? "Credit Note" : "Debit Note"}</td>
                    <td>{n.note_no}</td>
                    <td>{formatDate(n.note_date)}</td>
                    <td>{n.party_name}</td>
                    <td>{n.party_gstin || "—"}</td>
                    <td>{n.original_invoice_no || "—"}</td>
                    <td className="num">{formatPaise(n.taxable_value, company.currency)}</td>
                    <td className="num">{formatPaise(n.cgst, company.currency)}</td>
                    <td className="num">{formatPaise(n.sgst, company.currency)}</td>
                    <td className="num">{formatPaise(n.igst, company.currency)}</td>
                  </tr>
                ))}
                {notes.length === 0 && (
                  <tr>
                    <td colSpan={10} className="plain">
                      No credit or debit notes in this period.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
          <h3 style={{ color: "var(--peacock)" }}>HSN Summary</h3>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>HSN</th>
                  <th>Unit</th>
                  <th className="num">Qty</th>
                  <th className="num">GST Rate</th>
                  <th className="num">Taxable</th>
                  <th className="num">CGST</th>
                  <th className="num">SGST</th>
                  <th className="num">IGST</th>
                </tr>
              </thead>
              <tbody>
                {hsn.map((h, i) => (
                  <tr key={i}>
                    <td>{h.hsn || "—"}</td>
                    <td>{h.unit}</td>
                    <td className="num">{formatQty(h.qty, 2)}</td>
                    <td className="num">{h.gst_rate}%</td>
                    <td className="num">{formatPaise(h.taxable_value, company.currency)}</td>
                    <td className="num">{formatPaise(h.cgst, company.currency)}</td>
                    <td className="num">{formatPaise(h.sgst, company.currency)}</td>
                    <td className="num">{formatPaise(h.igst, company.currency)}</td>
                  </tr>
                ))}
                {hsn.length === 0 && (
                  <tr>
                    <td colSpan={8} className="plain">
                      No HSN rows in this period.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </>
      )}
    </Screen>
  );
}

function Gstr3bView({ company, onBack }: ViewProps) {
  const [from, setFrom] = useState(reportFrom(company));
  const [to, setTo] = useState(reportTo(company));
  const [data, setData] = useState<Gstr3bSummary | null>(null);
  const [err, setErr] = useState("");

  useEffect(() => {
    let cancelled = false;
    api
      .gstr3bSummary(company.id, from, to)
      .then((d) => {
        if (cancelled) return;
        setData(d);
        setErr("");
      })
      .catch((e) => {
        if (cancelled) return;
        setData(null);
        setErr(errMsg(e));
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, from, to]);

  useEscapeBack(onBack);

  const csvRows = data
    ? [
        [
          "Outward supplies (net of returns)",
          csvAmt(data.outward_taxable),
          csvAmt(data.outward_cgst),
          csvAmt(data.outward_sgst),
          csvAmt(data.outward_igst),
        ],
        [
          "Inward supplies / ITC (net of debit notes)",
          csvAmt(data.inward_taxable),
          csvAmt(data.inward_cgst),
          csvAmt(data.inward_sgst),
          csvAmt(data.inward_igst),
        ],
        ["Net tax payable", "", csvAmt(data.net_cgst), csvAmt(data.net_sgst), csvAmt(data.net_igst)],
        ["Net payable (positive heads)", "", "", "", csvAmt(data.net_payable)],
      ]
    : [];

  return (
    <Screen title="GSTR-3B Summary" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <RangeHead from={from} to={to} setFrom={setFrom} setTo={setTo} />
      </div>
      <div className="doc-head no-print">
        <CsvExport
          fileStem="gstr3b-summary"
          header={["Particulars", "Taxable", "CGST", "SGST", "IGST"]}
          rows={csvRows}
        />
      </div>
      {err && <div className="state-msg">{err}</div>}
      {data && (
        <>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Particulars</th>
                  <th className="num">Taxable Value</th>
                  <th className="num">CGST</th>
                  <th className="num">SGST</th>
                  <th className="num">IGST</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td>Outward supplies (net of returns)</td>
                  <td className="num">{formatPaise(data.outward_taxable, company.currency)}</td>
                  <td className="num">{formatPaise(data.outward_cgst, company.currency)}</td>
                  <td className="num">{formatPaise(data.outward_sgst, company.currency)}</td>
                  <td className="num">{formatPaise(data.outward_igst, company.currency)}</td>
                </tr>
                <tr>
                  <td>Inward supplies / input tax credit (net of debit notes)</td>
                  <td className="num">{formatPaise(data.inward_taxable, company.currency)}</td>
                  <td className="num">{formatPaise(data.inward_cgst, company.currency)}</td>
                  <td className="num">{formatPaise(data.inward_sgst, company.currency)}</td>
                  <td className="num">{formatPaise(data.inward_igst, company.currency)}</td>
                </tr>
                <tr className="total">
                  <td>Net tax (outward minus inward)</td>
                  <td className="num"></td>
                  <td className="num">{formatPaise(data.net_cgst, company.currency)}</td>
                  <td className="num">{formatPaise(data.net_sgst, company.currency)}</td>
                  <td className="num">{formatPaise(data.net_igst, company.currency)}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div className="summary-chips" style={{ marginTop: 10 }}>
            <span>
              Net GST Payable: <b>{formatPaise(data.net_payable, company.currency)}</b>
            </span>
          </div>
          <div className="state-msg">
            Working summary only. This is not a filed return. Negative net tax is input credit carried
            forward.
          </div>
        </>
      )}
    </Screen>
  );
}

function EInvoiceView({ company, onBack }: ViewProps) {
  const [invoices, setInvoices] = useState<InvoiceOption[]>([]);
  const [voucherId, setVoucherId] = useState<number | null>(null);
  const [kind, setKind] = useState<"einvoice" | "ewaybill">("einvoice");
  const [file, setFile] = useState<EInvoiceFile | null>(null);
  const [err, setErr] = useState("");
  const [msg, setMsg] = useState("");

  useEffect(() => {
    api
      .listInvoiceOptions(company.id, "sales")
      .then(setInvoices)
      .catch((e) => setErr(errMsg(e)));
  }, [company.id]);

  useEffect(() => {
    let cancelled = false;
    if (voucherId == null) {
      setFile(null);
      return;
    }
    api
      .einvoiceFile(company.id, voucherId, kind)
      .then((f) => {
        if (cancelled) return;
        setFile(f);
        setErr("");
        setMsg("");
      })
      .catch((e) => {
        if (cancelled) return;
        setFile(null);
        setErr(errMsg(e));
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, voucherId, kind]);

  useEscapeBack(onBack);

  const options = invoices.map((v) => ({
    id: v.id,
    label: `#${v.voucher_no} — ${v.party_name}`,
    sub: `${formatDate(v.date)} · ${formatPaise(v.total, company.currency)}`,
  }));

  async function exportFile() {
    if (!file?.valid) return;
    setMsg("");
    try {
      const stem = `${kind}-invoice-${voucherId ?? "draft"}`;
      const folder = await chooseExportFolder();
      if (folder === null) return;
      const path = await api.exportJson(stem, file.json, folder ?? null);
      setMsg(`JSON saved: ${path}`);
    } catch (e) {
      setErr(errMsg(e));
    }
  }

  return (
    <Screen title="e-Invoice / e-Way Bill Working File" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <div className="inline-field" style={{ minWidth: 380 }}>
          <label>Sales Invoice</label>
          <Combobox
            options={options}
            value={voucherId}
            onChange={setVoucherId}
            placeholder="Select a sales invoice"
          />
        </div>
        <div className="inline-field">
          <label>File</label>
          <select value={kind} onChange={(e) => setKind(e.target.value as "einvoice" | "ewaybill")}>
            <option value="einvoice">e-Invoice JSON</option>
            <option value="ewaybill">e-Way Bill JSON</option>
          </select>
        </div>
        <button className="primary" disabled={!file?.valid} onClick={() => void exportFile()}>
          Export JSON
        </button>
        {msg && <span className="plain">{msg}</span>}
      </div>
      {err && <div className="state-msg">{err}</div>}
      {file && !file.valid && (
        <div className="state-msg" style={{ border: "1px solid var(--vermilion-deep)", padding: 10 }}>
          <b>Fix these errors before export:</b>
          <ul style={{ margin: "6px 0 0 18px" }}>
            {file.errors.map((e, i) => (
              <li key={i}>{e}</li>
            ))}
          </ul>
        </div>
      )}
      {file && file.valid && (
        <>
          <div className="state-msg">
            Valid working file. No IRN is generated and nothing is sent to a portal.
          </div>
          <pre
            style={{
              background: "var(--cream-deep)",
              border: "1px solid var(--ink)",
              padding: 12,
              overflow: "auto",
              maxHeight: 520,
              fontSize: 12,
            }}
          >
            {file.json}
          </pre>
        </>
      )}
      {voucherId == null && (
        <div className="state-msg">Select a sales invoice to check its fields and build the JSON.</div>
      )}
    </Screen>
  );
}

function exceptionKindLabel(kind: string): string {
  switch (kind) {
    case "negative_stock":
      return "Negative stock";
    case "missing_gstin":
      return "Missing party GSTIN";
    case "missing_hsn":
      return "Missing HSN";
    case "tax_mismatch":
      return "Tax ledger mismatch";
    default:
      return kind;
  }
}

function ExceptionView({ company, onBack }: ViewProps) {
  const [asOn, setAsOn] = useState(reportTo(company));
  const [data, setData] = useState<ExceptionReport | null>(null);
  const [err, setErr] = useState("");

  useEffect(() => {
    let cancelled = false;
    api
      .exceptionReport(company.id, asOn)
      .then((d) => {
        if (cancelled) return;
        setData(d);
        setErr("");
      })
      .catch((e) => {
        if (cancelled) return;
        setData(null);
        setErr(errMsg(e));
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, asOn]);

  useEscapeBack(onBack);
  const rows = data?.rows ?? [];

  return (
    <Screen title="Exception Report" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <AsOnHead asOn={asOn} setAsOn={setAsOn} />
      </div>
      <div className="doc-head no-print">
        <CsvExport
          fileStem="exception-report"
          header={["Type", "Date", "Voucher", "No", "Party", "Item", "Detail", "Amount"]}
          rows={rows.map((r) => [
            r.kind,
            r.date,
            voucherTitle(r.voucher_type),
            r.voucher_type ? String(r.voucher_no) : "",
            r.party_name,
            r.item_name,
            r.detail,
            csvAmt(r.amount),
          ])}
        />
        {data && (
          <span className="plain">
            Negative stock: <b>{data.negative_stock_count}</b> · Missing GSTIN:{" "}
            <b>{data.missing_gstin_count}</b> · Missing HSN: <b>{data.missing_hsn_count}</b> · Tax
            mismatch: <b>{data.tax_mismatch_count}</b>
          </span>
        )}
      </div>
      {err && <div className="state-msg">{err}</div>}
      <div className="table-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th>Type</th>
              <th>Date</th>
              <th>Voucher</th>
              <th>Party</th>
              <th>Item</th>
              <th>Detail</th>
              <th className="num">Amount</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r, i) => (
              <tr key={i}>
                <td>{exceptionKindLabel(r.kind)}</td>
                <td>{formatDate(r.date)}</td>
                <td>
                  {r.voucher_type
                    ? `${voucherTitle(r.voucher_type)} #${r.voucher_no}`
                    : "—"}
                </td>
                <td>{r.party_name || "—"}</td>
                <td>{r.item_name || "—"}</td>
                <td>{r.detail}</td>
                <td className="num">{formatPaise(r.amount, company.currency)}</td>
              </tr>
            ))}
            {rows.length === 0 && !err && (
              <tr>
                <td colSpan={7} className="plain">
                  No exceptions found up to this date.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </Screen>
  );
}
