import { useEffect, useState } from "react";
import { voucherNoText, voucherTitle, type Company, type VoucherDetail } from "../api";
import { Screen, useGlobalKeys } from "../components";
import { formatDate, formatPaise } from "../format";
import { amountInWords } from "../amountInWords";

export function instrumentLabel(t: string): string {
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

function voucherDocTitle(t: string): string {
  return `${voucherTitle(t)} Voucher`;
}

export default function VoucherPrintView({
  voucher,
  company,
  onBack,
}: {
  voucher: VoucherDetail;
  company: Company;
  onBack: () => void;
}) {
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

  const [asCheque, setAsCheque] = useState(false);
  const cur = company.currency;
  const title = voucherDocTitle(voucher.voucher_type);
  const isCheque = voucher.voucher_type === "payment" && voucher.instrument_type === "cheque";
  const payee =
    voucher.party_name ||
    voucher.entries
      .filter((e) => e.amount > 0)
      .map((e) => e.ledger_name)
      .join(", ") ||
    "—";
  const bank =
    voucher.entries.find((e) => e.amount < 0 && /bank/i.test(e.group_name))?.ledger_name ||
    voucher.entries
      .filter((e) => e.amount < 0)
      .map((e) => e.ledger_name)
      .join(", ") ||
    "Bank";
  const chequeDate = formatDate(voucher.instrument_date || voucher.date);
  const instrument = voucher.instrument_type
    ? `${instrumentLabel(voucher.instrument_type)}${
        voucher.instrument_no ? ` #${voucher.instrument_no}` : ""
      }${voucher.instrument_date ? ` dated ${formatDate(voucher.instrument_date)}` : ""}`
    : "";
  const paidLine =
    voucher.voucher_type === "payment"
      ? "Paid To"
      : voucher.voucher_type === "receipt"
        ? "Received From"
        : "Transferred Between";

  return (
    <Screen title={title} hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        {isCheque && (
          <button onClick={() => setAsCheque((v) => !v)}>
            {asCheque ? "Back to Voucher" : "Cheque Print"}
          </button>
        )}
        <button className={isCheque && !asCheque ? "" : "primary"} onClick={() => window.print()}>
          Print / PDF
        </button>
        <button onClick={onBack}>Back (Esc)</button>
      </div>
      {asCheque && isCheque ? (
        <div className="invoice-print">
          <div className="cheque-print">
            <div className="cheque-cross">A/c Payee Only</div>
            <div className="cheque-date">Date: {chequeDate}</div>
            <div className="cheque-pay">
              Pay <b>{payee}</b> or order
            </div>
            <div className="cheque-words">{amountInWords(voucher.total)}</div>
            <div className="cheque-row">
              <div className="cheque-bank">{bank}</div>
              <div className="cheque-amount">{formatPaise(voucher.total, cur)}</div>
            </div>
            <div className="cheque-sign">
              For {company.name}
              <div className="inv-sign-line">Authorised Signatory</div>
            </div>
            <div className="cheque-no">Cheque No. {voucher.instrument_no || "—"}</div>
          </div>
        </div>
      ) : (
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
            <div>
              No. {voucherNoText(voucher.voucher_prefix, voucher.voucher_no)}
            </div>
            <div>Date: {formatDate(voucher.date)}</div>
          </div>
        </div>
        <div className="inv-parties">
          <div>
            <div className="inv-label">{paidLine}</div>
            <div className="inv-strong">
              {voucher.entries
                .filter((e) => e.amount < 0)
                .map((e) => e.ledger_name)
                .join(", ") || "—"}
            </div>
          </div>
          <div style={{ textAlign: "right" }}>
            <div className="inv-label">Instrument</div>
            <div>{instrument || "—"}</div>
          </div>
        </div>
        <table className="grid inv-table">
          <thead>
            <tr>
              <th>Particulars</th>
              <th className="num">Debit</th>
              <th className="num">Credit</th>
            </tr>
          </thead>
          <tbody>
            {voucher.entries.map((e, i) => (
              <tr key={`${e.ledger_id}-${i}`}>
                <td>
                  {e.ledger_name} <span className="plain">({e.group_name})</span>
                </td>
                <td className="num">{e.amount > 0 ? formatPaise(e.amount, cur) : ""}</td>
                <td className="num">{e.amount < 0 ? formatPaise(-e.amount, cur) : ""}</td>
              </tr>
            ))}
            <tr className="total">
              <td>Total</td>
              <td className="num">{formatPaise(voucher.total, cur)}</td>
              <td className="num">{formatPaise(voucher.total, cur)}</td>
            </tr>
          </tbody>
        </table>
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
      )}
    </Screen>
  );
}
