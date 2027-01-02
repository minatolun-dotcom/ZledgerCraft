import { useEffect, useState } from "react";
import { api, errMsg, voucherTitle, type Company, type Ledger, type VoucherDetail } from "../api";
import { Screen, useGlobalKeys } from "../components";
import { formatDate, formatPaise, formatQty } from "../format";
import { amountInWords } from "../amountInWords";
import { savePdfFrom } from "../pdf";

function documentTitle(t: string): string {
  switch (t) {
    case "sales":
      return "Tax Invoice";
    case "purchase":
      return "Purchase Voucher";
    case "sales_return":
      return "Credit Note";
    case "purchase_return":
      return "Debit Note";
    default:
      return voucherTitle(t);
  }
}

export default function InvoiceView({
  voucher,
  company,
  onBack,
}: {
  voucher: VoucherDetail;
  company: Company;
  onBack: () => void;
}) {
  const [party, setParty] = useState<Ledger | null>(null);
  const [pdfMsg, setPdfMsg] = useState("");

  useEffect(() => {
    let cancelled = false;
    api
      .listLedgers(company.id)
      .then((ls) => {
        if (!cancelled) setParty(ls.find((l) => l.id === voucher.party_ledger_id) ?? null);
      })
      .catch(() => {
        if (!cancelled) setParty(null);
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, voucher.party_ledger_id]);

  useEffect(() => {
    document.body.classList.add("printing-invoice");
    return () => document.body.classList.remove("printing-invoice");
  }, []);

  useGlobalKeys(
    (e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onBack();
      }
    },
    [onBack]
  );

  const title = documentTitle(voucher.voucher_type);
  const isReturn = voucher.voucher_type === "sales_return" || voucher.voucher_type === "purchase_return";
  const hasDiscount = voucher.items.some((it) => it.discount_amount > 0);
  const interstate = voucher.is_interstate;
  const partyName = party?.name ?? voucher.party_name ?? "";
  const partyAddress = party?.address ?? "";
  const partyGstin = party?.gstin ?? voucher.party_gstin ?? "";
  const partyState = party?.state ?? voucher.party_state ?? "";
  const cur = company.currency;

  async function savePdf() {
    setPdfMsg("");
    try {
      const root = document.querySelector(".invoice-print");
      if (!root) return;
      const path = await savePdfFrom(root, `invoice-${voucher.voucher_no}`, title);
      if (path) setPdfMsg(`PDF saved: ${path}`);
    } catch (e) {
      setPdfMsg(errMsg(e));
    }
  }

  return (
    <Screen title={title} hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <button className="primary" onClick={() => window.print()}>
          Print / PDF
        </button>
        <button onClick={() => void savePdf()}>Save PDF</button>
        <button onClick={onBack}>Back (Esc)</button>
        {pdfMsg && (
          <span className="plain" style={{ fontSize: 12 }}>
            {pdfMsg}
          </span>
        )}
      </div>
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
            <div className="inv-title">{title}</div>
            <div>No. {voucher.voucher_no}</div>
            <div>Date: {formatDate(voucher.date)}</div>
          </div>
        </div>
        {isReturn && voucher.ref_voucher_id != null && (
          <div className="inv-against">
            Against {voucher.ref_voucher_type === "sales" ? "Sales" : "Purchase"} #
            {voucher.ref_voucher_no ?? "?"}
          </div>
        )}
        <div className="inv-parties">
          <div>
            <div className="inv-label">Bill To</div>
            <div className="inv-strong">{partyName}</div>
            {partyAddress && <div className="inv-lines">{partyAddress}</div>}
            {partyGstin && <div className="inv-lines">GSTIN: {partyGstin}</div>}
            {partyState && <div className="inv-lines">State: {partyState}</div>}
          </div>
          <div style={{ textAlign: "right" }}>
            <div className="inv-label">Place of Supply</div>
            <div>{partyState || "—"}</div>
          </div>
        </div>
        <table className="grid inv-table">
          <thead>
            <tr>
              <th>#</th>
              <th>Item</th>
              <th>HSN</th>
              <th className="num">Qty</th>
              <th>Unit</th>
              <th className="num">Rate</th>
              {hasDiscount && <th className="num">Discount</th>}
              <th className="num">Taxable</th>
              {interstate ? (
                <th className="num">IGST</th>
              ) : (
                <>
                  <th className="num">CGST</th>
                  <th className="num">SGST</th>
                </>
              )}
            </tr>
          </thead>
          <tbody>
            {voucher.items.map((it, i) => (
              <tr key={i}>
                <td>{i + 1}</td>
                <td>
                  {it.item_name}
                  {it.batch_no && (
                    <div style={{ fontSize: 11 }}>
                      Batch: {it.batch_no}
                      {it.expiry_date ? ` · Exp ${formatDate(it.expiry_date)}` : ""}
                    </div>
                  )}
                  {it.godown_name && it.godown_name !== "Main" && (
                    <div style={{ fontSize: 11 }}>Godown: {it.godown_name}</div>
                  )}
                </td>
                <td>{it.hsn || "-"}</td>
                <td className="num">{formatQty(it.qty, it.unit_decimals)}</td>
                <td>{it.unit_name}</td>
                <td className="num">{formatPaise(it.rate, cur)}</td>
                {hasDiscount && (
                  <td className="num">
                    {it.discount_amount > 0 ? formatPaise(it.discount_amount, cur) : "-"}
                  </td>
                )}
                <td className="num">{formatPaise(it.amount, cur)}</td>
                {interstate ? (
                  <td className="num">{formatPaise(it.igst_amount, cur)}</td>
                ) : (
                  <>
                    <td className="num">{formatPaise(it.cgst_amount, cur)}</td>
                    <td className="num">{formatPaise(it.sgst_amount, cur)}</td>
                  </>
                )}
              </tr>
            ))}
            {voucher.items.length === 0 && (
              <tr>
                <td colSpan={(interstate ? 8 : 9) + (hasDiscount ? 1 : 0)} className="plain">
                  No item lines.
                </td>
              </tr>
            )}
          </tbody>
        </table>
        <div className="inv-totals">
          <table className="grid" style={{ width: 330 }}>
            <tbody>
              <tr>
                <td>Taxable Value</td>
                <td className="num">{formatPaise(voucher.taxable_value, cur)}</td>
              </tr>
              <tr>
                <td>CGST</td>
                <td className="num">{formatPaise(voucher.cgst_amount, cur)}</td>
              </tr>
              <tr>
                <td>SGST</td>
                <td className="num">{formatPaise(voucher.sgst_amount, cur)}</td>
              </tr>
              <tr>
                <td>IGST</td>
                <td className="num">{formatPaise(voucher.igst_amount, cur)}</td>
              </tr>
              {voucher.charges.map((c) => (
                <tr key={c.ledger_id}>
                  <td>
                    {c.ledger_name}
                    {c.gst_rate > 0 ? ` (GST ${c.gst_rate}%)` : ""}
                  </td>
                  <td className="num">{formatPaise(c.amount, cur)}</td>
                </tr>
              ))}
              <tr className="total">
                <td>Grand Total</td>
                <td className="num">{formatPaise(voucher.total, cur)}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <div className="inv-words">
          <b>Amount in words:</b> {amountInWords(voucher.total)}
        </div>
        {voucher.narration && (
          <div className="inv-words">
            <b>Narration:</b> {voucher.narration}
          </div>
        )}
        <div className="inv-sign">
          For {company.name}
          <div className="inv-sign-line">Authorised Signatory</div>
        </div>
      </div>
    </Screen>
  );
}
