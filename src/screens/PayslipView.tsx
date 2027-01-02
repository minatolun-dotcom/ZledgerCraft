import { useEffect, useState } from "react";
import { api, errMsg, type Company, type Payslip } from "../api";
import { Screen, useGlobalKeys } from "../components";
import { formatDate, formatPaise, formatQty } from "../format";
import { amountInWords } from "../amountInWords";

const MONTH_NAMES = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
];

export function monthLabel(month: string): string {
  const y = month.slice(0, 4);
  const m = Number(month.slice(5, 7));
  if (!y || !m || m < 1 || m > 12) return month;
  return `${MONTH_NAMES[m - 1]} ${y}`;
}

export default function PayslipView({
  company,
  employeeId,
  month,
  onBack,
}: {
  company: Company;
  employeeId: number;
  month: string;
  onBack: () => void;
}) {
  const [slip, setSlip] = useState<Payslip | null>(null);
  const [err, setErr] = useState("");

  useEffect(() => {
    let cancelled = false;
    api
      .payslip(company.id, employeeId, month)
      .then((s) => {
        if (cancelled) return;
        setSlip(s);
        setErr("");
      })
      .catch((e) => {
        if (cancelled) return;
        setSlip(null);
        setErr(errMsg(e));
      });
    return () => {
      cancelled = true;
    };
  }, [company.id, employeeId, month]);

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
  const rows = Math.max(slip?.earnings.length ?? 0, slip?.deductions.length ?? 0);

  return (
    <Screen title="Payslip" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <button className="primary" onClick={() => window.print()}>
          Print / PDF
        </button>
        <button onClick={onBack}>Back (Esc)</button>
      </div>
      {err && <div className="state-msg">{err}</div>}
      {slip && (
        <div className="invoice-print">
          <div className="inv-head">
            <div>
              <div className="inv-company">{slip.company_name}</div>
              {slip.company_address && <div className="inv-lines">{slip.company_address}</div>}
            </div>
            <div style={{ textAlign: "right" }}>
              <div className="inv-title">Payslip</div>
              <div>{monthLabel(slip.month)}</div>
            </div>
          </div>
          <div className="inv-parties">
            <div>
              <div className="inv-label">Employee</div>
              <div className="inv-strong">
                {slip.name} ({slip.code})
              </div>
              <div className="inv-lines">
                {slip.designation || "—"}
                {slip.department ? ` · ${slip.department}` : ""}
              </div>
              <div className="inv-lines">
                {slip.doj ? `Joined: ${formatDate(slip.doj)}` : ""}
              </div>
            </div>
            <div style={{ textAlign: "right" }}>
              <div className="inv-lines">PAN: {slip.pan || "—"}</div>
              <div className="inv-lines">UAN: {slip.uan || "—"}</div>
              <div className="inv-lines">ESI No: {slip.esi_no || "—"}</div>
              <div className="inv-lines">
                Bank: {slip.bank_name || "—"}
                {slip.bank_account ? ` · ${slip.bank_account}` : ""}
                {slip.bank_ifsc ? ` · ${slip.bank_ifsc}` : ""}
              </div>
            </div>
          </div>
          <div className="inv-lines" style={{ margin: "8px 0" }}>
            Paid days: <b>{formatQty(slip.paid_days, 2)}</b> / {slip.days_in_month} · Leave days:{" "}
            <b>{formatQty(slip.leave_days, 2)}</b>
          </div>
          <table className="grid inv-table">
            <thead>
              <tr>
                <th>Earnings</th>
                <th className="num">Amount</th>
                <th>Deductions</th>
                <th className="num">Amount</th>
              </tr>
            </thead>
            <tbody>
              {Array.from({ length: rows }).map((_, i) => {
                const e = slip.earnings[i];
                const d = slip.deductions[i];
                return (
                  <tr key={i}>
                    <td>{e?.name ?? ""}</td>
                    <td className="num">{e ? formatPaise(e.amount, cur) : ""}</td>
                    <td>{d?.name ?? ""}</td>
                    <td className="num">{d ? formatPaise(d.amount, cur) : ""}</td>
                  </tr>
                );
              })}
              {rows === 0 && (
                <tr>
                  <td colSpan={4} className="plain">
                    No earnings or deductions.
                  </td>
                </tr>
              )}
              <tr className="total">
                <td>Gross Earnings</td>
                <td className="num">{formatPaise(slip.gross, cur)}</td>
                <td>Total Deductions</td>
                <td className="num">{formatPaise(slip.total_deductions, cur)}</td>
              </tr>
            </tbody>
          </table>
          {slip.employer.length > 0 && (
            <div style={{ marginTop: 8 }}>
              <b>Employer contributions (not part of net pay)</b>
              <table className="grid inv-table" style={{ marginTop: 4 }}>
                <thead>
                  <tr>
                    <th>Pay Head</th>
                    <th className="num">Amount</th>
                  </tr>
                </thead>
                <tbody>
                  {slip.employer.map((e, i) => (
                    <tr key={i}>
                      <td>{e.name}</td>
                      <td className="num">{formatPaise(e.amount, cur)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          <div className="inv-totals" style={{ marginTop: 10 }}>
            <div className="inv-words">
              <b>Net Pay:</b> {formatPaise(slip.net, cur)}
              <div>{amountInWords(slip.net)}</div>
            </div>
            <div>
              <b>Year to date</b>
              <div>Gross: {formatPaise(slip.ytd_gross, cur)}</div>
              <div>Deductions: {formatPaise(slip.ytd_deductions, cur)}</div>
              <div>Net paid: {formatPaise(slip.ytd_net, cur)}</div>
            </div>
          </div>
          <div className="inv-sign">
            <div>
              <div className="inv-sign-line" />
              <div className="inv-label">Employee Signature</div>
            </div>
            <div>
              <div className="inv-sign-line" />
              <div className="inv-label">For {slip.company_name}</div>
            </div>
          </div>
          <div className="inv-lines" style={{ marginTop: 8 }}>
            Working payslip from ZledgerCraft. PF, ESI and TDS figures are working values.
          </div>
        </div>
      )}
    </Screen>
  );
}
