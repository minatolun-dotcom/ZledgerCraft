import { useCallback, useEffect, useState } from "react";
import {
  api,
  chooseExportFolder,
  errMsg,
  type AttendanceRow,
  type Company,
  type Employee,
  type EmployeeLedger,
  type PayHead,
  type PayHeadBreakup,
  type PayrollMonthView,
  type SalaryRegister,
  type StatutoryReport,
} from "../api";
import { Screen, isTyping, useGlobalKeys, useScrollSel } from "../components";
import { confirmDialog } from "../confirm";
import { formatDate, formatPaise, formatQty, parseAmount, todayISO } from "../format";
import PayslipView, { monthLabel } from "./PayslipView";

function currentMonth(): string {
  return todayISO().slice(0, 7);
}

function CsvButton({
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
  async function run() {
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
  }
  return (
    <span className="no-print" style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
      <button onClick={() => void run()} disabled={busy}>
        Export CSV
      </button>
      {msg && (
        <span className="plain" style={{ fontSize: 12 }}>
          {msg}
        </span>
      )}
    </span>
  );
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

type PayrollView =
  | "menu"
  | "employees"
  | "payheads"
  | "run"
  | "reports"
  | "salary"
  | "breakup"
  | "emp_ledger"
  | "statutory"
  | "payslip_form";

interface SubProps {
  company: Company;
  onBack: () => void;
  notify: (t: string) => void;
  fail: (t: string) => void;
}

export default function Payroll({
  company,
  onBack,
  notify,
  fail,
}: {
  company: Company;
  onBack: () => void;
  notify: (t: string) => void;
  fail: (t: string) => void;
}) {
  const [view, setView] = useState<PayrollView>("menu");
  const [sel, setSel] = useState(0);
  const menuRef = useScrollSel<HTMLUListElement>(sel);
  const [slip, setSlip] = useState<{ employeeId: number; month: string } | null>(null);

  const items: { key: string; label: string; view: PayrollView; desc: string }[] = [
    { key: "E", label: "Employees", view: "employees", desc: "Employee master and salary structure" },
    { key: "P", label: "Pay Heads", view: "payheads", desc: "Basic, HRA, allowances, PF, ESI, TDS" },
    { key: "A", label: "Attendance & Payroll Run", view: "run", desc: "Paid days, leave and monthly payroll" },
    { key: "R", label: "Payroll Reports", view: "reports", desc: "Register, break-up, ledger, statutory, payslip" },
  ];

  useGlobalKeys(
    (e) => {
      if (view !== "menu" || slip) return;
      if (isTyping(e)) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, items.length - 1));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key === "Enter") {
        e.preventDefault();
        setView(items[sel].view);
      } else if (e.key === "Escape") {
        e.preventDefault();
        onBack();
      } else {
        const idx = items.findIndex((it) => it.key === e.key.toUpperCase());
        if (idx >= 0) {
          e.preventDefault();
          setSel(idx);
          setView(items[idx].view);
        }
      }
    },
    [view, slip, sel, onBack]
  );

  if (slip) {
    return (
      <PayslipView
        company={company}
        employeeId={slip.employeeId}
        month={slip.month}
        onBack={() => setSlip(null)}
      />
    );
  }
  if (view === "employees") return <EmployeesView company={company} onBack={() => setView("menu")} notify={notify} fail={fail} />;
  if (view === "payheads") return <PayHeadsView company={company} onBack={() => setView("menu")} notify={notify} fail={fail} />;
  if (view === "run")
    return (
      <RunView
        company={company}
        onBack={() => setView("menu")}
        notify={notify}
        fail={fail}
        onOpenPayslip={(employeeId, month) => setSlip({ employeeId, month })}
      />
    );
  if (view === "reports")
    return (
      <ReportsMenu
        onBack={() => setView("menu")}
        onSelect={(v) => setView(v as PayrollView)}
      />
    );
  if (view === "salary") return <SalaryRegisterView company={company} onBack={() => setView("reports")} />;
  if (view === "breakup") return <PayHeadBreakupView company={company} onBack={() => setView("reports")} />;
  if (view === "emp_ledger") return <EmployeeLedgerView company={company} onBack={() => setView("reports")} />;
  if (view === "statutory") return <StatutoryView company={company} onBack={() => setView("reports")} />;
  if (view === "payslip_form")
    return (
      <PayslipFormView
        company={company}
        onBack={() => setView("reports")}
        onOpenPayslip={(employeeId, month) => setSlip({ employeeId, month })}
      />
    );

  return (
    <Screen
      title="Payroll"
      hints={[
        { key: "↑↓", label: "Move" },
        { key: "Enter", label: "Select" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <div className="panels">
        <div className="panel" style={{ minWidth: 380 }}>
          <h3>Sections</h3>
          <ul className="menu" role="listbox" aria-label="Payroll sections" ref={menuRef}>
            {items.map((it, i) => (
              <li
                key={it.key}
                role="option"
                aria-selected={i === sel}
                tabIndex={0}
                className={i === sel ? "sel" : ""}
                onFocus={() => setSel(i)}
                onClick={() => setSel(i)}
                onKeyDown={(e) => {
                  if (e.key === " ") {
                    e.preventDefault();
                    setView(it.view);
                  }
                }}
                onDoubleClick={() => setView(it.view)}
              >
                <span className="key">{it.key}</span>
                <span>{it.label}</span>
                <span className="desc">{it.desc}</span>
              </li>
            ))}
          </ul>
        </div>
        <div className="panel" style={{ flex: 1, maxWidth: 560 }}>
          <h3>{company.name}</h3>
          <div className="state-msg">
            Pay heads set the monthly salary rules. Percent heads use basic pay, or gross pay for
            deductions. Run payroll after attendance. Each month posts one balanced voucher and
            cannot be posted twice.
          </div>
          <div className="state-msg">
            PF, ESI and TDS working files use the rates you enter on pay heads. They do not use
            income tax slabs and do not file to any portal.
          </div>
        </div>
      </div>
    </Screen>
  );
}

// ---------------- Employees ----------------

function EmployeesView({ company, onBack, notify }: SubProps) {
  const [list, setList] = useState<Employee[]>([]);
  const [err, setErr] = useState("");
  const [formOpen, setFormOpen] = useState(false);
  const [editingId, setEditingId] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [f, setF] = useState({
    code: "",
    name: "",
    department: "",
    designation: "",
    doj: "",
    basic_pay: "",
    pan: "",
    uan: "",
    esi_no: "",
    bank_name: "",
    bank_account: "",
    bank_ifsc: "",
    active: true,
  });

  const load = useCallback(async () => {
    try {
      setList(await api.listEmployees(company.id));
      setErr("");
    } catch (e) {
      setErr(errMsg(e));
    }
  }, [company.id]);

  useEffect(() => {
    void load();
  }, [load]);
  useEscapeBack(onBack);

  function reset() {
    setF({
      code: "",
      name: "",
      department: "",
      designation: "",
      doj: "",
      basic_pay: "",
      pan: "",
      uan: "",
      esi_no: "",
      bank_name: "",
      bank_account: "",
      bank_ifsc: "",
      active: true,
    });
    setEditingId(null);
  }

  function openNew() {
    reset();
    setFormOpen(true);
    setErr("");
  }

  function openEdit(e: Employee) {
    setEditingId(e.id);
    setF({
      code: e.code,
      name: e.name,
      department: e.department,
      designation: e.designation,
      doj: e.doj,
      basic_pay: (e.basic_pay / 100).toFixed(2),
      pan: e.pan,
      uan: e.uan,
      esi_no: e.esi_no,
      bank_name: e.bank_name,
      bank_account: e.bank_account,
      bank_ifsc: e.bank_ifsc,
      active: e.active,
    });
    setFormOpen(true);
    setErr("");
  }

  async function save() {
    if (busy) return;
    const basic = parseAmount(f.basic_pay);
    if (Number.isNaN(basic) || basic < 0) {
      setErr("Enter basic pay in rupees (example: 30000).");
      return;
    }
    const input = {
      company_id: company.id,
      code: f.code,
      name: f.name,
      department: f.department,
      designation: f.designation,
      doj: f.doj,
      basic_pay: basic,
      pan: f.pan,
      uan: f.uan,
      esi_no: f.esi_no,
      bank_name: f.bank_name,
      bank_account: f.bank_account,
      bank_ifsc: f.bank_ifsc,
      active: f.active,
    };
    setBusy(true);
    setErr("");
    try {
      if (editingId == null) {
        await api.createEmployee(input);
        notify(`Employee ${f.code} saved.`);
      } else {
        await api.updateEmployee(editingId, input);
        notify(`Employee ${f.code} updated.`);
      }
      setFormOpen(false);
      reset();
      await load();
    } catch (e) {
      setErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function remove(e: Employee) {
    if (!await confirmDialog(`Delete employee ${e.code} - ${e.name}?`)) return;
    try {
      await api.deleteEmployee(e.id);
      notify("Employee deleted.");
      await load();
    } catch (ex) {
      setErr(errMsg(ex));
    }
  }

  const field = (label: string, key: keyof typeof f, type = "text", placeholder = "") => (
    <div className="field">
      <label>{label}</label>
      <input
        type={type}
        value={type === "checkbox" ? undefined : String(f[key])}
        checked={type === "checkbox" ? Boolean(f[key]) : undefined}
        placeholder={placeholder}
        onChange={(ev) =>
          setF((old) => ({
            ...old,
            [key]: type === "checkbox" ? (ev.target as HTMLInputElement).checked : ev.target.value,
          }))
        }
      />
    </div>
  );

  return (
    <Screen title="Employees" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <button className="primary" onClick={openNew}>
          Add Employee
        </button>
        <button onClick={onBack}>Back (Esc)</button>
        <span className="plain">Basic pay is monthly. Percent pay heads calculate on this basic.</span>
      </div>
      {err && <div className="state-msg">{err}</div>}
      {formOpen && (
        <div className="panel" style={{ marginBottom: 14 }}>
          <h3>{editingId == null ? "New Employee" : "Edit Employee"}</h3>
          <div className="form" style={{ maxWidth: 920 }}>
            <div className="row">
              {field("Code", "code", "text", "E001")}
              {field("Name", "name")}
              {field("Department", "department")}
              {field("Designation", "designation")}
            </div>
            <div className="row">
              {field("Date of Joining", "doj", "date")}
              {field("Basic Pay (₹ per month)", "basic_pay", "text", "30000")}
              {field("PAN", "pan", "text", "ABCDE1234F")}
              {field("UAN", "uan", "text", "12 digits")}
            </div>
            <div className="row">
              {field("ESI Number", "esi_no")}
              {field("Bank Name", "bank_name")}
              {field("Bank Account", "bank_account")}
              {field("IFSC", "bank_ifsc", "text", "SBIN0001234")}
            </div>
            <div className="row">
              <label style={{ display: "inline-flex", gap: 6, alignItems: "center" }}>
                <input
                  type="checkbox"
                  checked={f.active}
                  onChange={(ev) => setF((old) => ({ ...old, active: ev.target.checked }))}
                />
                Active for payroll
              </label>
            </div>
            <div className="row">
              <button className="primary" disabled={busy} onClick={() => void save()}>
                {busy ? "Saving..." : "Save"}
              </button>
              <button disabled={busy} onClick={() => { setFormOpen(false); reset(); }}>
                Cancel
              </button>
            </div>
          </div>
        </div>
      )}
      <div className="table-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th>Code</th>
              <th>Name</th>
              <th>Department</th>
              <th>Designation</th>
              <th>Joined</th>
              <th className="num">Basic Pay</th>
              <th>PAN</th>
              <th>UAN</th>
              <th>ESI No</th>
              <th>Status</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {list.map((e) => (
              <tr key={e.id}>
                <td>{e.code}</td>
                <td>{e.name}</td>
                <td>{e.department || "—"}</td>
                <td>{e.designation || "—"}</td>
                <td>{e.doj ? formatDate(e.doj) : "—"}</td>
                <td className="num">{formatPaise(e.basic_pay, company.currency)}</td>
                <td>{e.pan || "—"}</td>
                <td>{e.uan || "—"}</td>
                <td>{e.esi_no || "—"}</td>
                <td>{e.active ? "Active" : "Inactive"}</td>
                <td style={{ textAlign: "right", whiteSpace: "nowrap" }}>
                  <button className="small" onClick={() => openEdit(e)}>
                    Edit
                  </button>{" "}
                  <button className="small danger" onClick={() => void remove(e)}>
                    Delete
                  </button>
                </td>
              </tr>
            ))}
            {list.length === 0 && (
              <tr>
                <td colSpan={11} className="plain">
                  No employees yet. Click Add Employee to start.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </Screen>
  );
}

// ---------------- Pay heads ----------------

function PayHeadsView({ company, onBack, notify }: SubProps) {
  const [list, setList] = useState<PayHead[]>([]);
  const [err, setErr] = useState("");
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState(false);
  const [editingId, setEditingId] = useState<number | null>(null);
  const [f, setF] = useState({
    name: "",
    kind: "earning" as "earning" | "deduction",
    statutory: "none" as "none" | "pf" | "esi" | "tds",
    calc_type: "percent" as "fixed" | "percent",
    amount: "",
    percent: "",
    percent_of: "basic" as "basic" | "gross",
    employer_paid: false,
  });

  const load = useCallback(async () => {
    try {
      setList(await api.listPayHeads(company.id));
      setErr("");
    } catch (e) {
      setErr(errMsg(e));
    }
  }, [company.id]);

  useEffect(() => {
    void load();
  }, [load]);
  useEscapeBack(onBack);

  function reset() {
    setEditingId(null);
    setF({
      name: "",
      kind: "earning",
      statutory: "none",
      calc_type: "percent",
      amount: "",
      percent: "",
      percent_of: "basic",
      employer_paid: false,
    });
    setErr("");
    setMsg("");
  }

  function openEdit(h: PayHead) {
    setEditingId(h.id);
    setF({
      name: h.name,
      kind: h.kind,
      statutory: h.statutory,
      calc_type: h.calc_type,
      amount: h.amount ? (h.amount / 100).toFixed(2) : "",
      percent: h.percent ? String(h.percent) : "",
      percent_of: h.percent_of,
      employer_paid: h.employer_paid,
    });
    setErr("");
    setMsg("");
  }

  async function save() {
    if (busy) return;
    setErr("");
    let amount = 0;
    let percent = 0;
    if (f.calc_type === "fixed") {
      amount = parseAmount(f.amount);
      if (Number.isNaN(amount) || amount <= 0) {
        setErr("Enter a fixed monthly amount in rupees.");
        return;
      }
    } else {
      percent = Number(f.percent);
      if (!isFinite(percent) || percent <= 0 || percent > 100) {
        setErr("Enter a percent rate greater than 0 and up to 100.");
        return;
      }
    }
    const input = {
      company_id: company.id,
      name: f.name,
      kind: f.kind,
      statutory: f.kind === "earning" ? ("none" as const) : f.statutory,
      calc_type: f.calc_type,
      amount,
      percent,
      percent_of: f.calc_type === "percent" ? f.percent_of : ("basic" as const),
      employer_paid: f.kind === "deduction" ? f.employer_paid : false,
    };
    setBusy(true);
    try {
      if (editingId == null) {
        await api.createPayHead(input);
        notify(`Pay head ${f.name} saved.`);
      } else {
        await api.updatePayHead(editingId, input);
        notify(`Pay head ${f.name} updated.`);
      }
      reset();
      await load();
    } catch (e) {
      setErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function remove(h: PayHead) {
    if (!await confirmDialog(`Delete pay head ${h.name}?`)) return;
    setErr("");
    try {
      await api.deletePayHead(h.id);
      notify("Pay head deleted.");
      await load();
    } catch (e) {
      setErr(errMsg(e));
    }
  }

  async function addDefaults() {
    if (busy) return;
    setBusy(true);
    setErr("");
    setMsg("");
    const defaults = [
      { name: "Basic", kind: "earning", statutory: "none", calc_type: "percent", amount: 0, percent: 100, percent_of: "basic", employer_paid: false },
      { name: "HRA", kind: "earning", statutory: "none", calc_type: "percent", amount: 0, percent: 40, percent_of: "basic", employer_paid: false },
      { name: "PF", kind: "deduction", statutory: "pf", calc_type: "percent", amount: 0, percent: 12, percent_of: "basic", employer_paid: false },
      { name: "ESI", kind: "deduction", statutory: "esi", calc_type: "percent", amount: 0, percent: 0.75, percent_of: "gross", employer_paid: false },
      { name: "TDS", kind: "deduction", statutory: "tds", calc_type: "percent", amount: 0, percent: 10, percent_of: "gross", employer_paid: false },
      { name: "Employer PF", kind: "deduction", statutory: "pf", calc_type: "percent", amount: 0, percent: 12, percent_of: "basic", employer_paid: true },
      { name: "Employer ESI", kind: "deduction", statutory: "esi", calc_type: "percent", amount: 0, percent: 3.25, percent_of: "gross", employer_paid: true },
    ] as const;
    let added = 0;
    try {
      for (const d of defaults) {
        if (list.some((h) => h.name.toLowerCase() === d.name.toLowerCase())) continue;
        await api.createPayHead({
          company_id: company.id,
          name: d.name,
          kind: d.kind,
          statutory: d.statutory,
          calc_type: d.calc_type,
          amount: d.amount,
          percent: d.percent,
          percent_of: d.percent_of,
          employer_paid: d.employer_paid,
        });
        added++;
      }
      setMsg(added > 0 ? `${added} default pay head(s) added.` : "Default pay heads already exist.");
      await load();
    } catch (e) {
      setErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  function calcText(h: PayHead): string {
    if (h.calc_type === "fixed") return `${formatPaise(h.amount, company.currency)} fixed`;
    return `${h.percent}% of ${h.percent_of === "gross" ? "gross" : "basic"}`;
  }

  return (
    <Screen title="Pay Heads" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <button className="primary" onClick={addDefaults} disabled={busy}>
          Add Default Pay Heads
        </button>
        <button onClick={() => { reset(); setErr(""); setMsg(""); }}>
          New
        </button>
        <button onClick={onBack}>Back (Esc)</button>
        {msg && <span className="plain">{msg}</span>}
      </div>
      {err && <div className="state-msg">{err}</div>}
      <div className="panel" style={{ marginBottom: 14 }}>
        <h3>{editingId == null ? "New Pay Head" : "Edit Pay Head"}</h3>
        <div className="form" style={{ maxWidth: 920 }}>
          <div className="row">
            <div className="field">
              <label>Name</label>
              <input type="text" value={f.name} onChange={(e) => setF({ ...f, name: e.target.value })} placeholder="Basic / HRA / PF" />
            </div>
            <div className="field">
              <label>Kind</label>
              <select
                value={f.kind}
                onChange={(e) => {
                  const kind = e.target.value as "earning" | "deduction";
                  setF({ ...f, kind, statutory: kind === "earning" ? "none" : f.statutory, employer_paid: kind === "earning" ? false : f.employer_paid });
                }}
              >
                <option value="earning">Earning</option>
                <option value="deduction">Deduction</option>
              </select>
            </div>
            <div className="field">
              <label>Statutory</label>
              <select
                value={f.kind === "earning" ? "none" : f.statutory}
                disabled={f.kind === "earning"}
                onChange={(e) => setF({ ...f, statutory: e.target.value as typeof f.statutory })}
              >
                <option value="none">None</option>
                <option value="pf">PF</option>
                <option value="esi">ESI</option>
                <option value="tds" disabled={f.employer_paid}>TDS</option>
              </select>
            </div>
            <div className="field">
              <label>Paid By</label>
              <label style={{ display: "flex", alignItems: "center", gap: 6, fontWeight: 400 }}>
                <input
                  type="checkbox"
                  disabled={f.kind === "earning"}
                  checked={f.employer_paid}
                  onChange={(e) => {
                    const on = e.target.checked;
                    const statutory = on && (f.statutory === "none" || f.statutory === "tds") ? "pf" : f.statutory;
                    setF({ ...f, employer_paid: on, statutory });
                  }}
                />
                Employer (extra cost, not deducted from pay)
              </label>
            </div>
            <div className="field">
              <label>Calculation</label>
              <select
                value={f.calc_type}
                onChange={(e) => setF({ ...f, calc_type: e.target.value as typeof f.calc_type })}
              >
                <option value="percent">Percent</option>
                <option value="fixed">Fixed</option>
              </select>
            </div>
          </div>
          <div className="row">
            {f.calc_type === "fixed" ? (
              <div className="field">
                <label>Monthly Amount (₹)</label>
                <input type="text" value={f.amount} onChange={(e) => setF({ ...f, amount: e.target.value })} placeholder="5000" />
              </div>
            ) : (
              <>
                <div className="field">
                  <label>Percent Rate</label>
                  <input type="text" value={f.percent} onChange={(e) => setF({ ...f, percent: e.target.value })} placeholder="12" />
                </div>
                <div className="field">
                  <label>Percent Of</label>
                  <select
                    value={f.percent_of}
                    disabled={f.kind === "earning"}
                    onChange={(e) => setF({ ...f, percent_of: e.target.value as typeof f.percent_of })}
                  >
                    <option value="basic">Basic Pay</option>
                    <option value="gross">Gross Earnings (deductions only)</option>
                  </select>
                </div>
              </>
            )}
          </div>
          <div className="row">
            <button className="primary" disabled={busy} onClick={() => void save()}>
              {busy ? "Saving..." : editingId == null ? "Add Pay Head" : "Save Changes"}
            </button>
          </div>
          <div className="state-msg" style={{ marginTop: 0 }}>
            Fixed earnings are prorated by paid days. Fixed deductions use the full amount. Percent
            earnings use basic pay. Basic earned is prorated basic pay.
          </div>
        </div>
      </div>
      <div className="table-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th>Name</th>
              <th>Kind</th>
              <th>Statutory</th>
              <th>Calculation</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {list.map((h) => (
              <tr key={h.id}>
                <td>{h.name}</td>
                <td>{h.employer_paid ? "Employer" : h.kind === "earning" ? "Earning" : "Deduction"}</td>
                <td>{h.statutory === "none" ? "—" : h.statutory.toUpperCase()}</td>
                <td>{calcText(h)}</td>
                <td style={{ textAlign: "right", whiteSpace: "nowrap" }}>
                  <button className="small" onClick={() => openEdit(h)}>
                    Edit
                  </button>{" "}
                  <button className="small danger" onClick={() => void remove(h)}>
                    Delete
                  </button>
                </td>
              </tr>
            ))}
            {list.length === 0 && (
              <tr>
                <td colSpan={5} className="plain">
                  No pay heads yet. Click Add Default Pay Heads or create your own.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </Screen>
  );
}

// ---------------- Attendance and run ----------------

function RunView({
  company,
  onBack,
  notify,
  onOpenPayslip,
}: SubProps & { onOpenPayslip: (employeeId: number, month: string) => void }) {
  const [month, setMonth] = useState(currentMonth());
  const [posted, setPosted] = useState<PayrollMonthView | null>(null);
  const [att, setAtt] = useState<AttendanceRow[]>([]);
  const [err, setErr] = useState("");
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      const view = await api.payrollMonthView(company.id, month);
      setPosted(view);
      if (!view.posted) {
        setAtt(await api.getAttendance(company.id, month));
      } else {
        setAtt([]);
      }
      setErr("");
    } catch (e) {
      setErr(errMsg(e));
    }
  }, [company.id, month]);

  useEffect(() => {
    setMsg("");
    setErr("");
    void load();
  }, [load]);
  useEscapeBack(onBack);

  function updateRow(idx: number, key: "paid_days" | "leave_days", value: string) {
    setAtt((rows) => rows.map((r, i) => (i === idx ? { ...r, [key]: value } : r)));
  }

  async function saveAttendance() {
    if (busy) return;
    setBusy(true);
    setErr("");
    setMsg("");
    try {
      const rows = att.map((r) => ({
        employee_id: r.employee_id,
        paid_days: Number(r.paid_days),
        leave_days: Number(r.leave_days),
      }));
      if (rows.some((r) => !isFinite(r.paid_days) || !isFinite(r.leave_days))) {
        setErr("Enter numbers for paid days and leave days.");
        return;
      }
      const saved = await api.saveAttendance({ company_id: company.id, month, rows });
      setAtt(saved);
      setMsg("Attendance saved.");
    } catch (e) {
      setErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function runPayroll() {
    if (busy) return;
    if (
      !await confirmDialog(
        `Post payroll for ${monthLabel(month)}?\n\nThis creates one balanced payroll voucher. The month cannot be posted again.`
      )
    )
      return;
    setBusy(true);
    setErr("");
    setMsg("");
    try {
      const res = await api.runPayroll(company.id, month);
      notify(`Payroll posted for ${monthLabel(month)}. Voucher #${res.voucher_no}.`);
      setMsg(`Payroll posted. Voucher #${res.voucher_no}.`);
      await load();
    } catch (e) {
      setErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  const cur = company.currency;
  return (
    <Screen title="Attendance & Payroll Run" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <div className="inline-field">
          <label>Month</label>
          <input type="month" value={month} onChange={(e) => setMonth(e.target.value)} />
        </div>
        <button onClick={onBack}>Back (Esc)</button>
        {msg && <span className="plain">{msg}</span>}
      </div>
      {err && <div className="state-msg">{err}</div>}
      {posted?.posted && (
        <>
          <div className="summary-chips">
            <span>
              Posted: <b>Voucher #{posted.voucher_no}</b> on {formatDate(posted.date)}
            </span>
            <span>
              Gross: <b>{formatPaise(posted.total_gross, cur)}</b>
            </span>
            <span>
              Deductions: <b>{formatPaise(posted.total_deductions, cur)}</b>
            </span>
            <span>
              Net Pay: <b>{formatPaise(posted.total_net, cur)}</b>
            </span>
          </div>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Code</th>
                  <th>Employee</th>
                  <th className="num">Paid Days</th>
                  <th className="num">Leave</th>
                  <th className="num">Gross</th>
                  <th className="num">Deductions</th>
                  <th className="num">Net Pay</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {posted.lines.map((l) => (
                  <tr key={l.employee_id}>
                    <td>{l.code}</td>
                    <td>{l.name}</td>
                    <td className="num">{formatQty(l.paid_days, 2)}</td>
                    <td className="num">{formatQty(l.leave_days, 2)}</td>
                    <td className="num">{formatPaise(l.gross_earnings, cur)}</td>
                    <td className="num">{formatPaise(l.total_deductions, cur)}</td>
                    <td className="num">{formatPaise(l.net_pay, cur)}</td>
                    <td style={{ textAlign: "right" }}>
                      <button className="small" onClick={() => onOpenPayslip(l.employee_id, month)}>
                        Payslip
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <div className="state-msg">
            Attendance is locked for this month because payroll is posted. Payslips tally with the
            salary register.
          </div>
        </>
      )}
      {posted && !posted.posted && (
        <>
          <div className="state-msg">
            Enter paid days and leave days for each active employee. Missing entries mean all days
            paid. Then save attendance and run payroll.
          </div>
          <div className="doc-head no-print">
            <button className="primary" disabled={busy || att.length === 0} onClick={() => void saveAttendance()}>
              Save Attendance
            </button>
            <button className="primary" disabled={busy || att.length === 0} onClick={() => void runPayroll()}>
              Run Payroll
            </button>
          </div>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Code</th>
                  <th>Employee</th>
                  <th className="num">Days in Month</th>
                  <th className="num">Paid Days</th>
                  <th className="num">Leave Days</th>
                </tr>
              </thead>
              <tbody>
                {att.map((r, i) => (
                  <tr key={r.employee_id}>
                    <td>{r.code}</td>
                    <td>{r.name}</td>
                    <td className="num">{r.days_in_month}</td>
                    <td className="num">
                      <input
                        type="number"
                        step="0.5"
                        min="0"
                        style={{ width: 90, textAlign: "right" }}
                        value={String(r.paid_days)}
                        onChange={(e) => updateRow(i, "paid_days", e.target.value)}
                      />
                    </td>
                    <td className="num">
                      <input
                        type="number"
                        step="0.5"
                        min="0"
                        style={{ width: 90, textAlign: "right" }}
                        value={String(r.leave_days)}
                        onChange={(e) => updateRow(i, "leave_days", e.target.value)}
                      />
                    </td>
                  </tr>
                ))}
                {att.length === 0 && (
                  <tr>
                    <td colSpan={5} className="plain">
                      No active employees. Add employees in Payroll &gt; Employees first.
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

// ---------------- Reports ----------------

function ReportsMenu({ onBack, onSelect }: { onBack: () => void; onSelect: (v: string) => void }) {
  const items = [
    { key: "S", label: "Salary Register", view: "salary" },
    { key: "B", label: "Pay Head Break-up", view: "breakup" },
    { key: "L", label: "Employee Ledger", view: "emp_ledger" },
    { key: "T", label: "PF / ESI / TDS Working File", view: "statutory" },
    { key: "P", label: "Payslip", view: "payslip_form" },
  ];
  const [sel, setSel] = useState(0);
  const menuRef = useScrollSel<HTMLUListElement>(sel);
  useGlobalKeys(
    (e) => {
      if (isTyping(e)) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, items.length - 1));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key === "Enter") {
        e.preventDefault();
        onSelect(items[sel].view);
      } else if (e.key === "Escape") {
        e.preventDefault();
        onBack();
      } else {
        const idx = items.findIndex((it) => it.key === e.key.toUpperCase());
        if (idx >= 0) {
          e.preventDefault();
          setSel(idx);
          onSelect(items[idx].view);
        }
      }
    },
    [sel, onBack, onSelect]
  );
  return (
    <Screen
      title="Payroll Reports"
      hints={[
        { key: "↑↓", label: "Move" },
        { key: "Enter", label: "Select" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <ul className="menu" style={{ maxWidth: 560 }} role="listbox" aria-label="Reports" ref={menuRef}>
        {items.map((it, i) => (
          <li
            key={it.key}
            role="option"
            aria-selected={i === sel}
            tabIndex={0}
            className={i === sel ? "sel" : ""}
            onFocus={() => setSel(i)}
            onClick={() => setSel(i)}
            onKeyDown={(e) => {
              if (e.key === " ") {
                e.preventDefault();
                onSelect(it.view);
              }
            }}
            onDoubleClick={() => onSelect(it.view)}
          >
            <span className="key">{it.key}</span>
            <span>{it.label}</span>
          </li>
        ))}
      </ul>
    </Screen>
  );
}

function SalaryRegisterView({ company, onBack }: { company: Company; onBack: () => void }) {
  const [from, setFrom] = useState(currentMonth());
  const [to, setTo] = useState(currentMonth());
  const [data, setData] = useState<SalaryRegister | null>(null);
  const [err, setErr] = useState("");
  useEffect(() => {
    let cancelled = false;
    api
      .salaryRegister(company.id, from, to)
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
  const cur = company.currency;
  return (
    <Screen title="Salary Register" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <div className="inline-field">
          <label>From Month</label>
          <input type="month" value={from} onChange={(e) => setFrom(e.target.value)} />
        </div>
        <div className="inline-field">
          <label>To Month</label>
          <input type="month" value={to} onChange={(e) => setTo(e.target.value)} />
        </div>
        <button onClick={onBack}>Back (Esc)</button>
        <CsvButton
          fileStem="salary-register"
          header={["Month", "Code", "Employee", "Paid Days", "Leave Days", "Gross", "Deductions", "Net"]}
          rows={(data?.rows ?? []).map((r) => [
            r.month,
            r.employee_code,
            r.employee_name,
            String(r.paid_days),
            String(r.leave_days),
            (r.gross / 100).toFixed(2),
            (r.deductions / 100).toFixed(2),
            (r.net / 100).toFixed(2),
          ])}
        />
      </div>
      {err && <div className="state-msg">{err}</div>}
      {data && (
        <>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Month</th>
                  <th>Code</th>
                  <th>Employee</th>
                  <th className="num">Paid Days</th>
                  <th className="num">Leave</th>
                  <th className="num">Gross</th>
                  <th className="num">Deductions</th>
                  <th className="num">Net Pay</th>
                </tr>
              </thead>
              <tbody>
                {data.rows.map((r, i) => (
                  <tr key={i}>
                    <td>{monthLabel(r.month)}</td>
                    <td>{r.employee_code}</td>
                    <td>{r.employee_name}</td>
                    <td className="num">{formatQty(r.paid_days, 2)}</td>
                    <td className="num">{formatQty(r.leave_days, 2)}</td>
                    <td className="num">{formatPaise(r.gross, cur)}</td>
                    <td className="num">{formatPaise(r.deductions, cur)}</td>
                    <td className="num">{formatPaise(r.net, cur)}</td>
                  </tr>
                ))}
                {data.rows.length === 0 && (
                  <tr>
                    <td colSpan={8} className="plain">
                      No payroll posted in this range.
                    </td>
                  </tr>
                )}
                <tr className="total">
                  <td colSpan={5}>Total</td>
                  <td className="num">{formatPaise(data.total_gross, cur)}</td>
                  <td className="num">{formatPaise(data.total_deductions, cur)}</td>
                  <td className="num">{formatPaise(data.total_net, cur)}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </>
      )}
    </Screen>
  );
}

function PayHeadBreakupView({ company, onBack }: { company: Company; onBack: () => void }) {
  const [month, setMonth] = useState(currentMonth());
  const [data, setData] = useState<PayHeadBreakup | null>(null);
  const [err, setErr] = useState("");
  useEffect(() => {
    let cancelled = false;
    api
      .payHeadBreakup(company.id, month)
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
  }, [company.id, month]);
  useEscapeBack(onBack);
  const cur = company.currency;
  const earnings = data?.rows.filter((r) => r.kind === "earning").reduce((s, r) => s + r.amount, 0) ?? 0;
  const deductions = data?.rows.filter((r) => r.kind === "deduction").reduce((s, r) => s + r.amount, 0) ?? 0;
  return (
    <Screen title="Pay Head Break-up" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <div className="inline-field">
          <label>Month</label>
          <input type="month" value={month} onChange={(e) => setMonth(e.target.value)} />
        </div>
        <button onClick={onBack}>Back (Esc)</button>
        <CsvButton
          fileStem="pay-head-breakup"
          header={["Month", "Pay Head", "Kind", "Statutory", "Amount"]}
          rows={(data?.rows ?? []).map((r) => [
            month,
            r.name,
            r.kind,
            r.statutory,
            (r.amount / 100).toFixed(2),
          ])}
        />
      </div>
      {err && <div className="state-msg">{err}</div>}
      {data && (
        <>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Pay Head</th>
                  <th>Kind</th>
                  <th>Statutory</th>
                  <th className="num">Amount</th>
                </tr>
              </thead>
              <tbody>
                {data.rows.map((r) => (
                  <tr key={r.pay_head_id}>
                    <td>{r.name}</td>
                    <td>{r.kind === "earning" ? "Earning" : "Deduction"}</td>
                    <td>{r.statutory === "none" ? "—" : r.statutory.toUpperCase()}</td>
                    <td className="num">{formatPaise(r.amount, cur)}</td>
                  </tr>
                ))}
                {data.rows.length === 0 && (
                  <tr>
                    <td colSpan={4} className="plain">
                      No payroll posted for this month.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
          <div className="summary-chips" style={{ marginTop: 10 }}>
            <span>
              Earnings: <b>{formatPaise(earnings, cur)}</b>
            </span>
            <span>
              Deductions: <b>{formatPaise(deductions, cur)}</b>
            </span>
            <span>
              Net: <b>{formatPaise(earnings - deductions, cur)}</b>
            </span>
          </div>
        </>
      )}
    </Screen>
  );
}

function EmployeeLedgerView({ company, onBack }: { company: Company; onBack: () => void }) {
  const [emps, setEmps] = useState<Employee[]>([]);
  const [empId, setEmpId] = useState<number | null>(null);
  const [from, setFrom] = useState(company.books_from.slice(0, 7));
  const [to, setTo] = useState(currentMonth());
  const [data, setData] = useState<EmployeeLedger | null>(null);
  const [err, setErr] = useState("");

  useEffect(() => {
    api
      .listEmployees(company.id)
      .then((ls) => {
        setEmps(ls);
        if (ls.length > 0) setEmpId(ls[0].id);
      })
      .catch((e) => setErr(errMsg(e)));
  }, [company.id]);

  useEffect(() => {
    if (empId == null) {
      setData(null);
      return;
    }
    let cancelled = false;
    api
      .employeeLedger(company.id, empId, from, to)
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
  }, [company.id, empId, from, to]);
  useEscapeBack(onBack);
  const cur = company.currency;
  return (
    <Screen title="Employee Ledger" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <div className="inline-field">
          <label>Employee</label>
          <select
            value={empId ?? ""}
            onChange={(e) => setEmpId(e.target.value === "" ? null : Number(e.target.value))}
          >
            <option value="">Select employee</option>
            {emps.map((e) => (
              <option key={e.id} value={e.id}>
                {e.code} - {e.name}
              </option>
            ))}
          </select>
        </div>
        <div className="inline-field">
          <label>From Month</label>
          <input type="month" value={from} onChange={(e) => setFrom(e.target.value)} />
        </div>
        <div className="inline-field">
          <label>To Month</label>
          <input type="month" value={to} onChange={(e) => setTo(e.target.value)} />
        </div>
        <button onClick={onBack}>Back (Esc)</button>
        <CsvButton
          fileStem="employee-payroll-ledger"
          header={["Month", "Paid Days", "Leave Days", "Gross", "Deductions", "Net"]}
          rows={(data?.rows ?? []).map((r) => [
            r.month,
            String(r.paid_days),
            String(r.leave_days),
            (r.gross / 100).toFixed(2),
            (r.deductions / 100).toFixed(2),
            (r.net / 100).toFixed(2),
          ])}
        />
      </div>
      {err && <div className="state-msg">{err}</div>}
      {data && (
        <>
          <div className="summary-chips">
            <span>
              Employee: <b>{data.code} - {data.name}</b>
            </span>
            <span>
              Net paid: <b>{formatPaise(data.total_net, cur)}</b>
            </span>
          </div>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Month</th>
                  <th className="num">Paid Days</th>
                  <th className="num">Leave</th>
                  <th className="num">Gross</th>
                  <th className="num">Deductions</th>
                  <th className="num">Net Pay</th>
                </tr>
              </thead>
              <tbody>
                {data.rows.map((r, i) => (
                  <tr key={i}>
                    <td>{monthLabel(r.month)}</td>
                    <td className="num">{formatQty(r.paid_days, 2)}</td>
                    <td className="num">{formatQty(r.leave_days, 2)}</td>
                    <td className="num">{formatPaise(r.gross, cur)}</td>
                    <td className="num">{formatPaise(r.deductions, cur)}</td>
                    <td className="num">{formatPaise(r.net, cur)}</td>
                  </tr>
                ))}
                {data.rows.length === 0 && (
                  <tr>
                    <td colSpan={6} className="plain">
                      No payroll rows for this employee in this range.
                    </td>
                  </tr>
                )}
                <tr className="total">
                  <td colSpan={3}>Total</td>
                  <td className="num">{formatPaise(data.total_gross, cur)}</td>
                  <td className="num">{formatPaise(data.total_deductions, cur)}</td>
                  <td className="num">{formatPaise(data.total_net, cur)}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </>
      )}
    </Screen>
  );
}

function StatutoryView({ company, onBack }: { company: Company; onBack: () => void }) {
  const [kind, setKind] = useState<"pf" | "esi" | "tds">("pf");
  const [from, setFrom] = useState(company.books_from.slice(0, 7));
  const [to, setTo] = useState(currentMonth());
  const [data, setData] = useState<StatutoryReport | null>(null);
  const [err, setErr] = useState("");
  useEffect(() => {
    let cancelled = false;
    api
      .statutoryReport(company.id, kind, from, to)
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
  }, [company.id, kind, from, to]);
  useEscapeBack(onBack);
  const cur = company.currency;
  const kindLabel = kind === "pf" ? "PF" : kind === "esi" ? "ESI" : "TDS";
  return (
    <Screen title="PF / ESI / TDS Working File" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <div className="inline-field">
          <label>Return</label>
          <select value={kind} onChange={(e) => setKind(e.target.value as typeof kind)}>
            <option value="pf">PF</option>
            <option value="esi">ESI</option>
            <option value="tds">TDS</option>
          </select>
        </div>
        <div className="inline-field">
          <label>From Month</label>
          <input type="month" value={from} onChange={(e) => setFrom(e.target.value)} />
        </div>
        <div className="inline-field">
          <label>To Month</label>
          <input type="month" value={to} onChange={(e) => setTo(e.target.value)} />
        </div>
        <button onClick={onBack}>Back (Esc)</button>
        <CsvButton
          fileStem={`${kind}-working-file`}
          header={["Month", "Code", "Employee", "PAN", "UAN", "ESI No", "Paid Days", "Amount"]}
          rows={(data?.rows ?? []).map((r) => [
            r.month,
            r.employee_code,
            r.employee_name,
            r.pan,
            r.uan,
            r.esi_no,
            String(r.paid_days),
            (r.amount / 100).toFixed(2),
          ])}
        />
      </div>
      {err && <div className="state-msg">{err}</div>}
      {data && (
        <>
          <div className="summary-chips">
            <span>
              Working file: <b>{kindLabel}</b>
            </span>
            <span>
              Employee rows: <b>{data.rows.length}</b>
            </span>
            <span>
              Total: <b>{formatPaise(data.totals.reduce((s, t) => s + t.amount, 0), cur)}</b>
            </span>
          </div>
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Month</th>
                  <th>Code</th>
                  <th>Employee</th>
                  <th>PAN</th>
                  <th>UAN</th>
                  <th>ESI No</th>
                  <th className="num">Paid Days</th>
                  <th className="num">Amount</th>
                </tr>
              </thead>
              <tbody>
                {data.rows.map((r, i) => (
                  <tr key={i}>
                    <td>{monthLabel(r.month)}</td>
                    <td>{r.employee_code}</td>
                    <td>{r.employee_name}</td>
                    <td>{r.pan || "—"}</td>
                    <td>{r.uan || "—"}</td>
                    <td>{r.esi_no || "—"}</td>
                    <td className="num">{formatQty(r.paid_days, 2)}</td>
                    <td className="num">{formatPaise(r.amount, cur)}</td>
                  </tr>
                ))}
                {data.rows.length === 0 && (
                  <tr>
                    <td colSpan={8} className="plain">
                      No {kindLabel} rows in this range. Check statutory tags on pay heads and posted payroll.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
          {data.totals.length > 0 && (
            <>
              <h3 style={{ color: "var(--peacock)" }}>Month Totals</h3>
              <div className="table-wrap">
                <table className="grid">
                  <thead>
                    <tr>
                      <th>Month</th>
                      <th className="num">Employees</th>
                      <th className="num">{kindLabel} Amount</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.totals.map((t) => (
                      <tr key={t.month}>
                        <td>{monthLabel(t.month)}</td>
                        <td className="num">{t.employee_count}</td>
                        <td className="num">{formatPaise(t.amount, cur)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </>
          )}
          <div className="state-msg">
            Working file only. Employee-side amounts from your pay head rates. No portal login or filing.
          </div>
        </>
      )}
    </Screen>
  );
}

function PayslipFormView({
  company,
  onBack,
  onOpenPayslip,
}: {
  company: Company;
  onBack: () => void;
  onOpenPayslip: (employeeId: number, month: string) => void;
}) {
  const [emps, setEmps] = useState<Employee[]>([]);
  const [empId, setEmpId] = useState<number | null>(null);
  const [month, setMonth] = useState(currentMonth());
  const [err, setErr] = useState("");
  useEffect(() => {
    api
      .listEmployees(company.id)
      .then((ls) => {
        setEmps(ls);
        if (ls.length > 0) setEmpId(ls[0].id);
      })
      .catch((e) => setErr(errMsg(e)));
  }, [company.id]);
  useEscapeBack(onBack);
  return (
    <Screen title="Payslip" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="doc-head no-print">
        <div className="inline-field">
          <label>Employee</label>
          <select
            value={empId ?? ""}
            onChange={(e) => setEmpId(e.target.value === "" ? null : Number(e.target.value))}
          >
            <option value="">Select employee</option>
            {emps.map((e) => (
              <option key={e.id} value={e.id}>
                {e.code} - {e.name}
              </option>
            ))}
          </select>
        </div>
        <div className="inline-field">
          <label>Month</label>
          <input type="month" value={month} onChange={(e) => setMonth(e.target.value)} />
        </div>
        <button
          className="primary"
          disabled={empId == null}
          onClick={() => {
            if (empId == null) return;
            setErr("");
            onOpenPayslip(empId, month);
          }}
        >
          Open Payslip
        </button>
        <button onClick={onBack}>Back (Esc)</button>
      </div>
      {err && <div className="state-msg">{err}</div>}
      <div className="state-msg">
        Pick an employee and month with posted payroll. The payslip shows earnings, deductions, net
        pay in words and year-to-date totals. Use Print / PDF to print.
      </div>
    </Screen>
  );
}
