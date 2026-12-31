import { useEffect, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import {
  api,
  errMsg,
  voucherNoText,
  voucherTitle,
  type BomLineInput,
  type Company,
  type CostCategory,
  type CostCentre,
  type Godown,
  type Ledger,
  type OrderOption,
  type OrderOptionItem,
  type StockItem,
  type VoucherDetail,
  type VoucherInput,
} from "../api";
import { Combobox, DateInput, Screen, isTyping, useGlobalKeys } from "../components";
import { confirmDialog } from "../confirm";
import { defaultDate, formatDate, formatPaise, formatQty, parseAmount, parseQty, todayISO } from "../format";

function DateWarning({ date }: { date: string }) {
  if (date && date > todayISO()) {
    return <div className="state-msg">Warning: this date is in the future.</div>;
  }
  return null;
}

function CostCentreSelect({
  company,
  value,
  onChange,
}: {
  company: Company;
  value: number | null;
  onChange: (id: number | null) => void;
}) {
  const [centres, setCentres] = useState<CostCentre[]>([]);
  useEffect(() => {
    if (!company.cost_centres_enabled) return;
    api
      .listCostCentres(company.id)
      .then(setCentres)
      .catch(() => setCentres([]));
  }, [company.id, company.cost_centres_enabled]);
  if (!company.cost_centres_enabled) return null;
  return (
    <div className="inline-field">
      <label>Cost Centre</label>
      <select
        value={value ?? ""}
        onChange={(e) => onChange(e.target.value === "" ? null : Number(e.target.value))}
      >
        <option value="">None</option>
        {centres.map((c) => (
          <option key={c.id} value={c.id}>
            {c.name}
            {c.category_name ? ` (${c.category_name})` : ""}
          </option>
        ))}
      </select>
    </div>
  );
}

function useMasters(company: Company) {
  const [ledgers, setLedgers] = useState<Ledger[]>([]);
  const [items, setItems] = useState<StockItem[]>([]);
  const [godowns, setGodowns] = useState<Godown[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [err, setErr] = useState("");
  useEffect(() => {
    let cancelled = false;
    Promise.all([
      api.listLedgers(company.id),
      api.listStockItems(company.id),
      api.listGodowns(company.id),
    ])
      .then(([ls, is, gs]) => {
        if (cancelled) return;
        setLedgers(ls);
        setItems(is);
        setGodowns(gs);
        setLoaded(true);
      })
      .catch((e) => {
        if (cancelled) return;
        setErr(errMsg(e));
        setLoaded(true);
      });
    return () => {
      cancelled = true;
    };
  }, [company.id]);
  return { ledgers, items, godowns, loaded, err };
}

// ---------------- Bills of Material ----------------

export function BomView({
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
  const { items, loaded, err } = useMasters(company);
  const [parentId, setParentId] = useState<number | null>(null);
  const [rows, setRows] = useState<{ component_item_id: number | null; qty: string }[]>([]);
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!parentId) {
      setRows([]);
      return;
    }
    api
      .getBom(company.id, parentId)
      .then((b) =>
        setRows(
          b.lines.map((l) => ({
            component_item_id: l.component_item_id,
            qty: formatQty(l.qty, l.unit_decimals),
          }))
        )
      )
      .catch((e) => fail(errMsg(e)));
  }, [company.id, parentId]);

  async function save() {
    if (!parentId) {
      setMsg("Select the finished item first.");
      return;
    }
    const lines: BomLineInput[] = [];
    for (let i = 0; i < rows.length; i++) {
      const r = rows[i];
      if (!r.component_item_id) {
        setMsg(`Line ${i + 1}: select a component item.`);
        return;
      }
      const q = parseQty(r.qty);
      if (isNaN(q) || q <= 0) {
        setMsg(`Line ${i + 1}: enter a quantity greater than zero.`);
        return;
      }
      lines.push({ component_item_id: r.component_item_id, qty: q });
    }
    setBusy(true);
    setMsg("");
    try {
      const b = await api.saveBom({ company_id: company.id, parent_item_id: parentId, lines });
      setRows(
        b.lines.map((l) => ({
          component_item_id: l.component_item_id,
          qty: formatQty(l.qty, l.unit_decimals),
        }))
      );
      setMsg(`Bill of Material for ${b.parent_name} saved.`);
      notify(`Bill of Material for ${b.parent_name} saved.`);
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

  const itemOpts = items.map((i) => ({ id: i.id, label: i.name, sub: i.unit_name }));
  return (
    <Screen title="Bills of Material" hints={[{ key: "Ctrl+S", label: "Save" }, { key: "Esc", label: "Back" }]}>
      {!loaded ? (
        <div className="state-msg">Loading masters...</div>
      ) : (
        <div
          className="form"
          style={{ maxWidth: 900 }}
          tabIndex={-1}
          onKeyDown={(e: ReactKeyboardEvent<HTMLDivElement>) => {
            if (e.ctrlKey && e.key.toLowerCase() === "s") {
              e.preventDefault();
              void save();
            } else if (e.key === "Escape") {
              e.preventDefault();
              onBack();
            }
          }}
        >
          {err && <div className="state-msg">{err}</div>}
          <div className="doc-head">
            <div className="inline-field">
              <label>Finished Item</label>
              <Combobox options={itemOpts} value={parentId} onChange={setParentId} placeholder="Search finished item" />
            </div>
            <button className="primary" onClick={() => setRows((r) => [...r, { component_item_id: null, qty: "1" }])}>
              Add Component
            </button>
            <button className="primary" disabled={busy} onClick={() => void save()}>
              Save
            </button>
          </div>
          <table className="grid">
            <thead>
              <tr>
                <th>Component Item</th>
                <th className="num">Qty per Unit</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r, i) => (
                <tr key={i}>
                  <td>
                    <Combobox
                      options={itemOpts}
                      value={r.component_item_id}
                      onChange={(id) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, component_item_id: id } : x)))}
                      placeholder="Search component"
                    />
                  </td>
                  <td className="num">
                    <input
                      type="text"
                      inputMode="decimal"
                      value={r.qty}
                      onChange={(e) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, qty: e.target.value } : x)))}
                      style={{ width: 110, textAlign: "right" }}
                    />
                  </td>
                  <td>
                    <button className="danger" onClick={() => setRows((rs) => rs.filter((_, j) => j !== i))}>
                      Remove
                    </button>
                  </td>
                </tr>
              ))}
              {rows.length === 0 && (
                <tr>
                  <td colSpan={3} className="plain">
                    Select a finished item to load its BOM, or add components.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
          {msg && <div className="state-msg">{msg}</div>}
        </div>
      )}
    </Screen>
  );
}

// ---------------- Cost Centres ----------------

export function CostCentresView({
  company,
  onBack,
  notify,
  fail,
  onCompanyUpdated,
}: {
  company: Company;
  onBack: () => void;
  notify: (t: string) => void;
  fail: (t: string) => void;
  onCompanyUpdated?: (c: Company) => void;
}) {
  const [enabled, setEnabled] = useState(company.cost_centres_enabled);
  const [categories, setCategories] = useState<CostCategory[]>([]);
  const [centres, setCentres] = useState<CostCentre[]>([]);
  const [catName, setCatName] = useState("");
  const [centreName, setCentreName] = useState("");
  const [categoryId, setCategoryId] = useState<number | null>(null);
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState(false);

  async function reload() {
    try {
      const [cats, cs] = await Promise.all([
        api.listCostCategories(company.id),
        api.listCostCentres(company.id),
      ]);
      setCategories(cats);
      setCentres(cs);
    } catch (e) {
      fail(errMsg(e));
    }
  }
  useEffect(() => {
    void reload();
  }, [company.id]);

  async function toggle() {
    setBusy(true);
    setMsg("");
    try {
      const c = await api.setCostCentresEnabled(company.id, !enabled);
      setEnabled(c.cost_centres_enabled);
      onCompanyUpdated?.(c);
      notify(`Cost centres ${c.cost_centres_enabled ? "enabled" : "disabled"}.`);
    } catch (e) {
      setMsg(errMsg(e));
      fail(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function addCategory() {
    if (catName.trim() === "") {
      setMsg("Enter a category name.");
      return;
    }
    try {
      await api.createCostCategory({ company_id: company.id, name: catName.trim() });
      setCatName("");
      await reload();
      notify("Cost category added.");
    } catch (e) {
      setMsg(errMsg(e));
      fail(errMsg(e));
    }
  }

  async function addCentre() {
    if (centreName.trim() === "") {
      setMsg("Enter a cost centre name.");
      return;
    }
    try {
      await api.createCostCentre({
        company_id: company.id,
        name: centreName.trim(),
        category_id: categoryId,
      });
      setCentreName("");
      setCategoryId(null);
      await reload();
      notify("Cost centre added.");
    } catch (e) {
      setMsg(errMsg(e));
      fail(errMsg(e));
    }
  }

  async function removeCategory(id: number) {
    if (!await confirmDialog("Delete this cost category?")) return;
    try {
      await api.deleteCostCategory(id);
      await reload();
      notify("Cost category deleted.");
    } catch (e) {
      setMsg(errMsg(e));
      fail(errMsg(e));
    }
  }

  async function removeCentre(id: number) {
    if (!await confirmDialog("Delete this cost centre?")) return;
    try {
      await api.deleteCostCentre(id);
      await reload();
      notify("Cost centre deleted.");
    } catch (e) {
      setMsg(errMsg(e));
      fail(errMsg(e));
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
    <Screen title="Cost Centres" hints={[{ key: "Esc", label: "Back" }]}>
      <div className="form" style={{ maxWidth: 960 }}>
        <div className="doc-head">
          <div className="state-msg">
            Cost centres are {enabled ? "enabled" : "disabled"}. They do not change any total.
          </div>
          <button className="primary" disabled={busy} onClick={() => void toggle()}>
            {enabled ? "Disable Cost Centres" : "Enable Cost Centres"}
          </button>
        </div>
        <h3 style={{ color: "var(--peacock)" }}>Categories</h3>
        <div className="row">
          <input
            type="text"
            value={catName}
            onChange={(e) => setCatName(e.target.value)}
            placeholder="Category name"
            style={{ width: 260 }}
          />
          <button onClick={() => void addCategory()}>Add Category</button>
        </div>
        <table className="grid" style={{ marginTop: 8 }}>
          <thead>
            <tr>
              <th>Category</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {categories.map((c) => (
              <tr key={c.id}>
                <td>{c.name}</td>
                <td>
                  <button className="danger" onClick={() => void removeCategory(c.id)}>
                    Delete
                  </button>
                </td>
              </tr>
            ))}
            {categories.length === 0 && (
              <tr>
                <td colSpan={2} className="plain">
                  No cost categories.
                </td>
              </tr>
            )}
          </tbody>
        </table>
        <h3 style={{ color: "var(--peacock)", marginTop: 18 }}>Cost Centres</h3>
        <div className="row">
          <input
            type="text"
            value={centreName}
            onChange={(e) => setCentreName(e.target.value)}
            placeholder="Cost centre name"
            style={{ width: 220 }}
          />
          <select
            value={categoryId ?? ""}
            onChange={(e) => setCategoryId(e.target.value === "" ? null : Number(e.target.value))}
            style={{ width: 180 }}
          >
            <option value="">No category</option>
            {categories.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </select>
          <button onClick={() => void addCentre()}>Add Cost Centre</button>
        </div>
        <table className="grid" style={{ marginTop: 8 }}>
          <thead>
            <tr>
              <th>Cost Centre</th>
              <th>Category</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {centres.map((c) => (
              <tr key={c.id}>
                <td>{c.name}</td>
                <td>{c.category_name || "—"}</td>
                <td>
                  <button className="danger" onClick={() => void removeCentre(c.id)}>
                    Delete
                  </button>
                </td>
              </tr>
            ))}
            {centres.length === 0 && (
              <tr>
                <td colSpan={3} className="plain">
                  No cost centres.
                </td>
              </tr>
            )}
          </tbody>
        </table>
        {msg && <div className="state-msg">{msg}</div>}
      </div>
    </Screen>
  );
}

// ---------------- Orders ----------------

export function OrderEntry({
  company,
  vtype,
  initial,
  onCancel,
  onSaved,
}: {
  company: Company;
  vtype: "sales_order" | "purchase_order";
  initial: VoucherDetail | null;
  onCancel: () => void;
  onSaved: (v: VoucherDetail) => void;
}) {
  const { ledgers, items, loaded, err } = useMasters(company);
  const [date, setDate] = useState(initial ? initial.date : defaultDate(company));
  const [partyId, setPartyId] = useState<number | null>(initial?.party_ledger_id ?? null);
  const [narration, setNarration] = useState(initial?.narration ?? "");
  const [rows, setRows] = useState(
    initial
      ? initial.items.map((it) => ({ item_id: it.item_id, qty: formatQty(it.qty, it.unit_decimals), rate: (it.rate / 100).toFixed(2) }))
      : [{ item_id: null as number | null, qty: "1", rate: "0" }]
  );
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState(false);

  const itemOpts = items.map((i) => ({ id: i.id, label: i.name, sub: i.unit_name }));
  const ledgerOpts = ledgers.map((l) => ({ id: l.id, label: l.name, sub: l.group_name }));

  async function save() {
    if (!partyId) {
      setMsg("Select a party ledger.");
      return;
    }
    const out: NonNullable<VoucherInput["items"]> = [];
    let total = 0;
    for (let i = 0; i < rows.length; i++) {
      const r = rows[i];
      if (!r.item_id) {
        setMsg(`Line ${i + 1}: select a stock item.`);
        return;
      }
      const q = parseQty(r.qty);
      if (isNaN(q) || q <= 0) {
        setMsg(`Line ${i + 1}: enter a quantity greater than zero.`);
        return;
      }
      const p = parseAmount(r.rate);
      if (isNaN(p) || p < 0) {
        setMsg(`Line ${i + 1}: enter a valid rate.`);
        return;
      }
      out.push({ item_id: r.item_id, qty: q, rate: p });
      total += Math.round(q * p);
    }
    if (out.length === 0) {
      setMsg("Add at least one item line.");
      return;
    }
    const input: VoucherInput = {
      company_id: company.id,
      voucher_type: vtype,
      date,
      narration: narration.trim() || null,
      party_ledger_id: partyId,
      items: out,
    };
    if (initial) input.voucher_no = initial.voucher_no;
    setBusy(true);
    setMsg("");
    try {
      const saved = initial ? await api.updateVoucher(initial.id, input) : await api.createVoucher(input);
      onSaved(saved);
    } catch (e) {
      setMsg(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  const title = `${voucherTitle(vtype)}${initial ? " (Alter)" : ""}`;
  if (!loaded) {
    return (
      <Screen title={title} hints={[{ key: "Esc", label: "Back" }]}>
        <div className="state-msg">Loading masters...</div>
      </Screen>
    );
  }
  return (
    <Screen title={title} hints={[{ key: "Ctrl+S", label: "Save" }, { key: "Esc", label: "Cancel" }]}>
      <div
        className="form"
        style={{ maxWidth: 920 }}
        tabIndex={-1}
        onKeyDown={(e) => {
          if (e.ctrlKey && e.key.toLowerCase() === "s") {
            e.preventDefault();
            void save();
          } else if (e.key === "Escape") {
            e.preventDefault();
            onCancel();
          }
        }}
      >
        {err && <div className="state-msg">{err}</div>}
        <div className="doc-head">
          <div className="inline-field">
            <label>Date</label>
            <DateInput aria-label="Date" value={date} onChange={setDate} />
          </div>
          <div className="inline-field">
            <label>Party A/c</label>
            <Combobox options={ledgerOpts} value={partyId} onChange={setPartyId} placeholder="Search ledger" />
          </div>
          <button className="primary" disabled={busy} onClick={() => void save()}>
            {initial ? "Update" : "Save"}
          </button>
        </div>
        <DateWarning date={date} />
        <table className="grid">
          <thead>
            <tr>
              <th>Item</th>
              <th className="num">Qty</th>
              <th className="num">Rate</th>
              <th className="num">Amount</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r, i) => {
              const q = parseQty(r.qty) || 0;
              const p = parseAmount(r.rate) || 0;
              return (
                <tr key={i}>
                  <td>
                    <Combobox
                      options={itemOpts}
                      value={r.item_id}
                      onChange={(id) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, item_id: id } : x)))}
                      placeholder="Search item"
                    />
                  </td>
                  <td className="num">
                    <input
                      type="text"
                      inputMode="decimal"
                      value={r.qty}
                      onChange={(e) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, qty: e.target.value } : x)))}
                      style={{ width: 90, textAlign: "right" }}
                    />
                  </td>
                  <td className="num">
                    <input
                      type="text"
                      inputMode="decimal"
                      value={r.rate}
                      onChange={(e) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, rate: e.target.value } : x)))}
                      style={{ width: 110, textAlign: "right" }}
                    />
                  </td>
                  <td className="num">{formatPaise(Math.round(q * p), company.currency)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
        <div className="row" style={{ marginTop: 8 }}>
          <button onClick={() => setRows((r) => [...r, { item_id: null, qty: "1", rate: "0" }])}>Add Line</button>
          <div className="inline-field" style={{ flex: 1 }}>
            <label>Narration</label>
            <input type="text" value={narration} onChange={(e) => setNarration(e.target.value)} style={{ flex: 1 }} />
          </div>
        </div>
        {msg && <div className="state-msg">{msg}</div>}
      </div>
    </Screen>
  );
}

// ---------------- Delivery / Receipt Notes ----------------

type NoteRow = {
  voucher_item_id: number;
  item_id: number;
  item_name: string;
  unit_name: string;
  unit_decimals: number;
  pending: number;
  rate: number;
  qty: string;
  batch_no: string;
  expiry_date: string;
  godown_id: number | null;
};

export function NoteEntry({
  company,
  vtype,
  initial,
  onCancel,
  onSaved,
}: {
  company: Company;
  vtype: "delivery_note" | "receipt_note";
  initial: VoucherDetail | null;
  onCancel: () => void;
  onSaved: (v: VoucherDetail) => void;
}) {
  const { items, godowns, loaded, err } = useMasters(company);
  const kind: "sales" | "purchase" = vtype === "delivery_note" ? "sales" : "purchase";
  const mainGodown = godowns.find((g) => g.is_primary)?.id ?? godowns[0]?.id ?? null;
  const [date, setDate] = useState(initial ? initial.date : defaultDate(company));
  const [options, setOptions] = useState<OrderOption[]>([]);
  const [orderId, setOrderId] = useState<number | null>(initial?.ref_voucher_id ?? null);
  const [partyName, setPartyName] = useState(initial?.party_name ?? "");
  const [rows, setRows] = useState<NoteRow[]>(() =>
    initial
      ? initial.items.map((it) => ({
          voucher_item_id: it.ref_item_id ?? 0,
          item_id: it.item_id,
          item_name: it.item_name,
          unit_name: it.unit_name,
          unit_decimals: it.unit_decimals,
          pending: it.qty,
          rate: it.rate,
          qty: formatQty(it.qty, it.unit_decimals),
          batch_no: it.batch_no,
          expiry_date: it.expiry_date,
          godown_id: it.godown_id,
        }))
      : []
  );
  const [narration, setNarration] = useState(initial?.narration ?? "");
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api
      .listOrderOptions(company.id, kind)
      .then(setOptions)
      .catch((e) => setMsg(errMsg(e)));
  }, [company.id, kind]);

  function pickOrder(id: number | null) {
    setOrderId(id);
    const opt = options.find((o) => o.voucher_id === id);
    if (!opt) {
      setRows([]);
      setPartyName("");
      return;
    }
    setPartyName(opt.party_name);
    setRows(
      opt.items.map((it: OrderOptionItem) => ({
        voucher_item_id: it.voucher_item_id,
        item_id: it.item_id,
        item_name: it.item_name,
        unit_name: it.unit_name,
        unit_decimals: it.unit_decimals,
        pending: it.pending_qty,
        rate: it.rate,
        qty: formatQty(it.pending_qty, it.unit_decimals),
        batch_no: "",
        expiry_date: "",
        godown_id: mainGodown,
      }))
    );
  }

  async function save() {
    if (!orderId) {
      setMsg(`Select a ${kind === "sales" ? "Sales" : "Purchase"} Order.`);
      return;
    }
    const out: NonNullable<VoucherInput["items"]> = [];
    for (let i = 0; i < rows.length; i++) {
      const r = rows[i];
      const q = parseQty(r.qty);
      if (isNaN(q) || q <= 0) continue;
      const it = items.find((x) => x.id === r.item_id);
      if (it?.track_batches && r.batch_no.trim() === "") {
        setMsg(`Line ${i + 1}: enter a batch number for '${it.name}'.`);
        return;
      }
      if (it && !it.track_batches && (r.batch_no.trim() !== "" || r.expiry_date.trim() !== "")) {
        setMsg(`Line ${i + 1}: '${it.name}' is not batch-wise.`);
        return;
      }
      out.push({
        item_id: r.item_id,
        qty: q,
        rate: r.rate,
        ref_item_id: r.voucher_item_id,
        batch_no: it?.track_batches ? r.batch_no.trim() : null,
        expiry_date: it?.track_batches ? r.expiry_date.trim() || null : null,
        godown_id: r.godown_id ?? mainGodown,
      });
    }
    if (out.length === 0) {
      setMsg("Enter a quantity for at least one order line.");
      return;
    }
    if (vtype === "delivery_note") {
      try {
        const expired = await api.voucherExpiredBatches(
          company.id,
          date,
          out,
          initial?.id ?? null
        );
        if (expired.length > 0) {
          const parts = expired.map((eb) => {
            const si = items.find((x) => x.id === eb.item_id);
            return `${eb.item_name} batch ${eb.batch_no} (expired ${formatDate(
              eb.expiry_date
            )}, qty ${formatQty(eb.qty, si?.unit_decimals ?? 2)})`;
          });
          const ok = await confirmDialog(
            `This delivery note takes expired batch stock: ${parts.join("; ")}. Save anyway?`
          );
          if (!ok) return;
        }
      } catch {
        // The expiry check is a warning only; the server still validates the voucher.
      }
    } else if (vtype === "receipt_note") {
      try {
        const expired = await api.inboundExpiredBatches(company.id, date, out);
        if (expired.length > 0) {
          const parts = expired.map((eb) => {
            const si = items.find((x) => x.id === eb.item_id);
            return `${eb.item_name} batch ${eb.batch_no} (expired ${formatDate(
              eb.expiry_date
            )}, qty ${formatQty(eb.qty, si?.unit_decimals ?? 2)})`;
          });
          const ok = await confirmDialog(
            `This receipt note receives expired batch stock: ${parts.join("; ")}. Save anyway?`
          );
          if (!ok) return;
        }
      } catch {
        // The expiry check is a warning only; the server still validates the voucher.
      }
    }
    const input: VoucherInput = {
      company_id: company.id,
      voucher_type: vtype,
      date,
      narration: narration.trim() || null,
      ref_voucher_id: orderId,
      items: out,
    };
    if (initial) input.voucher_no = initial.voucher_no;
    setBusy(true);
    setMsg("");
    try {
      const saved = initial ? await api.updateVoucher(initial.id, input) : await api.createVoucher(input);
      onSaved(saved);
    } catch (e) {
      setMsg(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  const orderOpts = options.map((o) => ({
    id: o.voucher_id,
    label: `${voucherNoText(o.voucher_prefix, o.voucher_no)} — ${o.party_name}`,
    sub: formatDate(o.date),
  }));
  const title = `${voucherTitle(vtype)}${initial ? " (Alter)" : ""}`;
  if (!loaded) {
    return (
      <Screen title={title} hints={[{ key: "Esc", label: "Back" }]}>
        <div className="state-msg">Loading masters...</div>
      </Screen>
    );
  }
  return (
    <Screen title={title} hints={[{ key: "Ctrl+S", label: "Save" }, { key: "Esc", label: "Cancel" }]}>
      <div
        className="form"
        style={{ maxWidth: 1080 }}
        tabIndex={-1}
        onKeyDown={(e) => {
          if (e.ctrlKey && e.key.toLowerCase() === "s") {
            e.preventDefault();
            void save();
          } else if (e.key === "Escape") {
            e.preventDefault();
            onCancel();
          }
        }}
      >
        {err && <div className="state-msg">{err}</div>}
        <div className="doc-head">
          <div className="inline-field">
            <label>Date</label>
            <DateInput aria-label="Date" value={date} onChange={setDate} />
          </div>
          <div className="inline-field">
            <label>{kind === "sales" ? "Sales Order" : "Purchase Order"}</label>
            {initial ? (
              <span style={{ color: "var(--peacock)", fontWeight: 700 }}>
                #{initial.ref_voucher_no} — {partyName}
              </span>
            ) : (
              <Combobox options={orderOpts} value={orderId} onChange={pickOrder} placeholder="Select open order" />
            )}
          </div>
          {partyName && !initial && <span className="plain">{partyName}</span>}
          <button className="primary" disabled={busy} onClick={() => void save()}>
            {initial ? "Update" : "Save"}
          </button>
        </div>
        <DateWarning date={date} />
        <table className="grid">
          <thead>
            <tr>
              <th>Item</th>
              <th className="num">Pending</th>
              <th className="num">Qty</th>
              <th>Batch</th>
              <th>Expiry</th>
              <th>Godown</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r, i) => {
              const it = items.find((x) => x.id === r.item_id);
              return (
                <tr key={r.voucher_item_id || i}>
                  <td>{r.item_name}</td>
                  <td className="num">
                    {formatQty(r.pending, r.unit_decimals)} {r.unit_name}
                  </td>
                  <td className="num">
                    <input
                      type="text"
                      inputMode="decimal"
                      value={r.qty}
                      onChange={(e) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, qty: e.target.value } : x)))}
                      style={{ width: 90, textAlign: "right" }}
                    />
                  </td>
                  <td>
                    {it?.track_batches ? (
                      <input
                        type="text"
                        value={r.batch_no}
                        onChange={(e) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, batch_no: e.target.value } : x)))}
                        style={{ width: 90 }}
                      />
                    ) : (
                      "—"
                    )}
                  </td>
                  <td>
                    {it?.track_batches ? (
                      <DateInput aria-label="Expiry date"
                        value={r.expiry_date}
                        onChange={(v) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, expiry_date: v } : x)))}
                      />
                    ) : (
                      "—"
                    )}
                  </td>
                  <td>
                    <select
                      value={r.godown_id ?? mainGodown ?? ""}
                      onChange={(e) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, godown_id: Number(e.target.value) } : x)))}
                    >
                      {godowns.map((g) => (
                        <option key={g.id} value={g.id}>
                          {g.name}
                        </option>
                      ))}
                    </select>
                  </td>
                </tr>
              );
            })}
            {rows.length === 0 && (
              <tr>
                <td colSpan={6} className="plain">
                  Select an open order to load its pending lines.
                </td>
              </tr>
            )}
          </tbody>
        </table>
        <div className="inline-field" style={{ marginTop: 8 }}>
          <label>Narration</label>
          <input type="text" value={narration} onChange={(e) => setNarration(e.target.value)} style={{ flex: 1 }} />
        </div>
        {msg && <div className="state-msg">{msg}</div>}
      </div>
    </Screen>
  );
}

// ---------------- Manufacturing Journal ----------------

type MfgRow = {
  item_role: "produce" | "consume";
  item_id: number | null;
  qty: string;
  batch_no: string;
  expiry_date: string;
  godown_id: number | null;
};

export function ManufacturingEntry({
  company,
  initial,
  onCancel,
  onSaved,
}: {
  company: Company;
  initial: VoucherDetail | null;
  onCancel: () => void;
  onSaved: (v: VoucherDetail) => void;
}) {
  const { items, godowns, loaded, err } = useMasters(company);
  const mainGodown = godowns.find((g) => g.is_primary)?.id ?? godowns[0]?.id ?? null;
  const [date, setDate] = useState(initial ? initial.date : defaultDate(company));
  const [narration, setNarration] = useState(initial?.narration ?? "");
  const [rows, setRows] = useState<MfgRow[]>(() =>
    initial
      ? initial.items.map((it) => ({
          item_role: it.item_role === "consume" ? "consume" : "produce",
          item_id: it.item_id,
          qty: formatQty(it.qty, it.unit_decimals),
          batch_no: it.batch_no,
          expiry_date: it.expiry_date,
          godown_id: it.godown_id,
        }))
      : [
          { item_role: "produce", item_id: null, qty: "1", batch_no: "", expiry_date: "", godown_id: mainGodown },
          { item_role: "consume", item_id: null, qty: "1", batch_no: "", expiry_date: "", godown_id: mainGodown },
        ]
  );
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState(false);
  const itemOpts = items.map((i) => ({ id: i.id, label: i.name, sub: i.unit_name }));

  async function loadBom() {
    const prod = rows.find((r) => r.item_role === "produce");
    if (!prod?.item_id) {
      setMsg("Select the finished item first.");
      return;
    }
    const q = parseQty(prod.qty) || 1;
    try {
      const bom = await api.getBom(company.id, prod.item_id);
      if (bom.lines.length === 0) {
        setMsg("No Bill of Material found for this item.");
        return;
      }
      setRows((rs) => [
        prod,
        ...bom.lines.map((l) => ({
          item_role: "consume" as const,
          item_id: l.component_item_id,
          qty: formatQty(l.qty * q, l.unit_decimals),
          batch_no: "",
          expiry_date: "",
          godown_id: mainGodown,
        })),
      ]);
      setMsg("BOM loaded into consume lines.");
    } catch (e) {
      setMsg(errMsg(e));
    }
  }

  async function save() {
    const out: NonNullable<VoucherInput["items"]> = [];
    for (let i = 0; i < rows.length; i++) {
      const r = rows[i];
      if (!r.item_id) {
        setMsg(`Line ${i + 1}: select a stock item.`);
        return;
      }
      const q = parseQty(r.qty);
      if (isNaN(q) || q <= 0) {
        setMsg(`Line ${i + 1}: enter a quantity greater than zero.`);
        return;
      }
      const it = items.find((x) => x.id === r.item_id);
      if (it?.track_batches && r.batch_no.trim() === "") {
        setMsg(`Line ${i + 1}: enter a batch number for '${it.name}'.`);
        return;
      }
      if (it && !it.track_batches && (r.batch_no.trim() !== "" || r.expiry_date.trim() !== "")) {
        setMsg(`Line ${i + 1}: '${it.name}' is not batch-wise.`);
        return;
      }
      out.push({
        item_id: r.item_id,
        qty: q,
        rate: 0,
        item_role: r.item_role,
        batch_no: it?.track_batches ? r.batch_no.trim() : null,
        expiry_date: it?.track_batches ? r.expiry_date.trim() || null : null,
        godown_id: r.godown_id ?? mainGodown,
      });
    }
    try {
      const expired = await api.manufacturingExpiredBatches(
        company.id,
        date,
        out,
        initial?.id ?? null
      );
      if (expired.length > 0) {
        const parts = expired.map((eb) => {
          const si = items.find((x) => x.id === eb.item_id);
          return `${eb.item_name} batch ${eb.batch_no} (expired ${formatDate(
            eb.expiry_date
          )}, qty ${formatQty(eb.qty, si?.unit_decimals ?? 2)})`;
        });
        const ok = await confirmDialog(
          `This manufacturing journal has expired batch stock: ${parts.join("; ")}. Save anyway?`
        );
        if (!ok) return;
      }
    } catch {
      // The expiry check is a warning only; the server still validates the voucher.
    }
    const input: VoucherInput = {
      company_id: company.id,
      voucher_type: "manufacturing_journal",
      date,
      narration: narration.trim() || null,
      items: out,
    };
    if (initial) input.voucher_no = initial.voucher_no;
    setBusy(true);
    setMsg("");
    try {
      const saved = initial ? await api.updateVoucher(initial.id, input) : await api.createVoucher(input);
      onSaved(saved);
    } catch (e) {
      setMsg(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  const title = `Manufacturing Journal${initial ? " (Alter)" : ""}`;
  if (!loaded) {
    return (
      <Screen title={title} hints={[{ key: "Esc", label: "Back" }]}>
        <div className="state-msg">Loading masters...</div>
      </Screen>
    );
  }
  return (
    <Screen title={title} hints={[{ key: "Ctrl+S", label: "Save" }, { key: "Esc", label: "Cancel" }]}>
      <div
        className="form"
        style={{ maxWidth: 1080 }}
        tabIndex={-1}
        onKeyDown={(e) => {
          if (e.ctrlKey && e.key.toLowerCase() === "s") {
            e.preventDefault();
            void save();
          } else if (e.key === "Escape") {
            e.preventDefault();
            onCancel();
          }
        }}
      >
        {err && <div className="state-msg">{err}</div>}
        <div className="doc-head">
          <div className="inline-field">
            <label>Date</label>
            <DateInput aria-label="Date" value={date} onChange={setDate} />
          </div>
          <button onClick={() => void loadBom()}>Load BOM</button>
          <button className="primary" disabled={busy} onClick={() => void save()}>
            {initial ? "Update" : "Save"}
          </button>
        </div>
        <DateWarning date={date} />
        <table className="grid">
          <thead>
            <tr>
              <th>Role</th>
              <th>Item</th>
              <th className="num">Qty</th>
              <th>Batch</th>
              <th>Expiry</th>
              <th>Godown</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r, i) => {
              const it = items.find((x) => x.id === r.item_id);
              return (
                <tr key={i}>
                  <td>
                    <select
                      value={r.item_role}
                      onChange={(e) =>
                        setRows((rs) =>
                          rs.map((x, j) =>
                            j === i ? { ...x, item_role: e.target.value as "produce" | "consume" } : x
                          )
                        )
                      }
                    >
                      <option value="produce">Produce</option>
                      <option value="consume">Consume</option>
                    </select>
                  </td>
                  <td>
                    <Combobox
                      options={itemOpts}
                      value={r.item_id}
                      onChange={(id) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, item_id: id } : x)))}
                      placeholder="Search item"
                    />
                  </td>
                  <td className="num">
                    <input
                      type="text"
                      inputMode="decimal"
                      value={r.qty}
                      onChange={(e) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, qty: e.target.value } : x)))}
                      style={{ width: 90, textAlign: "right" }}
                    />
                  </td>
                  <td>
                    {it?.track_batches ? (
                      <input
                        type="text"
                        value={r.batch_no}
                        onChange={(e) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, batch_no: e.target.value } : x)))}
                        style={{ width: 90 }}
                      />
                    ) : (
                      "—"
                    )}
                  </td>
                  <td>
                    {it?.track_batches ? (
                      <DateInput aria-label="Expiry date"
                        value={r.expiry_date}
                        onChange={(v) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, expiry_date: v } : x)))}
                      />
                    ) : (
                      "—"
                    )}
                  </td>
                  <td>
                    <select
                      value={r.godown_id ?? mainGodown ?? ""}
                      onChange={(e) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, godown_id: Number(e.target.value) } : x)))}
                    >
                      {godowns.map((g) => (
                        <option key={g.id} value={g.id}>
                          {g.name}
                        </option>
                      ))}
                    </select>
                  </td>
                  <td>
                    <button className="danger" onClick={() => setRows((rs) => rs.filter((_, j) => j !== i))}>
                      Remove
                    </button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
        <div className="row" style={{ marginTop: 8 }}>
          <button
            onClick={() =>
              setRows((r) => [
                ...r,
                { item_role: "consume", item_id: null, qty: "1", batch_no: "", expiry_date: "", godown_id: mainGodown },
              ])
            }
          >
            Add Consume Line
          </button>
          <div className="inline-field" style={{ flex: 1 }}>
            <label>Narration</label>
            <input type="text" value={narration} onChange={(e) => setNarration(e.target.value)} style={{ flex: 1 }} />
          </div>
        </div>
        {msg && <div className="state-msg">{msg}</div>}
      </div>
    </Screen>
  );
}

// ---------------- Invoice from Delivery / Receipt Note ----------------

export function NoteInvoiceEntry({
  company,
  note,
  onCancel,
  onSaved,
}: {
  company: Company;
  note: VoucherDetail;
  onCancel: () => void;
  onSaved: (v: VoucherDetail) => void;
}) {
  const { ledgers, loaded, err } = useMasters(company);
  const vtype: "sales" | "purchase" = note.voucher_type === "delivery_note" ? "sales" : "purchase";
  const [date, setDate] = useState(defaultDate(company));
  const [itemLedgerId, setItemLedgerId] = useState<number | null>(null);
  const [rows, setRows] = useState(
    note.items.map((it) => ({
      id: it.id,
      item_id: it.item_id,
      item_name: it.item_name,
      unit_name: it.unit_name,
      unit_decimals: it.unit_decimals,
      qty: it.qty,
      rate: (it.rate / 100).toFixed(2),
    }))
  );
  const [narration, setNarration] = useState(note.narration ?? "");
  const [costCentreId, setCostCentreId] = useState<number | null>(null);
  const [msg, setMsg] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!loaded || itemLedgerId != null) return;
    const key = vtype === "sales" ? "sales_accounts" : "purchase_accounts";
    const found = ledgers.find((l) => l.group_key === key);
    if (found) setItemLedgerId(found.id);
  }, [loaded, ledgers, itemLedgerId, vtype]);

  async function save() {
    if (!note.party_ledger_id) {
      setMsg("The note has no party.");
      return;
    }
    if (!itemLedgerId) {
      setMsg(`Select the ${vtype === "sales" ? "Sales" : "Purchase"} ledger.`);
      return;
    }
    const out: NonNullable<VoucherInput["items"]> = [];
    for (let i = 0; i < rows.length; i++) {
      const r = rows[i];
      const p = parseAmount(r.rate);
      if (isNaN(p) || p < 0) {
        setMsg(`Line ${i + 1}: enter a valid rate.`);
        return;
      }
      out.push({ item_id: r.item_id, qty: r.qty, rate: p, ref_item_id: r.id });
    }
    const input: VoucherInput = {
      company_id: company.id,
      voucher_type: vtype,
      date,
      narration: narration.trim() || null,
      party_ledger_id: note.party_ledger_id,
      item_ledger_id: itemLedgerId,
      ref_voucher_id: note.id,
      cost_centre_id: costCentreId,
      items: out,
    };
    setBusy(true);
    setMsg("");
    try {
      const saved = await api.createVoucher(input);
      onSaved(saved);
    } catch (e) {
      setMsg(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  const ledgerOpts = ledgers.map((l) => ({ id: l.id, label: l.name, sub: l.group_name }));
  const title = `${voucherTitle(vtype)} from ${voucherTitle(note.voucher_type)} #${voucherNoText(
    note.voucher_prefix,
    note.voucher_no
  )}`;
  if (!loaded) {
    return (
      <Screen title={title} hints={[{ key: "Esc", label: "Back" }]}>
        <div className="state-msg">Loading masters...</div>
      </Screen>
    );
  }
  return (
    <Screen title={title} hints={[{ key: "Ctrl+S", label: "Save" }, { key: "Esc", label: "Cancel" }]}>
      <div
        className="form"
        style={{ maxWidth: 980 }}
        tabIndex={-1}
        onKeyDown={(e) => {
          if (e.ctrlKey && e.key.toLowerCase() === "s") {
            e.preventDefault();
            void save();
          } else if (e.key === "Escape") {
            e.preventDefault();
            onCancel();
          }
        }}
      >
        {err && <div className="state-msg">{err}</div>}
        <div className="doc-head">
          <div className="inline-field">
            <label>Date</label>
            <DateInput aria-label="Date" value={date} onChange={setDate} />
          </div>
          <div className="inline-field">
            <label>Party</label>
            <span style={{ padding: "4px 0", color: "var(--peacock)", fontWeight: 700 }}>{note.party_name ?? "—"}</span>
          </div>
          <div className="inline-field">
            <label>{vtype === "sales" ? "Sales A/c" : "Purchase A/c"}</label>
            <Combobox options={ledgerOpts} value={itemLedgerId} onChange={setItemLedgerId} placeholder="Search ledger" />
          </div>
          <CostCentreSelect company={company} value={costCentreId} onChange={setCostCentreId} />
          <button className="primary" disabled={busy} onClick={() => void save()}>
            Save
          </button>
        </div>
        <DateWarning date={date} />
        <div className="state-msg">
          Quantities come from the {voucherTitle(note.voucher_type)} and cannot be changed here.
        </div>
        <table className="grid">
          <thead>
            <tr>
              <th>Item</th>
              <th className="num">Qty</th>
              <th className="num">Rate</th>
              <th className="num">Amount</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r, i) => {
              const p = parseAmount(r.rate) || 0;
              return (
                <tr key={r.id}>
                  <td>{r.item_name}</td>
                  <td className="num">
                    {formatQty(r.qty, r.unit_decimals)} {r.unit_name}
                  </td>
                  <td className="num">
                    <input
                      type="text"
                      inputMode="decimal"
                      value={r.rate}
                      onChange={(e) => setRows((rs) => rs.map((x, j) => (j === i ? { ...x, rate: e.target.value } : x)))}
                      style={{ width: 110, textAlign: "right" }}
                    />
                  </td>
                  <td className="num">{formatPaise(Math.round(r.qty * p), company.currency)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
        <div className="inline-field" style={{ marginTop: 8 }}>
          <label>Narration</label>
          <input type="text" value={narration} onChange={(e) => setNarration(e.target.value)} style={{ flex: 1 }} />
        </div>
        {msg && <div className="state-msg">{msg}</div>}
      </div>
    </Screen>
  );
}
