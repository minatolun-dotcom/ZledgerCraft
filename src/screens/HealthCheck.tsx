import { useEffect, useState } from "react";
import { api, errMsg, type Company, type HealthCheckReport } from "../api";
import { DateInput, Screen, useGlobalKeys } from "../components";
import { defaultDate, formatPaise } from "../format";

const SEVERITY_LABEL: Record<string, string> = {
  critical: "Critical",
  high: "High",
  medium: "Medium",
  low: "Low",
  ok: "OK",
};

export default function HealthCheck({
  company,
  onBack,
}: {
  company: Company;
  onBack: () => void;
}) {
  const [asOn, setAsOn] = useState(defaultDate(company));
  const [data, setData] = useState<HealthCheckReport | null>(null);
  const [err, setErr] = useState("");

  useEffect(() => {
    let cancelled = false;
    api
      .healthCheck(company.id, asOn)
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

  useGlobalKeys(
    (e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onBack();
      }
    },
    [onBack]
  );

  const checks = data?.checks ?? [];
  const verdict = !data
    ? ""
    : data.score >= 90
    ? "Books look healthy."
    : data.score >= 70
    ? "Some items need attention."
    : data.critical_count > 0
    ? "Fix the critical items first."
    : "Many warnings need attention.";

  return (
    <Screen title="Books Health Check" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <div className="inline-field">
          <label>As on</label>
          <DateInput aria-label="As on" value={asOn} onChange={setAsOn} />
        </div>
        <button onClick={() => window.print()}>Print / PDF</button>
      </div>
      {err && <div className="state-msg">{err}</div>}
      {!data && !err && <div className="state-msg">Checking books…</div>}
      {data && (
        <>
          <div className="health-card">
            <div className="health-score">
              {data.score}
              <span>/100</span>
            </div>
            <div>
              <b>{verdict}</b>
              <div>
                {data.critical_count} critical · {data.warning_count} warning
                {data.warning_count === 1 ? "" : "s"} · as on {data.as_on}
              </div>
            </div>
          </div>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Check</th>
                  <th>Status</th>
                  <th className="num">Items</th>
                  <th className="num">Amount</th>
                  <th>What to do</th>
                </tr>
              </thead>
              <tbody>
                {checks.map((c) => (
                  <tr key={c.key}>
                    <td>{c.title}</td>
                    <td>
                      <span className={`health-badge ${c.severity}`}>
                        {SEVERITY_LABEL[c.severity] ?? c.severity}
                      </span>
                    </td>
                    <td className="num">{c.count > 0 ? c.count : "—"}</td>
                    <td className="num">
                      {c.amount !== 0 ? formatPaise(c.amount, company.currency) : "—"}
                    </td>
                    <td>{c.detail || "No issue found."}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <p className="plain">
            The check reads your saved books only. It does not change any data. For line-by-line
            details of GST and stock items, open Reports &gt; Exception Report.
          </p>
        </>
      )}
    </Screen>
  );
}
