import { useEffect, useState } from "react";
import {
  api,
  errMsg,
  type Company,
  type Godown,
  type Group,
  type ImportFileList,
  type ImportPreview,
  type ImportResult,
  type Ledger,
  type StockGroup,
  type StockItem,
  type Unit,
  type VoucherPrefix,
} from "../api";
import { Combobox, Loading, Modal, Screen, isTyping, useGlobalKeys } from "../components";
import { confirmDialog } from "../confirm";
import { amountTooLarge, drCr, formatPaise, formatQty, formatRateBp, parseAmount, parseQty, parseRateBp } from "../format";
import { GST_RATES, INDIAN_STATES, gstTypeLabel } from "../gst";
import { BomView, CostCentresView } from "./Phase6";

interface BaseProps {
  company: Company;
  onBack: () => void;
  notify: (t: string) => void;
  fail: (t: string) => void;
  onCompanyUpdated?: (c: Company) => void;
}

type Sub =
  | "menu"
  | "groups"
  | "ledgers"
  | "stock_groups"
  | "units"
  | "stock_items"
  | "godowns"
  | "numbering"
  | "bom"
  | "cost_centres";

function sectionOf(nature: string): string {
  return nature === "income" || nature === "expense" ? "P & L" : "Balance Sheet";
}

/** Primary system key of a group, following one custom-group level. */
function effectiveGroupKey(g: Group | undefined, groups: Group[]): string | null {
  if (!g) return null;
  if (g.is_primary) return g.system_key;
  const parent = groups.find((p) => p.id === g.primary_id);
  return parent?.system_key ?? null;
}

export default function Masters(props: BaseProps) {
  const { company, onBack } = props;
  const [sub, setSub] = useState<Sub>("menu");
  const [sel, setSel] = useState(0);
  const items: { key: string; label: string; desc: string; sub: Sub }[] = [
    { key: "G", label: "Groups", desc: "Ledger groups", sub: "groups" },
    { key: "L", label: "Ledgers", desc: "Accounts with opening balances", sub: "ledgers" },
    { key: "S", label: "Stock Groups", desc: "Inventory classification", sub: "stock_groups" },
    { key: "U", label: "Units", desc: "Quantity units", sub: "units" },
    { key: "I", label: "Stock Items", desc: "Items & opening stock", sub: "stock_items" },
    { key: "W", label: "Godowns", desc: "Stock locations", sub: "godowns" },
    { key: "V", label: "Voucher Numbering", desc: "Prefixes for voucher numbers", sub: "numbering" },
    { key: "B", label: "Bills of Material", desc: "Components for a finished item", sub: "bom" },
    { key: "C", label: "Cost Centres", desc: "Optional cost categories and centres", sub: "cost_centres" },
  ];

  useGlobalKeys(
    (e) => {
      if (sub !== "menu" || isTyping(e)) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, items.length - 1));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key === "Enter") {
        e.preventDefault();
        setSub(items[sel].sub);
      } else if (e.key === "Escape") {
        e.preventDefault();
        onBack();
      } else {
        const k = e.key.toUpperCase();
        const idx = items.findIndex((it) => it.key === k);
        if (idx >= 0) {
          e.preventDefault();
          setSel(idx);
          setSub(items[idx].sub);
        }
      }
    },
    [sub, sel]
  );

  if (sub === "groups") return <GroupList {...props} onBack={() => setSub("menu")} />;
  if (sub === "ledgers") return <LedgerList {...props} onBack={() => setSub("menu")} />;
  if (sub === "stock_groups") return <StockGroupList {...props} onBack={() => setSub("menu")} />;
  if (sub === "units") return <UnitList {...props} onBack={() => setSub("menu")} />;
  if (sub === "stock_items") return <StockItemList {...props} onBack={() => setSub("menu")} />;
  if (sub === "godowns") return <GodownList {...props} onBack={() => setSub("menu")} />;
  if (sub === "numbering") return <NumberingView {...props} onBack={() => setSub("menu")} />;
  if (sub === "bom") return <BomView {...props} onBack={() => setSub("menu")} />;
  if (sub === "cost_centres")
    return (
      <CostCentresView
        {...props}
        onCompanyUpdated={props.onCompanyUpdated}
        onBack={() => setSub("menu")}
      />
    );

  return (
    <Screen
      title="Masters"
      hints={[
        { key: "↑↓", label: "Move" },
        { key: "Enter", label: "Select" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <ul className="menu" role="listbox" aria-label="Masters">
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
                setSub(it.sub);
              }
            }}
            onDoubleClick={() => setSub(it.sub)}
          >
            <span className="key">{it.key}</span>
            <span>{it.label}</span>
            <span className="desc">{it.desc}</span>
          </li>
        ))}
      </ul>
      <div className="state-msg">
        Accounting masters: Groups and Ledgers. Inventory masters: Stock Groups, Units and Stock
        Items. Company: {company.name}
      </div>
    </Screen>
  );
}

// ---------------- Voucher Numbering ----------------

function NumberingView({ company, onBack, notify, fail }: BaseProps) {
  const [rows, setRows] = useState<VoucherPrefix[]>([]);
  const [vals, setVals] = useState<Record<string, string>>({});
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState(false);
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    let cancelled = false;
    api
      .listVoucherPrefixes(company.id)
      .then((ps) => {
        if (cancelled) return;
        setRows(ps);
        const v: Record<string, string> = {};
        for (const p of ps) v[p.voucher_type] = p.prefix;
        setVals(v);
        setLoaded(true);
      })
      .catch((e) => {
        if (cancelled) return;
        fail(errMsg(e));
        setLoaded(true);
      });
    return () => {
      cancelled = true;
    };
  }, [company.id]);

  async function saveRow(r: VoucherPrefix) {
    if (busy) return;
    setBusy(true);
    setMsg("");
    try {
      const p = await api.setVoucherPrefix(company.id, r.voucher_type, vals[r.voucher_type] ?? "");
      setRows((rs) => rs.map((x) => (x.voucher_type === p.voucher_type ? p : x)));
      setVals((v) => ({ ...v, [p.voucher_type]: p.prefix }));
      setMsg(`${p.title} prefix ${p.prefix ? `saved: ${p.prefix}` : "cleared"}.`);
      notify(`${p.title} prefix ${p.prefix ? `saved: ${p.prefix}` : "cleared"}.`);
    } catch (e) {
      setMsg(errMsg(e));
      fail(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  useGlobalKeys(
    (e) => {
      if (e.key === "Escape" && !isTyping(e)) {
        e.preventDefault();
        onBack();
      }
    },
    [onBack]
  );

  return (
    <Screen title="Voucher Numbering" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="state-msg" style={{ marginTop: 0 }}>
        Prefix shows before the number, for example SI/1. Numbers stay auto unless you type one on
        create. Up to 10 characters: letters, digits, - _ and /.
      </div>
      {msg && <div className="state-msg">{msg}</div>}
      {loaded && (
        <div className="table-wrap">
          <table className="grid">
            <thead>
              <tr>
                <th>Voucher Type</th>
                <th>Prefix</th>
                <th>Example</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.voucher_type}>
                  <td>{r.title}</td>
                  <td>
                    <input
                      type="text"
                      value={vals[r.voucher_type] ?? ""}
                      maxLength={10}
                      placeholder="No prefix"
                      style={{ maxWidth: 160 }}
                      onChange={(e) =>
                        setVals((v) => ({ ...v, [r.voucher_type]: e.target.value }))
                      }
                    />
                  </td>
                  <td className="plain">{(vals[r.voucher_type] ?? "") + "1"}</td>
                  <td style={{ textAlign: "right" }}>
                    <button
                      className="small primary"
                      disabled={busy}
                      onClick={() => void saveRow(r)}
                    >
                      Save
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Screen>
  );
}

// ---------------- CSV Import modal ----------------

function GodownList({ company, onBack, notify, fail }: BaseProps) {
  const [rows, setRows] = useState<Godown[]>([]);
  const [name, setName] = useState("");
  const [sel, setSel] = useState(0);
  const [busy, setBusy] = useState(false);

  const load = async () => {
    try {
      setRows(await api.listGodowns(company.id));
    } catch (e) {
      fail(errMsg(e));
    }
  };
  useEffect(() => {
    void load();
  }, [company.id]);

  async function add() {
    if (busy) return;
    if (!name.trim()) {
      fail("Enter a godown name.");
      return;
    }
    setBusy(true);
    try {
      await api.createGodown({ company_id: company.id, name: name.trim() });
      setName("");
      await load();
      notify(`Godown '${name.trim()}' saved.`);
    } catch (e) {
      fail(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function remove() {
    const g = rows[sel];
    if (!g) return;
    if (!await confirmDialog(`Delete godown '${g.name}'?`)) return;
    try {
      await api.deleteGodown(g.id);
      await load();
      notify(`Godown '${g.name}' deleted.`);
    } catch (e) {
      fail(errMsg(e));
    }
  }

  useGlobalKeys(
    (e) => {
      if (isTyping(e)) return;
      if (e.key.toLowerCase() === "n") {
        e.preventDefault();
        const el = document.getElementById("godown-name");
        el?.focus();
      } else if (e.key.toLowerCase() === "d") {
        e.preventDefault();
        void remove();
      } else if (e.key === "Escape") {
        e.preventDefault();
        onBack();
      }
    },
    [rows, sel]
  );

  return (
    <Screen
      title="Godowns"
      hints={[
        { key: "Enter", label: "Add" },
        { key: "D", label: "Delete" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <div className="row no-print" style={{ marginBottom: 8 }}>
        <input
          id="godown-name"
          type="text"
          value={name}
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              void add();
            } else if (e.key === "Escape") {
              e.preventDefault();
              onBack();
            }
          }}
          placeholder="New godown name (for example Store)"
          style={{ maxWidth: 300 }}
        />
        <button className="primary" onClick={() => void add()} disabled={busy}>
          Add Godown
        </button>
      </div>
      <div className="table-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th>Godown</th>
              <th>Type</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((g, i) => (
              <tr key={g.id} className={i === sel ? "sel" : ""} onClick={() => setSel(i)}>
                <td>{g.name}</td>
                <td>{g.is_primary ? "Primary" : "—"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="state-msg">
        Godowns are stock locations. The primary godown is Main. Use a Stock Journal to move stock
        between godowns.
      </div>
    </Screen>
  );
}

function ImportModal({
  company,
  kind,
  onClose,
  onImported,
  fail,
}: {
  company: Company;
  kind: "ledgers" | "stock_items";
  onClose: () => void;
  onImported: (res: ImportResult) => void;
  fail: (t: string) => void;
}) {
  const [list, setList] = useState<ImportFileList | null>(null);
  const [file, setFile] = useState("");
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [updateExisting, setUpdateExisting] = useState(false);
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(false);
  const label = kind === "ledgers" ? "Ledgers" : "Stock Items";
  const expected =
    kind === "ledgers"
      ? "Name, Group, Opening Balance, GSTIN, State, GST Tax Type, Address, Credit Days, Bank Name, Bank Account, Bank IFSC, Bank Branch, Interest Rate %, Grace Days"
      : "Name, Stock Group, Unit, Opening Qty, Opening Rate, HSN, GST Rate";

  async function refresh() {
    setErr("");
    try {
      const l = await api.listImportFiles();
      setList(l);
      setFile((cur) => {
        if (cur && !l.files.includes(cur)) {
          setPreview(null);
          return "";
        }
        return cur;
      });
    } catch (e) {
      setErr(errMsg(e));
    }
  }

  useEffect(() => {
    void refresh();
  }, []);

  async function choose(name: string, upd: boolean) {
    setFile(name);
    setPreview(null);
    setErr("");
    setLoading(true);
    try {
      setPreview(await api.previewImportCsv(company.id, kind, name, upd));
    } catch (e) {
      setErr(errMsg(e));
    } finally {
      setLoading(false);
    }
  }

  function toggleUpdate(next: boolean) {
    if (busy) return;
    setUpdateExisting(next);
    if (file) void choose(file, next);
  }

  async function runImport() {
    if (busy || !preview || preview.error_count > 0) return;
    setBusy(true);
    setErr("");
    try {
      const res = await api.importCsv(company.id, kind, preview.file_name, updateExisting);
      onImported(res);
    } catch (e) {
      setErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  useGlobalKeys(
    (e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        if (!busy) onClose();
      }
    },
    [busy, onClose]
  );

  return (
    <Modal
      open
      onClose={() => !busy && onClose()}
      width={980}
      maxWidth="94vw"
      labelledBy="import-title"
    >
      <>
        <h3 id="import-title" style={{ marginTop: 0, color: "var(--peacock)" }}>
          Import {label}
        </h3>
        <div className="state-msg" style={{ marginTop: 0 }}>
          Folder: <b>{list?.dir ?? "..."}</b>
          <br />
          Use a .csv or .xlsx file (first sheet). Columns: {expected}. First row is the header.
          If any row has an error, nothing is imported.
          {kind === "ledgers" && (
            <>
              {" "}The old 12-column header without Interest Rate % and Grace Days is also
              accepted.
            </>
          )}
        </div>
        {err && <div className="formerror">{err}</div>}
        <div className="row" style={{ alignItems: "center" }}>
          <label style={{ display: "flex", gap: 6, alignItems: "center" }}>
            <input
              type="checkbox"
              autoFocus
              checked={updateExisting}
              disabled={busy || loading}
              onChange={(e) => toggleUpdate(e.target.checked)}
            />
            Update existing masters (row name already exists)
          </label>
          <span className="plain">
            Off: an existing name is an error. On: the row updates that ledger or item.
          </span>
        </div>
        <div className="row" style={{ alignItems: "center" }}>
          <span className="plain">Files:</span>
          {list?.files.map((f) => (
            <button
              key={f}
              className={f === file ? "primary" : ""}
              disabled={busy || loading}
              onClick={() => void choose(f, updateExisting)}
            >
              {f}
            </button>
          ))}
          {list && list.files.length === 0 && (
            <span className="state-msg" style={{ marginTop: 0 }}>
              No .csv or .xlsx files in the imports folder. Put a .csv or .xlsx file in the
              folder shown above.
            </span>
          )}
          <button onClick={() => void refresh()} disabled={busy}>
            Refresh List
          </button>
        </div>
        {loading && <Loading text="Loading preview..." />}
        {preview && (
          <>
            <div className="summary-chips">
              <span>
                File: <b>{preview.file_name}</b>
              </span>
              <span>
                Rows: <b>{preview.rows.length}</b>
              </span>
              <span>
                Valid: <b>{preview.valid_count}</b>
              </span>
              <span>
                New: <b>{preview.create_count}</b>
              </span>
              <span>
                Update: <b>{preview.update_count}</b>
              </span>
              <span className={preview.error_count > 0 ? "neg" : ""}>
                Errors: <b>{preview.error_count}</b>
              </span>
            </div>
            <div className="table-wrap" style={{ maxHeight: 320, overflowY: "auto" }}>
              <table className="grid">
                <thead>
                  <tr>
                    <th>Row</th>
                    <th>Action</th>
                    {preview.header.map((h, i) => (
                      <th key={i}>{h}</th>
                    ))}
                    <th>Errors</th>
                  </tr>
                </thead>
                <tbody>
                  {preview.rows.map((r) => (
                    <tr key={r.row_number} className={r.errors.length > 0 ? "negative" : ""}>
                      <td>{r.row_number}</td>
                      <td>
                        {r.action === "create" ? "New" : r.action === "update" ? "Update" : "Error"}
                      </td>
                      {preview.header.map((_, i) => (
                        <td key={i}>{r.values[i] ?? ""}</td>
                      ))}
                      <td>{r.errors.length > 0 ? r.errors.join(" ") : "OK"}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        )}
        <div className="row" style={{ marginTop: 12 }}>
          <button onClick={onClose} disabled={busy}>
            Close (Esc)
          </button>
          <button
            className="primary"
            disabled={busy || !preview || preview.error_count > 0 || preview.rows.length === 0}
            onClick={() => void runImport()}
          >
            {busy ? "Importing..." : "Import All"}
          </button>
        </div>
      </>
    </Modal>
  );
}

// ---------------- Ledgers ----------------

function LedgerList({ company, onBack, notify, fail }: BaseProps) {
  const [ledgers, setLedgers] = useState<Ledger[]>([]);
  const [groups, setGroups] = useState<Group[]>([]);
  const [sel, setSel] = useState(0);
  const [inForm, setInForm] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [editing, setEditing] = useState<Ledger | null>(null);
  const [name, setName] = useState("");
  const [groupId, setGroupId] = useState(0);
  const [amount, setAmount] = useState("");
  const [side, setSide] = useState<"dr" | "cr">("dr");
  const [gstin, setGstin] = useState("");
  const [stateName, setStateName] = useState("");
  const [address, setAddress] = useState("");
  const [gstType, setGstType] = useState("");
  const [creditDays, setCreditDays] = useState("0");
  const [interestRate, setInterestRate] = useState("0");
  const [interestGraceDays, setInterestGraceDays] = useState("0");
  const [bankName, setBankName] = useState("");
  const [bankAccount, setBankAccount] = useState("");
  const [bankIfsc, setBankIfsc] = useState("");
  const [bankBranch, setBankBranch] = useState("");
  const [formErr, setFormErr] = useState("");
  const [busy, setBusy] = useState(false);

  const load = async () => {
    try {
      const [ls, gs] = await Promise.all([
        api.listLedgers(company.id),
        api.listGroups(company.id),
      ]);
      setLedgers(ls);
      setGroups(gs);
    } catch (e) {
      fail(errMsg(e));
    }
  };
  useEffect(() => {
    void load();
  }, [company.id]);
  useEffect(() => {
    setSel((s) => Math.min(s, Math.max(ledgers.length - 1, 0)));
  }, [ledgers.length]);

  const allowedGroups = groups.filter(
    (g) => !(g.is_primary && g.system_key === "stock_in_hand")
  );
  const groupOptions = allowedGroups.map((g) => ({
    id: g.id,
    label: g.name,
    sub: sectionOf(g.nature),
  }));
  const selectedGroupKey = effectiveGroupKey(groups.find((g) => g.id === groupId), groups);

  const openNew = () => {
    setEditing(null);
    setName("");
    setGroupId(allowedGroups[0]?.id ?? 0);
    setAmount("");
    setSide("dr");
    setGstin("");
    setStateName("");
    setAddress("");
    setGstType("");
    setCreditDays("0");
    setInterestRate("0");
    setInterestGraceDays("0");
    setBankName("");
    setBankAccount("");
    setBankIfsc("");
    setBankBranch("");
    setFormErr("");
    setInForm(true);
  };
  const openEdit = (l: Ledger) => {
    setEditing(l);
    setName(l.name);
    setGroupId(l.group_id);
    setAmount((Math.abs(l.opening_balance) / 100).toFixed(2));
    setSide(l.opening_balance < 0 ? "cr" : "dr");
    setGstin(l.gstin);
    setStateName(l.state);
    setAddress(l.address ?? "");
    setGstType(l.gst_type ?? "");
    setCreditDays(String(l.credit_days ?? 0));
    setInterestRate(formatRateBp(l.interest_rate ?? 0));
    setInterestGraceDays(String(l.interest_grace_days ?? 0));
    setBankName(l.bank_name ?? "");
    setBankAccount(l.bank_account ?? "");
    setBankIfsc(l.bank_ifsc ?? "");
    setBankBranch(l.bank_branch ?? "");
    setFormErr("");
    setInForm(true);
  };

  async function save() {
    if (busy) return;
    if (!name.trim()) {
      setFormErr("Ledger name is required.");
      return;
    }
    if (!groupId) {
      setFormErr("Select a ledger group.");
      return;
    }
    if (amountTooLarge(amount)) {
      setFormErr("Amount is too large.");
      return;
    }
    const p = parseAmount(amount);
    if (isNaN(p)) {
      setFormErr("Enter a valid opening balance amount.");
      return;
    }
    const cdRaw = creditDays.trim() === "" ? "0" : creditDays.trim();
    const cd = /^\d+$/.test(cdRaw) ? Number(cdRaw) : NaN;
    if (isNaN(cd) || cd < 0 || cd > 365) {
      setFormErr("Credit days must be between 0 and 365.");
      return;
    }
    const rateBp = parseRateBp(interestRate);
    if (isNaN(rateBp) || rateBp < 0 || rateBp > 10000) {
      setFormErr("Interest rate must be between 0 and 100.");
      return;
    }
    const gdRaw = interestGraceDays.trim() === "" ? "0" : interestGraceDays.trim();
    const gd = /^\d+$/.test(gdRaw) ? Number(gdRaw) : NaN;
    if (isNaN(gd) || gd < 0 || gd > 365) {
      setFormErr("Grace days must be between 0 and 365.");
      return;
    }
    const opening = side === "dr" ? p : -p;
    setBusy(true);
    try {
      const input = {
        company_id: company.id,
        name: name.trim(),
        group_id: groupId,
        opening_balance: opening,
        gstin: gstin.trim(),
        state: stateName.trim(),
        address: address.trim(),
        gst_type: gstType,
        credit_days: cd,
        interest_rate: rateBp,
        interest_grace_days: gd,
        bank_name: bankName.trim(),
        bank_account: bankAccount.trim(),
        bank_ifsc: bankIfsc.trim().toUpperCase(),
        bank_branch: bankBranch.trim(),
      };
      if (editing) await api.updateLedger(editing.id, input);
      else await api.createLedger(input);
      await load();
      setInForm(false);
      notify(`Ledger '${name.trim()}' saved.`);
    } catch (e) {
      setFormErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function removeSelected() {
    const l = ledgers[sel];
    if (!l) return;
    if (!await confirmDialog(`Delete ledger '${l.name}'?`)) return;
    try {
      await api.deleteLedger(l.id);
      await load();
      notify(`Ledger '${l.name}' deleted.`);
    } catch (e) {
      fail(errMsg(e));
    }
  }

  useGlobalKeys(
    (e) => {
      if (inForm || importOpen || isTyping(e)) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, Math.max(ledgers.length - 1, 0)));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key === "Enter") {
        e.preventDefault();
        const l = ledgers[sel];
        if (l) openEdit(l);
        else openNew();
      } else if (e.key.toLowerCase() === "n") {
        e.preventDefault();
        openNew();
      } else if (e.key.toLowerCase() === "d") {
        e.preventDefault();
        void removeSelected();
      } else if (e.key.toLowerCase() === "i") {
        e.preventDefault();
        setImportOpen(true);
      } else if (e.key === "Escape") {
        e.preventDefault();
        onBack();
      }
    },
    [inForm, importOpen, sel, ledgers]
  );

  if (inForm) {
    return (
      <Screen
        title={editing ? "Ledger Alteration" : "Ledger Creation"}
        hints={[{ key: "Ctrl+S", label: "Save" }, { key: "Esc", label: "Back" }]}
      >
        <div
          className="form"
          tabIndex={-1}
          onKeyDown={(e) => {
            if (e.ctrlKey && (e.key === "s" || e.key === "a")) {
              e.preventDefault();
              void save();
            } else if (e.key === "Escape") {
              e.preventDefault();
              setInForm(false);
            }
          }}
        >
          <div className="field">
            <label>Name *</label>
            <input
              type="text"
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. Rent, Cash, Ramesh Traders"
            />
          </div>
          <div className="field">
            <label>Under Group *</label>
            <Combobox
              options={groupOptions}
              value={groupId || null}
              onChange={(id) => setGroupId(id ?? 0)}
              placeholder="Type group name..."
            />
            {groupId > 0 && (
              <span className="plain">
                {allowedGroups.find((g) => g.id === groupId)?.name ?? ""}
              </span>
            )}
          </div>
          <div className="field">
            <label>Opening Balance</label>
            <input
              type="text"
              inputMode="decimal"
              className="num"
              style={{ maxWidth: 160 }}
              value={amount}
              onChange={(e) => setAmount(e.target.value)}
              placeholder="0.00"
            />
            <select value={side} onChange={(e) => setSide(e.target.value as "dr" | "cr")}>
              <option value="dr">Dr</option>
              <option value="cr">Cr</option>
            </select>
          </div>
          <div className="field">
            <label>GSTIN</label>
            <input
              type="text"
              value={gstin}
              onChange={(e) => setGstin(e.target.value.toUpperCase())}
              placeholder="e.g. 27AAAPR1234A1Z5"
              style={{ maxWidth: 220 }}
            />
            <span className="plain">Optional. For parties and the company.</span>
          </div>
          <div className="field">
            <label>State</label>
            <input
              type="text"
              list="ledger-state-list"
              value={stateName}
              onChange={(e) => setStateName(e.target.value)}
              placeholder="e.g. Maharashtra"
            />
            <datalist id="ledger-state-list">
              {INDIAN_STATES.map((s) => (
                <option key={s} value={s} />
              ))}
            </datalist>
            <span className="plain">
              {stateName.trim() === ""
                ? "Empty state = same state as the company (CGST + SGST)."
                : `Place of supply: ${stateName.trim()}`}
            </span>
          </div>
          <div className="field">
            <label>Address</label>
            <textarea
              rows={2}
              value={address}
              onChange={(e) => setAddress(e.target.value)}
              placeholder="Optional. Printed on invoices."
            />
          </div>
          <div className="field">
            <label>Credit Days</label>
            <input
              type="text"
              inputMode="numeric"
              className="num"
              style={{ maxWidth: 100 }}
              value={creditDays}
              onChange={(e) => setCreditDays(e.target.value)}
              placeholder="0"
            />
            <span className="plain">
              Days added to bill date for due date. 0 = due on bill date.
            </span>
          </div>
          <div className="field">
            <label>Interest % p.a.</label>
            <input
              type="text"
              inputMode="decimal"
              className="num"
              style={{ maxWidth: 100 }}
              value={interestRate}
              onChange={(e) => setInterestRate(e.target.value)}
              placeholder="0"
            />
            <span className="plain">
              Simple interest on overdue bills (0 = no interest). Up to 2 decimals.
            </span>
          </div>
          <div className="field">
            <label>Grace Days</label>
            <input
              type="text"
              inputMode="numeric"
              className="num"
              style={{ maxWidth: 100 }}
              value={interestGraceDays}
              onChange={(e) => setInterestGraceDays(e.target.value)}
              placeholder="0"
            />
            <span className="plain">
              Days after the due date before interest starts. 0 = interest from the due date.
            </span>
          </div>
          {selectedGroupKey === "bank" && (
            <>
              <div className="field">
                <label>Bank Details</label>
                <span className="plain">
                  Shown on the ledger and used for bank reconciliation.
                </span>
              </div>
              <div className="field">
                <label>Bank Name</label>
                <input
                  type="text"
                  value={bankName}
                  onChange={(e) => setBankName(e.target.value)}
                  placeholder="e.g. State Bank of India"
                />
              </div>
              <div className="field">
                <label>Account Number</label>
                <input
                  type="text"
                  value={bankAccount}
                  onChange={(e) => setBankAccount(e.target.value)}
                  placeholder="e.g. 0011223344"
                  style={{ maxWidth: 240 }}
                />
              </div>
              <div className="field">
                <label>IFSC</label>
                <input
                  type="text"
                  value={bankIfsc}
                  onChange={(e) => setBankIfsc(e.target.value.toUpperCase())}
                  placeholder="e.g. SBIN0001234"
                  style={{ maxWidth: 180 }}
                />
              </div>
              <div className="field">
                <label>Branch</label>
                <input
                  type="text"
                  value={bankBranch}
                  onChange={(e) => setBankBranch(e.target.value)}
                  placeholder="e.g. Pune Main"
                />
              </div>
            </>
          )}
          <div className="field">
            <label>GST Tax Ledger Type</label>
            <select value={gstType} onChange={(e) => setGstType(e.target.value)}>
              <option value="">None</option>
              <option value="cgst">CGST</option>
              <option value="sgst">SGST</option>
              <option value="igst">IGST</option>
            </select>
            <span className="plain">
              Use CGST / SGST / IGST only for tax ledgers under Duties &amp; Taxes.
              {effectiveGroupKey(groups.find((g) => g.id === groupId), groups) !== "duties_taxes" &&
                gstType !== "" &&
                " Move the ledger under Duties & Taxes or clear this field."}
            </span>
          </div>
          <div className="state-msg">
            Opening balances are the balances at the start of the books. Use Dr for assets and
            expenses, Cr for liabilities, capital and income.
          </div>
          {formErr && <div className="formerror">{formErr}</div>}
          <div className="row">
            <button className="primary" onClick={() => void save()} disabled={busy}>
              Save Ledger
            </button>
            <button onClick={() => setInForm(false)}>Cancel</button>
          </div>
        </div>
      </Screen>
    );
  }

  return (
    <>
    <Screen
      title="Ledgers"
      hints={[
        { key: "↑↓", label: "Select" },
        { key: "Enter", label: "Alter" },
        { key: "N", label: "New Ledger" },
        { key: "D", label: "Delete" },
        { key: "I", label: "Import CSV" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <div className="row no-print" style={{ marginBottom: 8 }}>
        <button className="primary" onClick={openNew}>
          New Ledger (N)
        </button>
        <button onClick={() => setImportOpen(true)}>Import CSV (I)</button>
      </div>
      <div className="table-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th>Ledger</th>
              <th>Group</th>
              <th>GST</th>
              <th className="num">Opening Balance</th>
            </tr>
          </thead>
          <tbody>
            {ledgers.map((l, i) => (
              <tr
                key={l.id}
                className={i === sel ? "sel" : ""}
                onClick={() => setSel(i)}
                onDoubleClick={() => openEdit(l)}
              >
                <td>{l.name}</td>
                <td>{l.group_name}</td>
                <td>
                  {l.gst_type
                    ? `Tax ledger: ${gstTypeLabel(l.gst_type)}`
                    : [l.gstin, l.state].filter(Boolean).join(" · ") || "—"}
                </td>
                <td className="num">{drCr(l.opening_balance, company.currency)}</td>
              </tr>
            ))}
            {ledgers.length === 0 && (
              <tr>
                <td colSpan={4} className="plain">
                  No ledgers yet. Press N to create one.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </Screen>
      {importOpen && (
        <ImportModal
          company={company}
          kind="ledgers"
          fail={fail}
          onClose={() => setImportOpen(false)}
          onImported={(res) => {
            setImportOpen(false);
            const parts: string[] = [];
            if (res.created > 0) parts.push(`${res.created} new`);
            if (res.updated > 0) parts.push(`${res.updated} updated`);
            notify(
              `Imported ${res.imported} ledger(s)${parts.length ? ` (${parts.join(", ")})` : ""}.`
            );
            void load();
          }}
        />
      )}
    </>
  );
}

// ---------------- Groups ----------------

function GroupList({ company, onBack, notify, fail }: BaseProps) {
  const [groups, setGroups] = useState<Group[]>([]);
  const [sel, setSel] = useState(0);
  const [inForm, setInForm] = useState(false);
  const [name, setName] = useState("");
  const [primaryId, setPrimaryId] = useState(0);
  const [formErr, setFormErr] = useState("");
  const [busy, setBusy] = useState(false);

  const load = async () => {
    try {
      const gs = await api.listGroups(company.id);
      setGroups(gs);
    } catch (e) {
      fail(errMsg(e));
    }
  };
  useEffect(() => {
    void load();
  }, [company.id]);
  useEffect(() => {
    setSel((s) => Math.min(s, Math.max(groups.length - 1, 0)));
  }, [groups.length]);

  const primaries = groups.filter((g) => g.is_primary);
  const openNew = () => {
    setName("");
    setPrimaryId(primaries[0]?.id ?? 0);
    setFormErr("");
    setInForm(true);
  };

  async function save() {
    if (busy) return;
    if (!name.trim()) {
      setFormErr("Group name is required.");
      return;
    }
    if (!primaryId) {
      setFormErr("Select the primary group to place this group under.");
      return;
    }
    setBusy(true);
    try {
      await api.createGroup({ company_id: company.id, name: name.trim(), primary_id: primaryId });
      await load();
      setInForm(false);
      notify(`Group '${name.trim()}' created.`);
    } catch (e) {
      setFormErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function removeSelected() {
    const g = groups[sel];
    if (!g) return;
    if (!await confirmDialog(`Delete group '${g.name}'?`)) return;
    try {
      await api.deleteGroup(g.id);
      await load();
      notify(`Group '${g.name}' deleted.`);
    } catch (e) {
      fail(errMsg(e));
    }
  }

  useGlobalKeys(
    (e) => {
      if (inForm || isTyping(e)) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, Math.max(groups.length - 1, 0)));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key.toLowerCase() === "n") {
        e.preventDefault();
        openNew();
      } else if (e.key.toLowerCase() === "d") {
        e.preventDefault();
        void removeSelected();
      } else if (e.key === "Escape") {
        e.preventDefault();
        onBack();
      }
    },
    [inForm, sel, groups]
  );

  if (inForm) {
    const primaryOptions = primaries.map((g) => ({
      id: g.id,
      label: g.name,
      sub: sectionOf(g.nature),
    }));
    return (
      <Screen
        title="Group Creation"
        hints={[{ key: "Ctrl+S", label: "Save" }, { key: "Esc", label: "Back" }]}
      >
        <div
          className="form"
          tabIndex={-1}
          onKeyDown={(e) => {
            if (e.ctrlKey && (e.key === "s" || e.key === "a")) {
              e.preventDefault();
              void save();
            } else if (e.key === "Escape") {
              e.preventDefault();
              setInForm(false);
            }
          }}
        >
          <div className="field">
            <label>Group Name *</label>
            <input type="text" autoFocus value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div className="field">
            <label>Under Primary Group *</label>
            <Combobox
              options={primaryOptions}
              value={primaryId || null}
              onChange={(id) => setPrimaryId(id ?? 0)}
              placeholder="Type primary group..."
            />
          </div>
          <div className="state-msg">
            A custom group takes its nature (asset, liability, income, expense) from the primary
            group. Custom groups appear in reports and can hold ledgers, just like in Tally.
          </div>
          {formErr && <div className="formerror">{formErr}</div>}
          <div className="row">
            <button className="primary" onClick={() => void save()} disabled={busy}>
              Save Group
            </button>
            <button onClick={() => setInForm(false)}>Cancel</button>
          </div>
        </div>
      </Screen>
    );
  }

  return (
    <Screen
      title="Groups"
      hints={[
        { key: "↑↓", label: "Select" },
        { key: "N", label: "New Group" },
        { key: "D", label: "Delete Custom Group" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <div className="row no-print" style={{ marginBottom: 8 }}>
        <button className="primary" onClick={openNew}>
          New Group (N)
        </button>
      </div>
      <div className="table-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th>Group</th>
              <th>Under</th>
              <th>Type</th>
              <th>Section</th>
            </tr>
          </thead>
          <tbody>
            {groups.map((g, i) => (
              <tr key={g.id} className={i === sel ? "sel" : ""} onClick={() => setSel(i)}>
                <td>{g.name}</td>
                <td>{g.primary_name ?? "—"}</td>
                <td>{g.is_primary ? "Primary" : "Custom"}</td>
                <td>{sectionOf(g.nature)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </Screen>
  );
}

// ---------------- Stock groups ----------------

function StockGroupList({ company, onBack, notify, fail }: BaseProps) {
  const [groups, setGroups] = useState<StockGroup[]>([]);
  const [sel, setSel] = useState(0);
  const [inForm, setInForm] = useState(false);
  const [name, setName] = useState("");
  const [formErr, setFormErr] = useState("");
  const [busy, setBusy] = useState(false);

  const load = async () => {
    try {
      setGroups(await api.listStockGroups(company.id));
    } catch (e) {
      fail(errMsg(e));
    }
  };
  useEffect(() => {
    void load();
  }, [company.id]);
  useEffect(() => {
    setSel((s) => Math.min(s, Math.max(groups.length - 1, 0)));
  }, [groups.length]);

  async function save() {
    if (busy) return;
    if (!name.trim()) {
      setFormErr("Stock group name is required.");
      return;
    }
    setBusy(true);
    try {
      await api.createStockGroup({ company_id: company.id, name: name.trim() });
      await load();
      setInForm(false);
      notify(`Stock group '${name.trim()}' created.`);
    } catch (e) {
      setFormErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function removeSelected() {
    const g = groups[sel];
    if (!g) return;
    if (!await confirmDialog(`Delete stock group '${g.name}'?`)) return;
    try {
      await api.deleteStockGroup(g.id);
      await load();
      notify(`Stock group '${g.name}' deleted.`);
    } catch (e) {
      fail(errMsg(e));
    }
  }

  useGlobalKeys(
    (e) => {
      if (inForm || isTyping(e)) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, Math.max(groups.length - 1, 0)));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key.toLowerCase() === "n") {
        e.preventDefault();
        setName("");
        setFormErr("");
        setInForm(true);
      } else if (e.key.toLowerCase() === "d") {
        e.preventDefault();
        void removeSelected();
      } else if (e.key === "Escape") {
        e.preventDefault();
        onBack();
      }
    },
    [inForm, sel, groups]
  );

  if (inForm) {
    return (
      <Screen
        title="Stock Group Creation"
        hints={[{ key: "Ctrl+S", label: "Save" }, { key: "Esc", label: "Back" }]}
      >
        <div
          className="form"
          tabIndex={-1}
          onKeyDown={(e) => {
            if (e.ctrlKey && (e.key === "s" || e.key === "a")) {
              e.preventDefault();
              void save();
            } else if (e.key === "Escape") {
              e.preventDefault();
              setInForm(false);
            }
          }}
        >
          <div className="field">
            <label>Stock Group Name *</label>
            <input type="text" autoFocus value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          {formErr && <div className="formerror">{formErr}</div>}
          <div className="row">
            <button className="primary" onClick={() => void save()} disabled={busy}>
              Save Stock Group
            </button>
            <button onClick={() => setInForm(false)}>Cancel</button>
          </div>
        </div>
      </Screen>
    );
  }

  return (
    <Screen
      title="Stock Groups"
      hints={[
        { key: "↑↓", label: "Select" },
        { key: "N", label: "New Stock Group" },
        { key: "D", label: "Delete" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <table className="grid">
        <thead>
          <tr>
            <th>Stock Group</th>
            <th>Type</th>
          </tr>
        </thead>
        <tbody>
          {groups.map((g, i) => (
            <tr key={g.id} className={i === sel ? "sel" : ""} onClick={() => setSel(i)}>
              <td>{g.name}</td>
              <td>{g.is_primary ? "Primary" : "Custom"}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </Screen>
  );
}

// ---------------- Units ----------------

function UnitList({ company, onBack, notify, fail }: BaseProps) {
  const [units, setUnits] = useState<Unit[]>([]);
  const [sel, setSel] = useState(0);
  const [inForm, setInForm] = useState(false);
  const [name, setName] = useState("");
  const [decimals, setDecimals] = useState(0);
  const [formErr, setFormErr] = useState("");
  const [busy, setBusy] = useState(false);

  const load = async () => {
    try {
      setUnits(await api.listUnits(company.id));
    } catch (e) {
      fail(errMsg(e));
    }
  };
  useEffect(() => {
    void load();
  }, [company.id]);
  useEffect(() => {
    setSel((s) => Math.min(s, Math.max(units.length - 1, 0)));
  }, [units.length]);

  async function save() {
    if (busy) return;
    if (!name.trim()) {
      setFormErr("Unit name is required.");
      return;
    }
    setBusy(true);
    try {
      await api.createUnit({ company_id: company.id, name: name.trim(), decimals });
      await load();
      setInForm(false);
      notify(`Unit '${name.trim()}' created.`);
    } catch (e) {
      setFormErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function removeSelected() {
    const u = units[sel];
    if (!u) return;
    if (!await confirmDialog(`Delete unit '${u.name}'?`)) return;
    try {
      await api.deleteUnit(u.id);
      await load();
      notify(`Unit '${u.name}' deleted.`);
    } catch (e) {
      fail(errMsg(e));
    }
  }

  useGlobalKeys(
    (e) => {
      if (inForm || isTyping(e)) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, Math.max(units.length - 1, 0)));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key.toLowerCase() === "n") {
        e.preventDefault();
        setName("");
        setDecimals(0);
        setFormErr("");
        setInForm(true);
      } else if (e.key.toLowerCase() === "d") {
        e.preventDefault();
        void removeSelected();
      } else if (e.key === "Escape") {
        e.preventDefault();
        onBack();
      }
    },
    [inForm, sel, units]
  );

  if (inForm) {
    return (
      <Screen
        title="Unit Creation"
        hints={[{ key: "Ctrl+S", label: "Save" }, { key: "Esc", label: "Back" }]}
      >
        <div
          className="form"
          tabIndex={-1}
          onKeyDown={(e) => {
            if (e.ctrlKey && (e.key === "s" || e.key === "a")) {
              e.preventDefault();
              void save();
            } else if (e.key === "Escape") {
              e.preventDefault();
              setInForm(false);
            }
          }}
        >
          <div className="field">
            <label>Unit Name *</label>
            <input
              type="text"
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. Pcs, Kg, Box"
            />
          </div>
          <div className="field">
            <label>Decimal Places</label>
            <select value={decimals} onChange={(e) => setDecimals(Number(e.target.value))}>
              {[0, 1, 2, 3, 4].map((n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            </select>
          </div>
          {formErr && <div className="formerror">{formErr}</div>}
          <div className="row">
            <button className="primary" onClick={() => void save()} disabled={busy}>
              Save Unit
            </button>
            <button onClick={() => setInForm(false)}>Cancel</button>
          </div>
        </div>
      </Screen>
    );
  }

  return (
    <Screen
      title="Units"
      hints={[
        { key: "↑↓", label: "Select" },
        { key: "N", label: "New Unit" },
        { key: "D", label: "Delete" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <table className="grid">
        <thead>
          <tr>
            <th>Unit</th>
            <th>Decimal Places</th>
          </tr>
        </thead>
        <tbody>
          {units.map((u, i) => (
            <tr key={u.id} className={i === sel ? "sel" : ""} onClick={() => setSel(i)}>
              <td>{u.name}</td>
              <td>{u.decimals}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </Screen>
  );
}

// ---------------- Stock items ----------------

function StockItemList({ company, onBack, notify, fail }: BaseProps) {
  const [items, setItems] = useState<StockItem[]>([]);
  const [stockGroups, setStockGroups] = useState<StockGroup[]>([]);
  const [units, setUnits] = useState<Unit[]>([]);
  const [sel, setSel] = useState(0);
  const [inForm, setInForm] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [editing, setEditing] = useState<StockItem | null>(null);
  const [name, setName] = useState("");
  const [sgId, setSgId] = useState(0);
  const [unitId, setUnitId] = useState(0);
  const [qty, setQty] = useState("");
  const [rate, setRate] = useState("");
  const [hsn, setHsn] = useState("");
  const [gstRate, setGstRate] = useState("0");
  const [trackBatches, setTrackBatches] = useState(false);
  const [reorderLevel, setReorderLevel] = useState("0");
  const [formErr, setFormErr] = useState("");
  const [busy, setBusy] = useState(false);

  const load = async () => {
    try {
      const [its, sgs, us] = await Promise.all([
        api.listStockItems(company.id),
        api.listStockGroups(company.id),
        api.listUnits(company.id),
      ]);
      setItems(its);
      setStockGroups(sgs);
      setUnits(us);
    } catch (e) {
      fail(errMsg(e));
    }
  };
  useEffect(() => {
    void load();
  }, [company.id]);
  useEffect(() => {
    setSel((s) => Math.min(s, Math.max(items.length - 1, 0)));
  }, [items.length]);

  const sgOptions = stockGroups.map((g) => ({ id: g.id, label: g.name, sub: g.is_primary ? "Primary" : "Custom" }));
  const unitOptions = units.map((u) => ({ id: u.id, label: u.name, sub: `${u.decimals} decimals` }));

  const openNew = () => {
    setEditing(null);
    setName("");
    const primary = stockGroups.find((g) => g.is_primary) ?? stockGroups[0];
    setSgId(primary?.id ?? 0);
    setUnitId(units[0]?.id ?? 0);
    setQty("");
    setRate("");
    setHsn("");
    setGstRate("0");
    setTrackBatches(false);
    setReorderLevel("0");
    setFormErr("");
    setInForm(true);
  };
  const openEdit = (it: StockItem) => {
    setEditing(it);
    setName(it.name);
    setSgId(it.stock_group_id);
    setUnitId(it.unit_id);
    setQty(String(it.opening_qty));
    setRate((it.opening_rate / 100).toFixed(2));
    setHsn(it.hsn);
    setGstRate(String(it.gst_rate));
    setTrackBatches(it.track_batches);
    setReorderLevel(String(it.reorder_level));
    setFormErr("");
    setInForm(true);
  };

  async function save() {
    if (busy) return;
    if (!name.trim()) {
      setFormErr("Item name is required.");
      return;
    }
    if (!sgId) {
      setFormErr("Select a stock group.");
      return;
    }
    if (!unitId) {
      setFormErr("Select a unit.");
      return;
    }
    const q = qty.trim() === "" ? 0 : parseQty(qty);
    if (isNaN(q) || q < 0) {
      setFormErr("Opening quantity must be zero or more.");
      return;
    }
    const r = rate.trim() === "" ? 0 : parseAmount(rate);
    if (isNaN(r) || r < 0) {
      setFormErr("Opening rate must be zero or more.");
      return;
    }
    const gr = Number(gstRate);
    if (!isFinite(gr) || gr < 0 || gr > 100) {
      setFormErr("GST rate must be between 0 and 100.");
      return;
    }
    const rl = reorderLevel.trim() === "" ? 0 : parseQty(reorderLevel);
    if (isNaN(rl) || rl < 0) {
      setFormErr("Reorder level must be zero or more.");
      return;
    }
    setBusy(true);
    try {
      const input = {
        company_id: company.id,
        name: name.trim(),
        stock_group_id: sgId,
        unit_id: unitId,
        opening_qty: q,
        opening_rate: r,
        hsn: hsn.trim(),
        gst_rate: gr,
        track_batches: trackBatches,
        reorder_level: rl,
      };
      if (editing) await api.updateStockItem(editing.id, input);
      else await api.createStockItem(input);
      await load();
      setInForm(false);
      notify(`Stock item '${name.trim()}' saved.`);
    } catch (e) {
      setFormErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function removeSelected() {
    const it = items[sel];
    if (!it) return;
    if (!await confirmDialog(`Delete stock item '${it.name}'?`)) return;
    try {
      await api.deleteStockItem(it.id);
      await load();
      notify(`Stock item '${it.name}' deleted.`);
    } catch (e) {
      fail(errMsg(e));
    }
  }

  useGlobalKeys(
    (e) => {
      if (inForm || importOpen || isTyping(e)) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, Math.max(items.length - 1, 0)));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key === "Enter") {
        e.preventDefault();
        const it = items[sel];
        if (it) openEdit(it);
        else openNew();
      } else if (e.key.toLowerCase() === "n") {
        e.preventDefault();
        openNew();
      } else if (e.key.toLowerCase() === "d") {
        e.preventDefault();
        void removeSelected();
      } else if (e.key.toLowerCase() === "i") {
        e.preventDefault();
        setImportOpen(true);
      } else if (e.key === "Escape") {
        e.preventDefault();
        onBack();
      }
    },
    [inForm, importOpen, sel, items]
  );

  if (inForm) {
    const q = parseQty(qty);
    const r = parseAmount(rate);
    const preview = !isNaN(q) && !isNaN(r) ? formatPaise(Math.round(q * r), company.currency) : "—";
    return (
      <Screen
        title={editing ? "Stock Item Alteration" : "Stock Item Creation"}
        hints={[{ key: "Ctrl+S", label: "Save" }, { key: "Esc", label: "Back" }]}
      >
        <div
          className="form"
          tabIndex={-1}
          onKeyDown={(e) => {
            if (e.ctrlKey && (e.key === "s" || e.key === "a")) {
              e.preventDefault();
              void save();
            } else if (e.key === "Escape") {
              e.preventDefault();
              setInForm(false);
            }
          }}
        >
          <div className="field">
            <label>Name *</label>
            <input
              type="text"
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. Wireless Mouse"
            />
          </div>
          <div className="field">
            <label>Under Stock Group *</label>
            <Combobox
              options={sgOptions}
              value={sgId || null}
              onChange={(id) => setSgId(id ?? 0)}
              placeholder="Type stock group..."
            />
          </div>
          <div className="field">
            <label>Unit *</label>
            <Combobox
              options={unitOptions}
              value={unitId || null}
              onChange={(id) => setUnitId(id ?? 0)}
              placeholder="Type unit..."
            />
          </div>
          <div className="field">
            <label>Opening Quantity</label>
            <input
              type="text"
              inputMode="decimal"
              className="num"
              style={{ maxWidth: 160 }}
              value={qty}
              onChange={(e) => setQty(e.target.value)}
              placeholder="0"
            />
          </div>
          <div className="field">
            <label>Opening Rate</label>
            <input
              type="text"
              inputMode="decimal"
              className="num"
              style={{ maxWidth: 160 }}
              value={rate}
              onChange={(e) => setRate(e.target.value)}
              placeholder="0.00"
            />
            <span className="plain">per unit</span>
          </div>
          <div className="field">
            <label>Opening Value</label>
            <span className="plain">{preview}</span>
          </div>
          <div className="field">
            <label>HSN / SAC Code</label>
            <input
              type="text"
              value={hsn}
              onChange={(e) => setHsn(e.target.value)}
              placeholder="e.g. 8471"
              style={{ maxWidth: 160 }}
            />
          </div>
          <div className="field">
            <label>GST Rate</label>
            <select value={gstRate} onChange={(e) => setGstRate(e.target.value)}>
              {GST_RATES.map((r) => (
                <option key={r} value={String(r)}>
                  {r}%
                </option>
              ))}
            </select>
            <span className="plain">
              Sales and purchase vouchers add CGST + SGST or IGST from this rate.
            </span>
          </div>
          <div className="field">
            <label>Reorder Level</label>
            <input
              type="text"
              inputMode="decimal"
              className="num"
              style={{ width: 160, flex: "0 0 160px" }}
              value={reorderLevel}
              onChange={(e) => setReorderLevel(e.target.value)}
              placeholder="0"
            />
            <span className="plain">Stock Reorder report lists the item when closing stock is at or below this quantity.</span>
          </div>
          <div className="field">
            <label>
              <input
                type="checkbox"
                checked={trackBatches}
                onChange={(e) => setTrackBatches(e.target.checked)}
                style={{ marginRight: 6 }}
              />
              Batch-wise stock
            </label>
            <span className="plain">
              Sales consume batches first-expiry-first-out. Purchases need a batch number and expiry.
            </span>
          </div>
          <div className="state-msg">
            Closing stock is valued FIFO: opening stock is the first layer, then purchases. Batch-wise
            items are valued batch by batch. Opening stock value is not posted to a ledger, so the
            Trial Balance shows it as Difference in Opening Balances.
          </div>
          {formErr && <div className="formerror">{formErr}</div>}
          <div className="row">
            <button className="primary" onClick={() => void save()} disabled={busy}>
              Save Stock Item
            </button>
            <button onClick={() => setInForm(false)}>Cancel</button>
          </div>
        </div>
      </Screen>
    );
  }

  return (
    <>
    <Screen
      title="Stock Items"
      hints={[
        { key: "↑↓", label: "Select" },
        { key: "Enter", label: "Alter" },
        { key: "N", label: "New Stock Item" },
        { key: "D", label: "Delete" },
        { key: "I", label: "Import CSV" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <div className="row no-print" style={{ marginBottom: 8 }}>
        <button className="primary" onClick={openNew}>
          New Stock Item (N)
        </button>
        <button onClick={() => setImportOpen(true)}>Import CSV (I)</button>
      </div>
      <div className="table-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th>Stock Item</th>
              <th>Group</th>
              <th>Unit</th>
              <th>HSN</th>
              <th className="num">GST %</th>
              <th className="num">Opening Qty</th>
              <th className="num">Opening Rate</th>
              <th className="num">Opening Value</th>
              <th className="num">Reorder</th>
            </tr>
          </thead>
          <tbody>
            {items.map((it, i) => (
              <tr
                key={it.id}
                className={i === sel ? "sel" : ""}
                onClick={() => setSel(i)}
                onDoubleClick={() => openEdit(it)}
              >
                <td>{it.name}</td>
                <td>{it.stock_group_name}</td>
                <td>{it.unit_name}</td>
                <td>{it.hsn || "—"}</td>
                <td className="num">{it.gst_rate}%</td>
                <td className="num">{formatQty(it.opening_qty, it.unit_decimals)}</td>
                <td className="num">{formatPaise(it.opening_rate, company.currency)}</td>
                <td className="num">{formatPaise(it.opening_value, company.currency)}</td>
                <td className="num">
                  {it.reorder_level > 0 ? formatQty(it.reorder_level, it.unit_decimals) : "—"}
                  {it.track_batches && <div className="plain" style={{ fontSize: 11 }}>Batch-wise</div>}
                </td>
              </tr>
            ))}
            {items.length === 0 && (
              <tr>
                <td colSpan={9} className="plain">
                  No stock items yet. Press N to create one.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </Screen>
      {importOpen && (
        <ImportModal
          company={company}
          kind="stock_items"
          fail={fail}
          onClose={() => setImportOpen(false)}
          onImported={(res) => {
            setImportOpen(false);
            const parts: string[] = [];
            if (res.created > 0) parts.push(`${res.created} new`);
            if (res.updated > 0) parts.push(`${res.updated} updated`);
            notify(
              `Imported ${res.imported} stock item(s)${parts.length ? ` (${parts.join(", ")})` : ""}.`
            );
            void load();
          }}
        />
      )}
    </>
  );
}
