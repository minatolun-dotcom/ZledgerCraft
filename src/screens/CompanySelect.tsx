import { useEffect, useState } from "react";
import { api, errMsg, type Company } from "../api";
import { DateInput, Screen, isTyping, useGlobalKeys } from "../components";
import { confirmDialog } from "../confirm";
import { formatDate, fyStartISO, todayISO } from "../format";
import { INDIAN_STATES } from "../gst";
import { getCurrentWindow } from "@tauri-apps/api/window";

export default function CompanySelect({
  companies,
  onOpen,
  onReload,
  notify,
  fail,
}: {
  companies: Company[];
  onOpen: (c: Company) => void;
  onReload: () => Promise<void>;
  notify: (text: string) => void;
  fail: (text: string) => void;
}) {
  const [mode, setMode] = useState<"list" | "create">(companies.length ? "list" : "create");
  const [sel, setSel] = useState(0);
  const [busy, setBusy] = useState(false);
  const [form, setForm] = useState({
    name: "",
    books_from: fyStartISO(),
    address: "",
    currency: "₹",
    state: "",
    gstin: "",
  });
  const [formErr, setFormErr] = useState("");

  useEffect(() => {
    if (companies.length === 0 && mode === "list") setMode("create");
    if (sel >= companies.length) setSel(Math.max(companies.length - 1, 0));
  }, [companies.length, mode, sel]);

  const newForm = () => {
    setForm({ name: "", books_from: fyStartISO(), address: "", currency: "₹", state: "", gstin: "" });
    setFormErr("");
    setMode("create");
  };

  async function submit() {
    if (busy) return;
    if (!form.name.trim()) {
      setFormErr("Company name is required.");
      return;
    }
    setBusy(true);
    setFormErr("");
    try {
      const c = await api.createCompany({
        name: form.name.trim(),
        books_from: form.books_from,
        address: form.address,
        currency: form.currency,
        state: form.state.trim(),
        gstin: form.gstin.trim(),
      });
      await onReload();
      notify(`Company '${c.name}' created.`);
      onOpen(c);
    } catch (e) {
      setFormErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function createDemo() {
    if (busy) return;
    setBusy(true);
    try {
      const c = await api.createDemoCompany();
      await onReload();
      notify(`Sample company '${c.name}' created.`);
      onOpen(c);
    } catch (e) {
      fail(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function removeSelected() {
    const c = companies[sel];
    if (!c) return;
    if (!await confirmDialog(`Delete company '${c.name}' and ALL its data? This cannot be undone.`)) return;
    try {
      await api.deleteCompany(c.id);
      await onReload();
      notify(`Company '${c.name}' deleted.`);
    } catch (e) {
      fail(errMsg(e));
    }
  }

  useGlobalKeys(
    (e) => {
      if (mode === "create" || isTyping(e)) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, Math.max(companies.length - 1, 0)));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key === "Enter") {
        e.preventDefault();
        const c = companies[sel];
        if (c) onOpen(c);
      } else if (e.key.toLowerCase() === "n") {
        e.preventDefault();
        newForm();
      } else if (e.key.toLowerCase() === "s") {
        e.preventDefault();
        void createDemo();
      } else if (e.key.toLowerCase() === "d") {
        e.preventDefault();
        void removeSelected();
      } else if (e.key.toLowerCase() === "q") {
        e.preventDefault();
        if ("__TAURI_INTERNALS__" in window) {
          getCurrentWindow().close().catch(() => window.close());
        } else {
          window.close();
        }
      }
    },
    [mode, sel, companies, busy]
  );

  if (mode === "create") {
    return (
      <Screen
        title="Company Creation"
        hints={[
          { key: "Ctrl+S", label: "Save" },
          ...(companies.length > 0 ? [{ key: "Esc", label: "Back" }] : []),
        ]}
      >
        <div
          className="form"
          tabIndex={-1}
          onKeyDown={(e) => {
            if (e.ctrlKey && (e.key === "s" || e.key === "a")) {
              e.preventDefault();
              void submit();
            } else if (e.key === "Escape") {
              e.preventDefault();
              if (companies.length > 0) setMode("list");
            }
          }}
        >
          {companies.length === 0 && (
            <div className="state-msg">
              No companies yet. Create your first company to start the books, or load the sample
              company with ready-made demo data.
            </div>
          )}
          <div className="field-grid">
            <div className="field span-2">
              <label>Company Name *</label>
              <input
                type="text"
                autoFocus
                value={form.name}
                onChange={(e) => setForm({ ...form, name: e.target.value })}
                placeholder="e.g. Acme Traders"
              />
            </div>
            <div className="field">
              <label>Financial Year From *</label>
              <DateInput aria-label="Financial Year From"
                value={form.books_from}
                onChange={(v) => setForm({ ...form, books_from: v })}
              />
              <span className="plain">Start of the first financial year.</span>
            </div>
            <div className="field">
              <label>Currency Symbol</label>
              <input
                type="text"
                value={form.currency}
                onChange={(e) => setForm({ ...form, currency: e.target.value })}
              />
              <span className="plain">Shown on amounts. Today: {formatDate(todayISO())}</span>
            </div>
            <div className="field">
              <label>State</label>
              <input
                type="text"
                list="company-state-list"
                value={form.state}
                onChange={(e) => setForm({ ...form, state: e.target.value })}
                placeholder="e.g. Maharashtra"
              />
              <datalist id="company-state-list">
                {INDIAN_STATES.map((s) => (
                  <option key={s} value={s} />
                ))}
              </datalist>
              <span className="plain">
                Decides CGST + SGST (same state) or IGST (other state).
              </span>
            </div>
            <div className="field">
              <label>GSTIN</label>
              <input
                type="text"
                value={form.gstin}
                onChange={(e) => setForm({ ...form, gstin: e.target.value.toUpperCase() })}
                placeholder="e.g. 27ABCDE1234F1Z5"
              />
              <span className="plain">Optional. 15 characters.</span>
            </div>
            <div className="field span-2">
              <label>Address</label>
              <textarea
                rows={2}
                value={form.address}
                onChange={(e) => setForm({ ...form, address: e.target.value })}
              />
            </div>
          </div>
          {formErr && <div className="formerror">{formErr}</div>}
          <div className="row">
            <button className="primary" onClick={() => void submit()} disabled={busy}>
              Save Company
            </button>
            {companies.length === 0 && (
              <button onClick={() => void createDemo()} disabled={busy}>
                Load Sample Company
              </button>
            )}
            {companies.length > 0 && (
              <button onClick={() => setMode("list")}>Cancel</button>
            )}
          </div>
        </div>
      </Screen>
    );
  }

  return (
    <Screen
      title="Select Company"
      hints={[
        { key: "↑↓", label: "Select" },
        { key: "Enter", label: "Open" },
        { key: "N", label: "New Company" },
        { key: "S", label: "Sample Company" },
        { key: "D", label: "Delete" },
        { key: "Q", label: "Quit" },
      ]}
    >
      <div className="row no-print" style={{ marginBottom: 8 }}>
        <button className="primary" onClick={newForm}>
          New Company (N)
        </button>
        <button onClick={() => void createDemo()} disabled={busy}>
          Load Sample (S)
        </button>
        <button
          onClick={() => {
            const c = companies[sel];
            if (c) onOpen(c);
          }}
          disabled={!companies[sel]}
        >
          Open (Enter)
        </button>
        <button className="danger" onClick={() => void removeSelected()} disabled={!companies[sel]}>
          Delete (D)
        </button>
      </div>
      <div className="table-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th>Company</th>
              <th>Financial Year</th>
              <th>State / GSTIN</th>
              <th>Address</th>
              <th>
                <span className="sr-only">Actions</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {companies.map((c, i) => (
              <tr
                key={c.id}
                className={i === sel ? "sel" : ""}
                onClick={() => setSel(i)}
                onDoubleClick={() => onOpen(c)}
              >
                <td>{c.name}</td>
                <td>
                  {formatDate(c.books_from)} to {formatDate(c.fy_end)}
                </td>
                <td>
                  {c.state || "—"}
                  {c.gstin ? ` · ${c.gstin}` : ""}
                </td>
                <td>{c.address}</td>
                <td style={{ textAlign: "right" }}>
                  <button
                    className="small"
                    onClick={(e) => {
                      e.stopPropagation();
                      onOpen(c);
                    }}
                  >
                    Open
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="state-msg">
        Use the buttons above, or press N for a new company and S for a sample company with demo
        data. Double-click a row to open it.
      </div>
    </Screen>
  );
}
