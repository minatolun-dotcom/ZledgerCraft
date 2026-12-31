import { useEffect } from "react";
import { voucherTitle, type Company, type PartyStatement } from "../api";
import { Screen, useGlobalKeys } from "../components";
import { drCr, formatDate, formatPaise } from "../format";
import { amountInWords } from "../amountInWords";

export default function StatementView({
  company,
  statement,
  onBack,
}: {
  company: Company;
  statement: PartyStatement;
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

  const cur = company.currency;
  const st = statement;
  const closingWords =
    st.closing_balance === 0
      ? "Nil"
      : `${amountInWords(Math.abs(st.closing_balance))} ${st.closing_balance > 0 ? "Dr" : "Cr"}`;

  return (
    <Screen title="Party Statement" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <button className="primary" onClick={() => window.print()}>
          Print / PDF
        </button>
        <button onClick={onBack}>Back (Esc)</button>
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
            <div className="inv-title">Party Statement</div>
            <div>
              Period: {formatDate(st.from)} to {formatDate(st.to)}
            </div>
          </div>
        </div>
        <div className="inv-parties">
          <div>
            <div className="inv-label">Account</div>
            <div className="inv-strong">{st.ledger_name}</div>
            {st.address && <div className="inv-lines">{st.address}</div>}
            {st.gstin && <div className="inv-lines">GSTIN: {st.gstin}</div>}
            {st.state && <div className="inv-lines">State: {st.state}</div>}
          </div>
          <div style={{ textAlign: "right" }}>
            <div className="inv-label">Group</div>
            <div>{st.group_name || "—"}</div>
          </div>
        </div>
        <table className="grid inv-table">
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
              <td></td>
              <td>Opening Balance</td>
              <td></td>
              <td className="num"></td>
              <td className="num"></td>
              <td className="num">{drCr(st.opening_balance, cur)}</td>
            </tr>
            {st.rows.map((r, i) => (
              <tr key={`${r.voucher_id}-${i}`}>
                <td>{formatDate(r.date)}</td>
                <td>{r.particulars}</td>
                <td>
                  {voucherTitle(r.voucher_type)} #{r.voucher_no}
                </td>
                <td className="num">{r.amount > 0 ? formatPaise(r.amount, cur) : ""}</td>
                <td className="num">{r.amount < 0 ? formatPaise(-r.amount, cur) : ""}</td>
                <td className="num">{drCr(r.balance, cur)}</td>
              </tr>
            ))}
            {st.rows.length === 0 && (
              <tr>
                <td colSpan={6} className="plain">
                  No entries in this period.
                </td>
              </tr>
            )}
            <tr className="total">
              <td colSpan={5}>Closing Balance</td>
              <td className="num">{drCr(st.closing_balance, cur)}</td>
            </tr>
          </tbody>
        </table>
        <div className="inv-words">
          <b>Closing balance in words:</b> {closingWords}
        </div>
        <div className="inv-sign">
          For {company.name}
          <div className="inv-sign-line">Authorised Signatory</div>
        </div>
      </div>
    </Screen>
  );
}
