import { useEffect, useState } from "react";
import { api, chooseExportFolder, errMsg, voucherNoText, voucherTitle, type Company, type VoucherDetail } from "../api";
import { DateInput, Loading, Modal, Screen, isTyping, useGlobalKeys } from "../components";
import { confirmDialog } from "../confirm";
import { defaultDate, formatDate, formatPaise, formatQty } from "../format";
import InvoiceView from "./InvoiceView";
import VoucherPrintView from "./VoucherPrintView";

function instrumentLabel(t: string): string {
  switch (t) {
    case "cash":
      return "Cash";
    case "cheque":
      return "Cheque";
    case "neft":
      return "NEFT";
    case "rtgs":
      return "RTGS";
    case "upi":
      return "UPI";
    case "card":
      return "Card";
    case "other":
      return "Other";
    default:
      return t;
  }
}

function isPrintableType(t: string): boolean {
  return t === "sales" || t === "purchase" || t === "sales_return" || t === "purchase_return";
}

function isVoucherPrintType(t: string): boolean {
  return t === "payment" || t === "receipt" || t === "contra";
}

export default function DayBook({
  company,
  onBack,
  onEdit,
  onMakeInvoice,
  canModify,
  notify,
  fail,
  refreshKey,
  initialFrom,
  initialTo,
}: {
  company: Company;
  onBack: () => void;
  onEdit?: (v: VoucherDetail) => void;
  onMakeInvoice?: (v: VoucherDetail) => void;
  canModify?: boolean;
  notify: (t: string) => void;
  fail: (t: string) => void;
  refreshKey?: number;
  initialFrom?: string;
  initialTo?: string;
}) {
  const [from, setFrom] = useState(initialFrom ?? company.books_from);
  const [to, setTo] = useState(initialTo ?? defaultDate(company));
  const [vouchers, setVouchers] = useState<VoucherDetail[]>([]);
  const [loading, setLoading] = useState(true);
  const [sel, setSel] = useState(0);
  const [detail, setDetail] = useState<VoucherDetail | null>(null);
  const [printVoucher, setPrintVoucher] = useState<VoucherDetail | null>(null);
  const [exportMsg, setExportMsg] = useState("");
  const [tick, setTick] = useState(0);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    api
      .dayBook(company.id, from, to)
      .then((vs) => {
        if (cancelled) return;
        setVouchers(vs);
        setSel((s) => Math.min(s, Math.max(vs.length - 1, 0)));
        setLoading(false);
      })
      .catch((e) => {
        if (cancelled) return;
        setVouchers([]);
        setLoading(false);
        fail(errMsg(e));
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, from, to, refreshKey, tick]);

  const editSelected = (v: VoucherDetail) => {
    if (!canModify || !onEdit) return;
    setDetail(null);
    onEdit(v);
  };

  async function deleteSelected(v: VoucherDetail) {
    if (!canModify) return;
    if (!await confirmDialog(`Delete ${voucherTitle(v.voucher_type)} #${v.voucher_no} dated ${formatDate(v.date)}?`)) return;
    try {
      await api.deleteVoucher(v.id);
      setDetail(null);
      notify("Voucher deleted.");
      setTick((t) => t + 1);
    } catch (e) {
      fail(errMsg(e));
    }
  }

  async function exportCsv() {
    setExportMsg("");
    try {
      const folder = await chooseExportFolder();
      if (folder === null) return;
      const path = await api.exportCsv(
        "day-book",
        ["Date", "Voucher", "No", "Party", "Total", "Narration"],
        vouchers.map((v) => [
          v.date,
          voucherTitle(v.voucher_type),
          String(v.voucher_no),
          v.party_name ?? "",
          (v.total / 100).toFixed(2),
          v.narration,
        ]),
        folder ?? null
      );
      setExportMsg(`CSV saved: ${path}`);
      notify(`CSV saved: ${path}`);
    } catch (e) {
      setExportMsg(errMsg(e));
      fail(errMsg(e));
    }
  }

  useGlobalKeys(
    (e) => {
      if (printVoucher) return;
      if (e.key === "Escape") {
        e.preventDefault();
        if (detail) setDetail(null);
        else onBack();
        return;
      }
      if (isTyping(e)) return;
      if (detail) {
        if (e.key.toLowerCase() === "e") {
          e.preventDefault();
          editSelected(detail);
        } else if (e.key.toLowerCase() === "d") {
          e.preventDefault();
          void deleteSelected(detail);
        } else if (
          (detail.voucher_type === "delivery_note" || detail.voucher_type === "receipt_note") &&
          onMakeInvoice &&
          canModify &&
          e.key.toLowerCase() === "i"
        ) {
          e.preventDefault();
          onMakeInvoice(detail);
        } else if (
          (isPrintableType(detail.voucher_type) || isVoucherPrintType(detail.voucher_type)) &&
          e.key.toLowerCase() === "p"
        ) {
          e.preventDefault();
          setPrintVoucher(detail);
        }
        return;
      }
      if (e.key.toLowerCase() === "x") {
        e.preventDefault();
        void exportCsv();
        return;
      }
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, Math.max(vouchers.length - 1, 0)));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key === "Enter") {
        e.preventDefault();
        const v = vouchers[sel];
        if (v) setDetail(v);
      } else if (e.key.toLowerCase() === "e" && canModify) {
        e.preventDefault();
        const v = vouchers[sel];
        if (v) editSelected(v);
      } else if (e.key.toLowerCase() === "d" && canModify) {
        e.preventDefault();
        const v = vouchers[sel];
        if (v) void deleteSelected(v);
      }
    },
    [detail, printVoucher, sel, vouchers, canModify, from, to]
  );

  if (printVoucher) {
    if (isPrintableType(printVoucher.voucher_type)) {
      return (
        <InvoiceView
          voucher={printVoucher}
          company={company}
          onBack={() => setPrintVoucher(null)}
        />
      );
    }
    return (
      <VoucherPrintView
        voucher={printVoucher}
        company={company}
        onBack={() => setPrintVoucher(null)}
      />
    );
  }

  const total = vouchers.reduce((s, v) => s + v.total, 0);

  return (
    <Screen
      title="Day Book"
      hints={[
        { key: "↑↓", label: "Select" },
        { key: "Enter", label: "View" },
        ...(canModify
          ? [
              { key: "E", label: "Edit" },
              { key: "D", label: "Delete" },
            ]
          : []),
        { key: "X", label: "Export CSV" },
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
        <div className="summary-chips">
          <span>
            Vouchers: <b>{loading ? "…" : vouchers.length}</b>
          </span>
          <span>
            Total: <b>{formatPaise(total, company.currency)}</b>
          </span>
        </div>
        <button onClick={() => void exportCsv()}>Export CSV (X)</button>
        {exportMsg && (
          <span className="plain" style={{ fontSize: 12 }}>
            {exportMsg}
          </span>
        )}
      </div>
      <div className="table-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th>Date</th>
              <th>Type</th>
              <th className="num">No.</th>
              <th>Particulars</th>
              <th className="num">Amount</th>
            </tr>
          </thead>
          <tbody>
            {loading && (
              <tr>
                <td colSpan={5}>
                  <Loading text="Loading vouchers…" />
                </td>
              </tr>
            )}
            {!loading && vouchers.map((v, i) => {
              const party = v.party_name ?? v.entries[0]?.ledger_name ?? "—";
              return (
                <tr
                  key={v.id}
                  className={i === sel ? "sel" : ""}
                  onClick={() => setSel(i)}
                  onDoubleClick={() => setDetail(v)}
                >
                  <td>{formatDate(v.date)}</td>
                  <td>{voucherTitle(v.voucher_type)}</td>
                  <td className="num">{voucherNoText(v.voucher_prefix, v.voucher_no)}</td>
                  <td>
                    {party}
                    {v.narration ? ` — ${v.narration}` : ""}
                  </td>
                  <td className="num">{formatPaise(v.total, company.currency)}</td>
                </tr>
              );
            })}
            {!loading && vouchers.length === 0 && (
              <tr>
                <td colSpan={5} className="plain">
                  No vouchers in this period.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
      {detail && (
        <Modal open onClose={() => setDetail(null)} labelledBy="daybook-detail-title">
          <>
            <h3 id="daybook-detail-title" style={{ marginTop: 0, color: "var(--peacock)" }}>
              {voucherTitle(detail.voucher_type)} #{voucherNoText(detail.voucher_prefix, detail.voucher_no)} — {formatDate(detail.date)}
            </h3>
            {detail.ref_voucher_id != null && (
              <div className="state-msg" style={{ marginTop: -4, marginBottom: 8 }}>
                Against {voucherTitle(detail.ref_voucher_type ?? "")} #{detail.ref_voucher_no ?? "?"}
              </div>
            )}
            {detail.instrument_type && (
              <div className="state-msg" style={{ marginTop: -4, marginBottom: 8 }}>
                Instrument: {instrumentLabel(detail.instrument_type)}
                {detail.instrument_no ? ` #${detail.instrument_no}` : ""}
                {detail.instrument_date ? ` dated ${formatDate(detail.instrument_date)}` : ""}
              </div>
            )}
            {detail.party_name && (
              <div className="state-msg" style={{ marginTop: -4, marginBottom: 8 }}>
                {detail.party_name}
                {detail.party_gstin ? ` · GSTIN ${detail.party_gstin}` : ""}
                {detail.party_state ? ` · ${detail.party_state}` : ""}
                {detail.items.length > 0
                  ? detail.is_interstate
                    ? " · Inter-state (IGST)"
                    : " · Intra-state (CGST + SGST)"
                  : ""}
              </div>
            )}
            <table className="grid">
              <thead>
                <tr>
                  <th>Particulars</th>
                  <th className="num">Debit</th>
                  <th className="num">Credit</th>
                </tr>
              </thead>
              <tbody>
                {detail.entries.map((e) => (
                  <tr key={e.ledger_id}>
                    <td>
                      {e.ledger_name} <span className="plain">({e.group_name})</span>
                      {e.cost_centre_name && (
                        <div className="plain" style={{ fontSize: 11 }}>
                          Cost Centre: {e.cost_centre_name}
                          {e.cost_centre_category ? ` (${e.cost_centre_category})` : ""}
                        </div>
                      )}
                    </td>
                    <td className="num">{e.amount > 0 ? formatPaise(e.amount, company.currency) : ""}</td>
                    <td className="num">{e.amount < 0 ? formatPaise(-e.amount, company.currency) : ""}</td>
                  </tr>
                ))}
                <tr className="total">
                  <td>Total</td>
                  <td className="num">{formatPaise(detail.total, company.currency)}</td>
                  <td className="num">{formatPaise(detail.total, company.currency)}</td>
                </tr>
              </tbody>
            </table>
            {detail.items.length > 0 && (
              <>
                <table className="grid" style={{ marginTop: 12 }}>
                  <thead>
                    <tr>
                      <th>Item</th>
                      <th>HSN</th>
                      <th className="num">Qty</th>
                      <th className="num">Rate</th>
                      <th className="num">Amount</th>
                      <th className="num">GST</th>
                    </tr>
                  </thead>
                  <tbody>
                    {detail.items.map((it, i) => (
                      <tr key={i}>
                        <td>
                          {it.item_name}
                          {it.item_role && (
                            <span className="plain" style={{ fontSize: 11 }}>
                              {" "}
                              [{it.item_role === "produce" ? "Produce" : "Consume"}]
                            </span>
                          )}
                          {it.ref_voucher_id != null && (
                            <div className="plain" style={{ fontSize: 11 }}>
                              Against {voucherTitle(it.ref_voucher_type ?? "")} #{it.ref_voucher_no ?? ""}
                            </div>
                          )}
                          {it.batch_no && (
                            <div className="plain" style={{ fontSize: 11 }}>
                              Batch: {it.batch_no}
                              {it.expiry_date ? ` · Exp ${formatDate(it.expiry_date)}` : ""}
                            </div>
                          )}
                          {it.to_godown_name ? (
                            <div className="plain" style={{ fontSize: 11 }}>
                              {it.godown_name || "?"} → {it.to_godown_name}
                              {it.to_item_id != null && it.to_item_id !== it.item_id
                                ? ` · To item: ${it.to_item_name}`
                                : ""}
                            </div>
                          ) : (
                            it.godown_name &&
                            it.godown_name !== "Main" && (
                              <div className="plain" style={{ fontSize: 11 }}>
                                Godown: {it.godown_name}
                              </div>
                            )
                          )}
                          {it.to_item_id != null && it.to_item_id !== it.item_id && it.to_batch_no && (
                            <div className="plain" style={{ fontSize: 11 }}>
                              To batch: {it.to_batch_no}
                              {it.to_expiry_date ? ` · Exp ${formatDate(it.to_expiry_date)}` : ""}
                            </div>
                          )}
                          {it.discount_amount > 0 && (
                            <div className="plain" style={{ fontSize: 11 }}>
                              Gross {formatPaise(Math.round(it.qty * it.rate), company.currency)} · Discount{" "}
                              {formatPaise(it.discount_amount, company.currency)}
                            </div>
                          )}
                        </td>
                        <td>{it.hsn || "—"}</td>
                        <td className="num">
                          {formatQty(it.qty, it.unit_decimals)} {it.unit_name}
                        </td>
                        <td className="num">{formatPaise(it.rate, company.currency)}</td>
                        <td className="num">{formatPaise(it.amount, company.currency)}</td>
                        <td className="num">
                          {it.cgst_amount + it.sgst_amount + it.igst_amount > 0 ? (
                            <>
                              {formatPaise(
                                it.cgst_amount + it.sgst_amount + it.igst_amount,
                                company.currency
                              )}
                              <div className="plain" style={{ fontSize: 11 }}>
                                {it.gst_rate}%
                              </div>
                            </>
                          ) : (
                            "—"
                          )}
                        </td>
                      </tr>
                    ))}
                    <tr className="total">
                      <td colSpan={4}>Taxable Total</td>
                      <td className="num">{formatPaise(detail.taxable_value, company.currency)}</td>
                      <td className="num">
                        {formatPaise(
                          detail.cgst_amount + detail.sgst_amount + detail.igst_amount,
                          company.currency
                        )}
                      </td>
                    </tr>
                  </tbody>
                </table>
                <div className="summary-chips" style={{ marginTop: 10 }}>
                  <span>
                    Taxable: <b>{formatPaise(detail.taxable_value, company.currency)}</b>
                  </span>
                  {detail.is_interstate ? (
                    <span>
                      IGST: <b>{formatPaise(detail.igst_amount, company.currency)}</b>
                    </span>
                  ) : (
                    <>
                      <span>
                        CGST: <b>{formatPaise(detail.cgst_amount, company.currency)}</b>
                      </span>
                      <span>
                        SGST: <b>{formatPaise(detail.sgst_amount, company.currency)}</b>
                      </span>
                    </>
                  )}
                  <span>
                    Invoice Total: <b>{formatPaise(detail.total, company.currency)}</b>
                  </span>
                </div>
              </>
            )}
            {detail.narration && <div className="state-msg">Narration: {detail.narration}</div>}
            <div className="row" style={{ marginTop: 12 }}>
              {canModify && (
                <button className="primary" onClick={() => editSelected(detail)}>
                  Edit (E)
                </button>
              )}
              {canModify && (
                <button className="danger" onClick={() => void deleteSelected(detail)}>
                  Delete (D)
                </button>
              )}
              {(isPrintableType(detail.voucher_type) || isVoucherPrintType(detail.voucher_type)) && (
                <button className={canModify ? "" : "primary"} onClick={() => setPrintVoucher(detail)}>
                  Print (P)
                </button>
              )}
              {canModify &&
                onMakeInvoice &&
                (detail.voucher_type === "delivery_note" || detail.voucher_type === "receipt_note") && (
                  <button onClick={() => onMakeInvoice(detail)}>Make Invoice (I)</button>
                )}
              <button onClick={() => setDetail(null)}>Close (Esc)</button>
            </div>
          </>
        </Modal>
      )}
    </Screen>
  );
}
