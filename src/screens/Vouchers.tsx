import { useEffect, useMemo, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import {
  api,
  errMsg,
  voucherTitle,
  type BillAllocationInput,
  type Company,
  type CostCentre,
  type Godown,
  type InvoiceOption,
  type Ledger,
  type OpenBill,
  type ReturnSource,
  type StockItem,
  type VoucherDetail,
  type VoucherInput,
  type VoucherType,
} from "../api";
import { Combobox, DateInput, Loading, Screen, isTyping, useGlobalKeys, useScrollSel } from "../components";
import { confirmDialog } from "../confirm";
import { defaultDate, formatDate, formatPaise, formatQty, parseAmount, parseQty, todayISO } from "../format";
import { gstSplit, isInterstate } from "../gst";
import DayBook from "./DayBook";
import { ManufacturingEntry, NoteEntry, NoteInvoiceEntry, OrderEntry } from "./Phase6";

interface VProps {
  company: Company;
  initialType: VoucherType | null;
  onBack: () => void;
  notify: (t: string) => void;
  fail: (t: string) => void;
}

type ItemRow = {
  item_id: number | null;
  qty: string;
  rate: string;
  discount: string;
  batch_no: string;
  expiry_date: string;
  godown_id: number | null;
};

export default function Vouchers({ company, initialType, onBack, notify, fail }: VProps) {
  const [view, setView] = useState<"menu" | "entry" | "daybook">(initialType ? "entry" : "menu");
  const [vtype, setVtype] = useState<VoucherType>(initialType ?? "payment");
  const [editing, setEditing] = useState<VoucherDetail | null>(null);
  const [makeNote, setMakeNote] = useState<VoucherDetail | null>(null);
  const [formKey, setFormKey] = useState(0);
  const [dbTick, setDbTick] = useState(0);
  const [sel, setSel] = useState(0);
  const menuRef = useScrollSel<HTMLUListElement>(sel);

  const menu: { key: string; label: string; target: VoucherType | "daybook" }[] = [
    { key: "F4", label: "Contra", target: "contra" },
    { key: "F5", label: "Payment", target: "payment" },
    { key: "F6", label: "Receipt", target: "receipt" },
    { key: "F7", label: "Journal", target: "journal" },
    { key: "F8", label: "Sales", target: "sales" },
    { key: "F9", label: "Purchase", target: "purchase" },
    { key: "Alt+F8", label: "Credit Note (Sales Return)", target: "sales_return" },
    { key: "Alt+F9", label: "Debit Note (Purchase Return)", target: "purchase_return" },
    { key: "F10", label: "Stock Journal", target: "stock_journal" },
    { key: "O", label: "Sales Order", target: "sales_order" },
    { key: "U", label: "Purchase Order", target: "purchase_order" },
    { key: "L", label: "Delivery Note", target: "delivery_note" },
    { key: "R", label: "Receipt Note", target: "receipt_note" },
    { key: "M", label: "Manufacturing Journal", target: "manufacturing_journal" },
    { key: "D", label: "Day Book", target: "daybook" },
  ];

  const openEntry = (t: VoucherType, v: VoucherDetail | null = null) => {
    setMakeNote(null);
    setVtype(t);
    setEditing(v);
    setFormKey((k) => k + 1);
    setView("entry");
  };
  const makeInvoiceFromNote = (note: VoucherDetail) => {
    setEditing(null);
    setMakeNote(note);
    setVtype(note.voucher_type === "delivery_note" ? "sales" : "purchase");
    setFormKey((k) => k + 1);
    setView("entry");
  };
  const activate = (idx: number) => {
    const it = menu[idx];
    if (!it) return;
    if (it.target === "daybook") {
      setView("daybook");
      return;
    }
    openEntry(it.target);
  };

  useGlobalKeys(
    (e) => {
      if (view !== "menu" || isTyping(e)) return;
      if (e.altKey && (e.key === "F8" || e.key === "F9")) {
        e.preventDefault();
        openEntry(e.key === "F8" ? "sales_return" : "purchase_return");
        return;
      }
      const fkeys: Record<string, number> = { F4: 0, F5: 1, F6: 2, F7: 3, F8: 4, F9: 5, F10: 8 };
      if (fkeys[e.key] != null) {
        e.preventDefault();
        activate(fkeys[e.key]);
        return;
      }
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, menu.length - 1));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key === "Enter") {
        e.preventDefault();
        activate(sel);
      } else if (e.key.toLowerCase() === "d") {
        e.preventDefault();
        setView("daybook");
      } else {
        const letterMap: Record<string, VoucherType> = {
          o: "sales_order",
          u: "purchase_order",
          l: "delivery_note",
          r: "receipt_note",
          m: "manufacturing_journal",
        };
        const t = letterMap[e.key.toLowerCase()];
        if (t) {
          e.preventDefault();
          setMakeNote(null);
          setEditing(null);
          setVtype(t);
          setFormKey((k) => k + 1);
          setView("entry");
          return;
        }
        if (e.key === "Escape") {
          e.preventDefault();
          onBack();
        }
      }
    },
    [view, sel]
  );

  if (view === "entry" && makeNote) {
    return (
      <NoteInvoiceEntry
        key={`${formKey}:note:${makeNote.id}`}
        company={company}
        note={makeNote}
        onCancel={() => {
          setMakeNote(null);
          setVtype("payment");
          setView("daybook");
        }}
        onSaved={(saved) => {
          setDbTick((t) => t + 1);
          notify(`${voucherTitle(saved.voucher_type)} #${saved.voucher_prefix}${saved.voucher_no} saved.`);
          setMakeNote(null);
          setVtype("payment");
          setView("daybook");
        }}
      />
    );
  }

  if (view === "entry" && (vtype === "sales_order" || vtype === "purchase_order")) {
    return (
      <OrderEntry
        key={`${formKey}:${vtype}:${editing?.id ?? "new"}`}
        company={company}
        vtype={vtype}
        initial={editing}
        onCancel={() => {
          if (editing) {
            setEditing(null);
            setView("daybook");
          } else {
            setVtype("payment");
            setView("menu");
          }
        }}
        onSaved={(saved) => {
          setDbTick((t) => t + 1);
          if (editing) {
            notify(`${voucherTitle(saved.voucher_type)} #${saved.voucher_prefix}${saved.voucher_no} updated.`);
            setEditing(null);
            setView("daybook");
          } else {
            notify(`${voucherTitle(saved.voucher_type)} #${saved.voucher_prefix}${saved.voucher_no} saved.`);
            setFormKey((k) => k + 1);
          }
        }}
      />
    );
  }

  if (view === "entry" && (vtype === "delivery_note" || vtype === "receipt_note")) {
    return (
      <NoteEntry
        key={`${formKey}:${vtype}:${editing?.id ?? "new"}`}
        company={company}
        vtype={vtype}
        initial={editing}
        onCancel={() => {
          if (editing) {
            setEditing(null);
            setView("daybook");
          } else {
            setVtype("payment");
            setView("menu");
          }
        }}
        onSaved={(saved) => {
          setDbTick((t) => t + 1);
          if (editing) {
            notify(`${voucherTitle(saved.voucher_type)} #${saved.voucher_prefix}${saved.voucher_no} updated.`);
            setEditing(null);
            setView("daybook");
          } else {
            notify(`${voucherTitle(saved.voucher_type)} #${saved.voucher_prefix}${saved.voucher_no} saved.`);
            setFormKey((k) => k + 1);
          }
        }}
      />
    );
  }

  if (view === "entry" && vtype === "manufacturing_journal") {
    return (
      <ManufacturingEntry
        key={`${formKey}:mfg:${editing?.id ?? "new"}`}
        company={company}
        initial={editing}
        onCancel={() => {
          if (editing) {
            setEditing(null);
            setView("daybook");
          } else {
            setVtype("payment");
            setView("menu");
          }
        }}
        onSaved={(saved) => {
          setDbTick((t) => t + 1);
          if (editing) {
            notify(`${voucherTitle(saved.voucher_type)} #${saved.voucher_prefix}${saved.voucher_no} updated.`);
            setEditing(null);
            setView("daybook");
          } else {
            notify(`${voucherTitle(saved.voucher_type)} #${saved.voucher_prefix}${saved.voucher_no} saved.`);
            setFormKey((k) => k + 1);
          }
        }}
      />
    );
  }

  if (view === "entry" && vtype === "stock_journal") {
    return (
      <StockJournalEntry
        key={`${formKey}:${editing?.id ?? "new"}`}
        company={company}
        initial={editing}
        onCancel={() => {
          if (editing) {
            setEditing(null);
            setView("daybook");
          } else {
            setVtype("payment");
            setView("menu");
          }
        }}
        onSaved={(saved) => {
          setDbTick((t) => t + 1);
          if (editing) {
            notify(`Stock Journal #${saved.voucher_prefix}${saved.voucher_no} updated.`);
            setEditing(null);
            setView("daybook");
          } else {
            notify(`Stock Journal #${saved.voucher_prefix}${saved.voucher_no} saved.`);
            setFormKey((k) => k + 1);
          }
        }}
      />
    );
  }

  if (view === "entry") {
    return (
      <VoucherEntry
        key={`${formKey}:${vtype}:${editing?.id ?? "new"}`}
        company={company}
        vtype={vtype}
        initial={editing}
        onCancel={() => {
          if (editing) {
            setEditing(null);
            setView("daybook");
          } else {
            setVtype("payment");
            setView("menu");
          }
        }}
        onSaved={(saved) => {
          setDbTick((t) => t + 1);
          if (editing) {
            notify(`${voucherTitle(saved.voucher_type)} #${saved.voucher_prefix}${saved.voucher_no} updated.`);
            setEditing(null);
            setView("daybook");
          } else {
            notify(`${voucherTitle(saved.voucher_type)} #${saved.voucher_prefix}${saved.voucher_no} saved.`);
            setFormKey((k) => k + 1);
          }
        }}
      />
    );
  }

  if (view === "daybook") {
    return (
      <DayBook
        company={company}
        onBack={() => setView("menu")}
        canModify
        refreshKey={dbTick}
        notify={notify}
        fail={fail}
        onEdit={(v) => openEntry(v.voucher_type, v)}
        onMakeInvoice={makeInvoiceFromNote}
      />
    );
  }

  return (
    <Screen
      title="Vouchers"
      hints={[
        { key: "↑↓", label: "Move" },
        { key: "Enter", label: "Select" },
        { key: "F4", label: "Contra" },
        { key: "F5", label: "Payment" },
        { key: "F6", label: "Receipt" },
        { key: "F7", label: "Journal" },
        { key: "F8", label: "Sales" },
        { key: "F9", label: "Purchase" },
        { key: "Alt+F8", label: "Credit Note" },
        { key: "Alt+F9", label: "Debit Note" },
        { key: "F10", label: "Stock Journal" },
        { key: "D", label: "Day Book" },
        { key: "Esc", label: "Back" },
      ]}
    >
      <ul className="menu" role="listbox" aria-label="Vouchers" ref={menuRef}>
        {menu.map((it, i) => (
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
                activate(i);
              }
            }}
            onDoubleClick={() => activate(i)}
          >
            <span className="key">{it.key}</span>
            <span>{it.label}</span>
          </li>
        ))}
      </ul>
      <div className="state-msg">
        Accounting vouchers need balanced debit and credit lines. Sales and purchase vouchers take
        stock item lines and post the party and sales/purchase ledgers automatically.
      </div>
    </Screen>
  );
}

function VoucherEntry({
  company,
  vtype,
  initial,
  onCancel,
  onSaved,
}: {
  company: Company;
  vtype: VoucherType;
  initial: VoucherDetail | null;
  onCancel: () => void;
  onSaved: (v: VoucherDetail) => void;
  fail?: (t: string) => void;
}) {
  const isReturn = vtype === "sales_return" || vtype === "purchase_return";
  const isInv = vtype === "sales" || vtype === "purchase";
  const isSales = vtype === "sales" || vtype === "sales_return";
  const origKind: "sales" | "purchase" = vtype === "sales_return" ? "sales" : "purchase";
  const isSettlement = vtype === "payment" || vtype === "receipt";
  const isInstrument = vtype === "payment" || vtype === "receipt" || vtype === "contra";
  const cur = company.currency;

  const [ledgers, setLedgers] = useState<Ledger[]>([]);
  const [stockItems, setStockItems] = useState<StockItem[]>([]);
  const [godowns, setGodowns] = useState<Godown[]>([]);
  const [invoices, setInvoices] = useState<InvoiceOption[]>([]);
  const [refId, setRefId] = useState<number | null>(initial?.ref_voucher_id ?? null);
  const [source, setSource] = useState<ReturnSource | null>(null);
  const [retQty, setRetQty] = useState<Record<number, string>>({});
  const [sourceLoading, setSourceLoading] = useState(false);
  const [date, setDate] = useState(initial ? initial.date : defaultDate(company));
  const [narration, setNarration] = useState(initial?.narration ?? "");
  const [vno, setVno] = useState(initial ? initial.voucher_no : 0);
  const [vnoText, setVnoText] = useState("");
  const [prefix, setPrefix] = useState(initial?.voucher_prefix ?? "");
  const [lines, setLines] = useState<{ led_id: number | null; debit: string; credit: string }[]>(() =>
    initial && !isInv && !isReturn
      ? initial.entries.map((e) => ({
          led_id: e.ledger_id,
          debit: e.amount > 0 ? (e.amount / 100).toFixed(2) : "",
          credit: e.amount < 0 ? (-e.amount / 100).toFixed(2) : "",
        }))
      : [
          { led_id: null, debit: "", credit: "" },
          { led_id: null, debit: "", credit: "" },
        ]
  );
  const [partyId, setPartyId] = useState<number | null>(initial?.party_ledger_id ?? null);
  const [itemLedgerId, setItemLedgerId] = useState<number | null>(initial?.item_ledger_id ?? null);
  const [rows, setRows] = useState<ItemRow[]>(() =>
    initial && isInv
      ? initial.items.map((it) => ({
          item_id: it.item_id,
          qty: String(it.qty),
          rate: (it.rate / 100).toFixed(2),
          discount: it.discount_amount > 0 ? (it.discount_amount / 100).toFixed(2) : "",
          batch_no: it.batch_no,
          expiry_date: it.expiry_date,
          godown_id: it.godown_id,
        }))
      : [{ item_id: null, qty: "", rate: "", discount: "", batch_no: "", expiry_date: "", godown_id: null }]
  );
  const [charges, setCharges] = useState<
    { ledger_id: number | null; amount: string; gst_rate: string }[]
  >(() =>
    (initial?.charges ?? []).map((c) => ({
      ledger_id: c.ledger_id,
      amount: (c.amount / 100).toFixed(2),
      gst_rate: c.gst_rate ? String(c.gst_rate) : "0",
    }))
  );
  const [openBillsByLedger, setOpenBillsByLedger] = useState<Record<number, OpenBill[]>>({});
  const [allocAmounts, setAllocAmounts] = useState<Record<number, string>>(() => {
    const m: Record<number, string> = {};
    if (initial && (vtype === "payment" || vtype === "receipt")) {
      for (const a of initial.bill_allocations ?? []) {
        m[a.bill_voucher_id] = (a.amount / 100).toFixed(2);
      }
    }
    return m;
  });
  const [instType, setInstType] = useState(initial?.instrument_type ?? "");
  const [instNo, setInstNo] = useState(initial?.instrument_no ?? "");
  const [instDate, setInstDate] = useState(initial?.instrument_date ?? "");
  const [formErr, setFormErr] = useState("");
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(true);
  const [costCentres, setCostCentres] = useState<CostCentre[]>([]);
  const [costCentreId, setCostCentreId] = useState<number | null>(
    initial?.entries.find((e) => e.cost_centre_id != null)?.cost_centre_id ?? null
  );
  useEffect(() => {
    if (!company.cost_centres_enabled) return;
    api
      .listCostCentres(company.id)
      .then(setCostCentres)
      .catch(() => setCostCentres([]));
  }, [company.id, company.cost_centres_enabled]);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const [ls, its, gs] = await Promise.all([
          api.listLedgers(company.id),
          isInv ? api.listStockItems(company.id) : Promise.resolve([] as StockItem[]),
          api.listGodowns(company.id),
        ]);
        if (cancelled) return;
        setLedgers(ls);
        setStockItems(its);
        setGodowns(gs);
        if (isReturn) {
          const opts = await api.listInvoiceOptions(company.id, origKind);
          if (cancelled) return;
          setInvoices(opts);
          if (initial?.ref_voucher_id) {
            const src = await api.returnSource(initial.ref_voucher_id, initial.id);
            if (cancelled) return;
            setSource(src);
            const q: Record<number, string> = {};
            for (const it of src.items) {
              const curItem = initial.items.find(
                (x) =>
                  (x.ref_item_id != null && x.ref_item_id === it.voucher_item_id) ||
                  (x.ref_item_id == null && x.item_id === it.item_id)
              );
              if (curItem) q[it.voucher_item_id] = String(curItem.qty);
            }
            setRetQty(q);
          }
        }
        const prefixes = await api.listVoucherPrefixes(company.id);
        if (cancelled) return;
        const myPrefix = prefixes.find((p) => p.voucher_type === vtype)?.prefix ?? "";
        setPrefix(initial?.voucher_prefix ?? myPrefix);
        if (!initial) {
          const n = await api.nextVoucherNo(company.id, vtype);
          if (!cancelled) {
            setVno(n);
            setVnoText(String(n));
          }
        }
      } catch (e) {
        if (!cancelled) setFormErr(errMsg(e));
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [company.id, vtype, initial, isInv, isReturn, origKind]);

  const ledgerOptions = useMemo(
    () => ledgers.map((l) => ({ id: l.id, label: l.name, sub: l.group_name })),
    [ledgers]
  );
  const itemOptions = useMemo(
    () => stockItems.map((it) => ({ id: it.id, label: it.name, sub: it.unit_name })),
    [stockItems]
  );
  const itemLedgerOptions = useMemo(
    () =>
      ledgers
        .filter((l) => l.group_key === (isSales ? "sales_accounts" : "purchase_accounts"))
        .map((l) => ({ id: l.id, label: l.name, sub: l.group_name })),
    [ledgers, isSales]
  );
  const invoiceOptions = useMemo(
    () =>
      invoices.map((v) => ({
        id: v.id,
        label: `${origKind === "sales" ? "Sales" : "Purchase"} #${v.voucher_no} · ${formatDate(v.date)} · ${v.party_name}`,
        sub: formatPaise(v.total, cur),
      })),
    [invoices, origKind, cur]
  );

  const settleLedgerIds = useMemo(() => {
    if (!isSettlement) return [] as number[];
    const ids = new Set<number>();
    for (const l of lines) {
      if (!l.led_id) continue;
      const raw = (vtype === "receipt" ? l.credit : l.debit).trim();
      const p = parseAmount(raw);
      if (raw !== "" && !isNaN(p) && p > 0) ids.add(l.led_id);
    }
    if (initial) {
      for (const a of initial.bill_allocations ?? []) ids.add(a.ledger_id);
    }
    return Array.from(ids).sort((a, b) => a - b);
  }, [lines, vtype, isSettlement, initial]);
  const settleKey = settleLedgerIds.join(",");

  useEffect(() => {
    if (!isSettlement) {
      setOpenBillsByLedger({});
      return;
    }
    const ids = settleKey ? settleKey.split(",").map(Number) : [];
    if (ids.length === 0) {
      setOpenBillsByLedger({});
      return;
    }
    let cancelled = false;
    const kind = vtype === "receipt" ? "receivable" : "payable";
    Promise.all(
      ids.map((id) =>
        api
          .openBills(company.id, kind, id)
          .then((b) => [id, b] as const)
          .catch(() => [id, [] as OpenBill[]] as const)
      )
    ).then((pairs) => {
      if (!cancelled) setOpenBillsByLedger(Object.fromEntries(pairs));
    });
    return () => {
      cancelled = true;
    };
  }, [company.id, vtype, isSettlement, settleKey]);

  function settlementRows(ledgerId: number): {
    bill_voucher_id: number;
    bill_voucher_type: VoucherType;
    bill_voucher_no: number;
    bill_date: string;
    available: number;
  }[] {
    const open = openBillsByLedger[ledgerId] ?? [];
    const existing = (initial?.bill_allocations ?? []).filter((a) => a.ledger_id === ledgerId);
    const out = open.map((b) => {
      const ex = existing.find((a) => a.bill_voucher_id === b.bill_voucher_id);
      return {
        bill_voucher_id: b.bill_voucher_id,
        bill_voucher_type: b.bill_voucher_type,
        bill_voucher_no: b.bill_voucher_no,
        bill_date: b.bill_date,
        available: b.outstanding + (ex?.amount ?? 0),
      };
    });
    for (const a of existing) {
      if (!out.some((r) => r.bill_voucher_id === a.bill_voucher_id)) {
        out.push({
          bill_voucher_id: a.bill_voucher_id,
          bill_voucher_type: a.bill_voucher_type,
          bill_voucher_no: a.bill_voucher_no,
          bill_date: a.bill_date,
          available: a.amount,
        });
      }
    }
    return out;
  }

  async function chooseInvoice(id: number | null) {
    setRefId(id);
    setSource(null);
    setRetQty({});
    setFormErr("");
    if (id == null) return;
    setSourceLoading(true);
    try {
      const src = await api.returnSource(id, initial?.id ?? null);
      setSource(src);
    } catch (e) {
      setFormErr(errMsg(e));
    } finally {
      setSourceLoading(false);
    }
  }

  const debits = lines.reduce((s, l) => {
    const p = parseAmount(l.debit);
    return s + (isNaN(p) ? 0 : p);
  }, 0);
  const credits = lines.reduce((s, l) => {
    const p = parseAmount(l.credit);
    return s + (isNaN(p) ? 0 : p);
  }, 0);
  const diff = debits - credits;

  const primaryGodownId = godowns.find((g) => g.is_primary)?.id ?? godowns[0]?.id ?? null;
  function discountInfo(
    r: ItemRow,
    gross: number
  ): { percent?: number; amount?: number; discount: number; error?: string } {
    const raw = r.discount.trim();
    if (raw === "") return { discount: 0 };
    if (raw.endsWith("%")) {
      const p = Number(raw.slice(0, -1).trim());
      if (!isFinite(p) || p <= 0 || p > 100) {
        return { discount: 0, error: "Discount percent must be between 0 and 100." };
      }
      const d = Math.round((gross * p) / 100);
      if (gross > 0 && d >= gross) {
        return { discount: d, error: "Discount must be less than the line amount." };
      }
      return { percent: p, discount: d };
    }
    const a = parseAmount(raw);
    if (isNaN(a) || a < 0) return { discount: 0, error: "Enter a valid discount amount." };
    if (gross > 0 && a >= gross) return { discount: a, error: "Discount must be less than the line amount." };
    return { amount: a, discount: a };
  }
  const rowGross = (r: ItemRow): number => {
    const q = parseQty(r.qty);
    const p = parseAmount(r.rate);
    if (isNaN(q) || isNaN(p)) return NaN;
    return Math.round(q * p);
  };
  const rowAmt = (r: ItemRow): number => {
    const g = rowGross(r);
    if (isNaN(g)) return NaN;
    return g - discountInfo(r, g).discount;
  };
  const returnLines = isReturn && source
    ? source.items.map((it) => {
        const qtyRaw = retQty[it.voucher_item_id] ?? "";
        const q = qtyRaw.trim() === "" ? NaN : parseQty(qtyRaw);
        const valid = !isNaN(q) && q > 0;
        const gross = valid ? Math.round(q * it.rate) : 0;
        const disc = valid && it.sold_qty > 1e-9 ? Math.round((it.discount_amount * q) / it.sold_qty) : 0;
        const amount = valid ? Math.max(0, gross - Math.min(disc, gross)) : 0;
        const tax = gstSplit(amount, it.gst_rate, source.is_interstate);
        return { it, qtyRaw, q, valid, gross, amount, tax };
      })
    : [];
  const itemTotal = isReturn
    ? returnLines.reduce((s, r) => s + r.amount, 0)
    : rows.reduce((s, r) => {
        const a = rowAmt(r);
        return s + (isNaN(a) ? 0 : a);
      }, 0);
  const chargeTotal = charges.reduce((s, c) => {
    const p = parseAmount(c.amount.trim());
    return s + (isNaN(p) || p <= 0 ? 0 : p);
  }, 0);
  const partyLedger = ledgers.find((l) => l.id === partyId);
  const interstate = isReturn
    ? source?.is_interstate ?? false
    : isInterstate(company.state, partyLedger?.state ?? "");
  const chargeTax = charges.reduce(
    (t, c) => {
      const p = parseAmount(c.amount.trim());
      const rate = Number(c.gst_rate.trim() || "0");
      if (isNaN(p) || p <= 0 || !isFinite(rate) || rate <= 0) return t;
      const x = gstSplit(p, rate, interstate);
      return { cgst: t.cgst + x.cgst, sgst: t.sgst + x.sgst, igst: t.igst + x.igst };
    },
    { cgst: 0, sgst: 0, igst: 0 }
  );
  const rowTax = (r: ItemRow) => {
    const it = stockItems.find((s) => s.id === r.item_id);
    const a = rowAmt(r);
    if (!it || isNaN(a)) return { cgst: 0, sgst: 0, igst: 0, total: 0 };
    return gstSplit(a, it.gst_rate, interstate);
  };
  const taxTotals = isReturn
    ? returnLines.reduce(
        (t, r) => ({
          cgst: t.cgst + r.tax.cgst,
          sgst: t.sgst + r.tax.sgst,
          igst: t.igst + r.tax.igst,
        }),
        { cgst: 0, sgst: 0, igst: 0 }
      )
    : rows.reduce(
        (t, r) => {
          const x = rowTax(r);
          return { cgst: t.cgst + x.cgst, sgst: t.sgst + x.sgst, igst: t.igst + x.igst };
        },
        { cgst: 0, sgst: 0, igst: 0 }
      );
  const allTax = {
    cgst: taxTotals.cgst + chargeTax.cgst,
    sgst: taxTotals.sgst + chargeTax.sgst,
    igst: taxTotals.igst + chargeTax.igst,
  };
  const grandTotal = itemTotal + allTax.cgst + allTax.sgst + allTax.igst + chargeTotal;

  async function save() {
    if (busy) return;
    setFormErr("");
    if (!date) {
      setFormErr("Select a voucher date.");
      return;
    }
    let manualNo: number | null = null;
    if (!initial) {
      const raw = vnoText.trim();
      if (raw !== "") {
        if (!/^\d+$/.test(raw)) {
          setFormErr("Voucher number must be a whole number greater than zero.");
          return;
        }
        const n = Number(raw);
        if (!Number.isSafeInteger(n) || n <= 0) {
          setFormErr("Voucher number must be a whole number greater than zero.");
          return;
        }
        if (n > 1_000_000_000) {
          setFormErr("Voucher number is too large.");
          return;
        }
        manualNo = n;
      }
    }
    const chargeList: { ledger_id: number; amount: number; gst_rate: number }[] = [];
    if (isInv || isReturn) {
      for (let i = 0; i < charges.length; i++) {
        const c = charges[i];
        if (!c.ledger_id && c.amount.trim() === "") continue;
        if (!c.ledger_id) {
          setFormErr(`Charge line ${i + 1}: select a ledger.`);
          return;
        }
        const a = parseAmount(c.amount.trim());
        if (isNaN(a) || a <= 0) {
          setFormErr(`Charge line ${i + 1}: enter an amount greater than zero.`);
          return;
        }
        const rate = c.gst_rate.trim() === "" ? 0 : Number(c.gst_rate.trim());
        if (!isFinite(rate) || rate < 0 || rate > 100) {
          setFormErr(`Charge line ${i + 1}: GST rate must be between 0 and 100.`);
          return;
        }
        chargeList.push({ ledger_id: c.ledger_id, amount: a, gst_rate: rate });
      }
    }
    let input: VoucherInput;
    if (isReturn) {
      if (!refId) {
        setFormErr("Select the original invoice.");
        return;
      }
      if (!source) {
        setFormErr("Load the original invoice first.");
        return;
      }
      const outItems: { item_id: number; qty: number; rate: number; ref_item_id: number }[] = [];
      for (const rl of returnLines) {
        if (rl.qtyRaw.trim() === "") continue;
        if (isNaN(rl.q) || rl.q <= 0) {
          setFormErr(`Item '${rl.it.item_name}': enter a quantity greater than zero.`);
          return;
        }
        if (rl.q > rl.it.returnable_qty + 1e-9) {
          setFormErr(
            `Item '${rl.it.item_name}': return quantity cannot exceed ${formatQty(
              rl.it.returnable_qty,
              rl.it.unit_decimals
            )} ${rl.it.unit_name}.`
          );
          return;
        }
        outItems.push({
          item_id: rl.it.item_id,
          qty: rl.q,
          rate: rl.it.rate,
          ref_item_id: rl.it.voucher_item_id,
        });
      }
      if (outItems.length === 0) {
        setFormErr("Enter a return quantity for at least one item.");
        return;
      }
      try {
        const expired = await api.returnExpiredBatches(
          company.id,
          vtype as "sales_return" | "purchase_return",
          date,
          outItems
        );
        if (expired.length > 0) {
          const parts = expired.map((eb) => {
            const si = stockItems.find((x) => x.id === eb.item_id);
            return `${eb.item_name} batch ${eb.batch_no} (expired ${formatDate(
              eb.expiry_date
            )}, qty ${formatQty(eb.qty, si?.unit_decimals ?? 2)})`;
          });
          const label = vtype === "sales_return" ? "credit note" : "debit note";
          const ok = await confirmDialog(
            `This ${label} returns expired batch stock: ${parts.join("; ")}. Save anyway?`
          );
          if (!ok) return;
        }
      } catch {
        // The expiry check is a warning only; the server still validates the voucher.
      }
      input = {
        company_id: company.id,
        voucher_type: vtype,
        date,
        narration: narration.trim() || null,
        party_ledger_id: source.party_ledger_id,
        item_ledger_id: source.item_ledger_id,
        ref_voucher_id: refId,
        items: outItems,
        charges: chargeList,
      };
    } else if (isInv) {
      if (!partyId) {
        setFormErr("Select a party ledger.");
        return;
      }
      if (!itemLedgerId) {
        setFormErr(`Select the ${isSales ? "sales" : "purchase"} ledger.`);
        return;
      }
      const outItems: {
        item_id: number;
        qty: number;
        rate: number;
        discount_percent?: number | null;
        discount_amount?: number | null;
        batch_no?: string | null;
        expiry_date?: string | null;
        godown_id?: number | null;
      }[] = [];
      const stockChecks: { item_id: number; qty: number }[] = [];
      let netSum = 0;
      for (let i = 0; i < rows.length; i++) {
        const r = rows[i];
        if (!r.item_id && r.qty.trim() === "" && r.rate.trim() === "") continue;
        if (!r.item_id) {
          setFormErr(`Item line ${i + 1}: select a stock item.`);
          return;
        }
        const q = parseQty(r.qty);
        if (isNaN(q) || q <= 0) {
          setFormErr(`Item line ${i + 1}: enter a quantity greater than zero.`);
          return;
        }
        const p = parseAmount(r.rate);
        if (isNaN(p) || p < 0) {
          setFormErr(`Item line ${i + 1}: enter a valid rate.`);
          return;
        }
        const gross = Math.round(q * p);
        const di = discountInfo(r, gross);
        if (di.error) {
          setFormErr(`Item line ${i + 1}: ${di.error}`);
          return;
        }
        const it = stockItems.find((x) => x.id === r.item_id);
        const row: {
          item_id: number;
          qty: number;
          rate: number;
          discount_percent?: number | null;
          discount_amount?: number | null;
          batch_no?: string | null;
          expiry_date?: string | null;
          godown_id?: number | null;
        } = { item_id: r.item_id, qty: q, rate: p };
        if (di.percent != null) row.discount_percent = di.percent;
        else if (di.amount != null) row.discount_amount = di.amount;
        if (it?.track_batches) {
          const b = r.batch_no.trim();
          const e = r.expiry_date.trim();
          if (!isSales && b === "") {
            setFormErr(`Item line ${i + 1}: enter a batch number for '${it.name}'.`);
            return;
          }
          if (b !== "") row.batch_no = b;
          if (!isSales && e !== "") row.expiry_date = e;
        } else if (r.batch_no.trim() !== "" || r.expiry_date.trim() !== "") {
          setFormErr(`Item line ${i + 1}: '${it?.name ?? "Item"}' is not batch-wise.`);
          return;
        }
        row.godown_id = r.godown_id ?? primaryGodownId;
        outItems.push(row);
        stockChecks.push({ item_id: r.item_id, qty: q });
        netSum += gross - di.discount;
      }
      if (outItems.length === 0) {
        setFormErr("Add at least one stock item line.");
        return;
      }
      if (netSum <= 0) {
        setFormErr("Voucher total must be greater than zero.");
        return;
      }
      input = {
        company_id: company.id,
        voucher_type: vtype,
        date,
        narration: narration.trim() || null,
        party_ledger_id: partyId,
        item_ledger_id: itemLedgerId,
        items: outItems,
        charges: chargeList,
      };
      if (vtype === "sales") {
        try {
          const sum = await api.stockSummary(company.id, date);
          const closing = new Map(sum.rows.map((r) => [r.item_id, r.closing_qty]));
          const oldQty = new Map<number, number>();
          if (initial) {
            for (const it of initial.items) {
              oldQty.set(it.item_id, (oldQty.get(it.item_id) ?? 0) + it.qty);
            }
          }
          const warn: string[] = [];
          for (const ch of stockChecks) {
            const avail = (closing.get(ch.item_id) ?? 0) + (initial ? oldQty.get(ch.item_id) ?? 0 : 0);
            if (avail - ch.qty < -1e-9) {
              const si = stockItems.find((x) => x.id === ch.item_id);
              warn.push(
                `${si?.name ?? "Item"} (stock ${formatQty(avail, si?.unit_decimals ?? 2)}, need ${formatQty(
                  ch.qty,
                  si?.unit_decimals ?? 2
                )})`
              );
            }
          }
          if (warn.length > 0) {
            const ok = await confirmDialog(
              `This sale takes stock below zero: ${warn.join("; ")}. Save anyway?`
            );
            if (!ok) return;
          }
          const expired = await api.voucherExpiredBatches(
            company.id,
            date,
            outItems,
            initial?.id ?? null
          );
          if (expired.length > 0) {
            const parts = expired.map((eb) => {
              const si = stockItems.find((x) => x.id === eb.item_id);
              return `${eb.item_name} batch ${eb.batch_no} (expired ${formatDate(
                eb.expiry_date
              )}, qty ${formatQty(eb.qty, si?.unit_decimals ?? 2)})`;
            });
            const ok = await confirmDialog(
              `This sale sells expired batch stock: ${parts.join("; ")}. Save anyway?`
            );
            if (!ok) return;
          }
        } catch {
          // Stock and expiry checks are warnings only; the server still validates the voucher.
        }
      } else if (vtype === "purchase") {
        try {
          const expired = await api.purchaseExpiredBatches(company.id, date, outItems);
          if (expired.length > 0) {
            const parts = expired.map((eb) => {
              const si = stockItems.find((x) => x.id === eb.item_id);
              return `${eb.item_name} batch ${eb.batch_no} (expired ${formatDate(
                eb.expiry_date
              )}, qty ${formatQty(eb.qty, si?.unit_decimals ?? 2)})`;
            });
            const ok = await confirmDialog(
              `This purchase receives expired batch stock: ${parts.join("; ")}. Save anyway?`
            );
            if (!ok) return;
          }
        } catch {
          // The expiry check is a warning only; the server still validates the voucher.
        }
      }
    } else {
      const entries: { ledger_id: number; amount: number }[] = [];
      for (let i = 0; i < lines.length; i++) {
        const l = lines[i];
        const dv = l.debit.trim();
        const cv = l.credit.trim();
        if (!l.led_id && !dv && !cv) continue;
        if (!l.led_id) {
          setFormErr(`Line ${i + 1}: select a ledger.`);
          return;
        }
        if (dv && cv) {
          setFormErr(`Line ${i + 1}: enter Debit or Credit, not both.`);
          return;
        }
        if (!dv && !cv) {
          setFormErr(`Line ${i + 1}: enter a debit or credit amount.`);
          return;
        }
        const p = parseAmount(dv || cv);
        if (isNaN(p) || p <= 0) {
          setFormErr(`Line ${i + 1}: enter a valid amount greater than zero.`);
          return;
        }
        entries.push({ ledger_id: l.led_id, amount: dv ? p : -p });
      }
      if (entries.length < 2) {
        setFormErr("Enter at least two ledger lines (one debit and one credit).");
        return;
      }
      const totalDr = entries.filter((e) => e.amount > 0).reduce((s, e) => s + e.amount, 0);
      const totalCr = entries.filter((e) => e.amount < 0).reduce((s, e) => s - e.amount, 0);
      if (totalDr !== totalCr) {
        setFormErr(
          `Voucher is not balanced. Difference: ${formatPaise(Math.abs(totalDr - totalCr), cur)}.`
        );
        return;
      }
      const billAllocations: BillAllocationInput[] = [];
      if (isSettlement) {
        for (const lid of settleLedgerIds) {
          const rows = settlementRows(lid);
          let sum = 0;
          for (const row of rows) {
            const raw = (allocAmounts[row.bill_voucher_id] ?? "").trim();
            if (raw === "") continue;
            const p = parseAmount(raw);
            if (isNaN(p) || p < 0) {
              setFormErr(`Bill #${row.bill_voucher_no}: enter a valid amount.`);
              return;
            }
            if (p === 0) continue;
            if (p > row.available) {
              setFormErr(
                `Bill #${row.bill_voucher_no}: amount cannot exceed ${formatPaise(row.available, cur)}.`
              );
              return;
            }
            sum += p;
            billAllocations.push({ bill_voucher_id: row.bill_voucher_id, amount: p });
          }
          const line = entries.find((e) => e.ledger_id === lid);
          const posted = line ? (vtype === "receipt" ? -line.amount : line.amount) : 0;
          if (sum > Math.max(0, posted)) {
            const lname = ledgers.find((l) => l.id === lid)?.name ?? "this ledger";
            setFormErr(
              `Allocated amount is more than the ${vtype === "receipt" ? "Receipt" : "Payment"} amount for ${lname}.`
            );
            return;
          }
        }
      }
      let instFields: {
        instrument_type?: string | null;
        instrument_no?: string | null;
        instrument_date?: string | null;
      } = {};
      if (isInstrument) {
        const itype = instType;
        const ino = itype === "cash" || itype === "" ? "" : instNo.trim();
        const idate = itype === "cash" || itype === "" ? "" : instDate.trim();
        if (itype !== "" && itype !== "cash") {
          if (ino === "") {
            setFormErr("Enter the instrument number.");
            return;
          }
          if (ino.length > 60) {
            setFormErr("Instrument number is too long (max 60 characters).");
            return;
          }
          if (!/^\d{4}-\d{2}-\d{2}$/.test(idate)) {
            setFormErr("Enter a valid instrument date (YYYY-MM-DD).");
            return;
          }
        }
        instFields = { instrument_type: itype, instrument_no: ino, instrument_date: idate };
      }
      input = {
        company_id: company.id,
        voucher_type: vtype,
        date,
        narration: narration.trim() || null,
        entries,
        ...(isSettlement ? { bill_allocations: billAllocations } : {}),
        ...instFields,
      };
    }
    if (costCentreId != null) input.cost_centre_id = costCentreId;
    if (!initial) input.voucher_no = manualNo;
    setBusy(true);
    try {
      const saved = initial ? await api.updateVoucher(initial.id, input) : await api.createVoucher(input);
      onSaved(saved);
    } catch (e) {
      setFormErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  const onFormKey = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if (e.ctrlKey && (e.key === "s" || e.key === "a")) {
      e.preventDefault();
      void save();
    } else if (e.key === "Escape") {
      e.preventDefault();
      onCancel();
    }
  };

  const title = `${voucherTitle(vtype)} Voucher${initial ? " (Alter)" : ""}`;

  if (loading) {
    return (
      <Screen title={title} hints={[{ key: "Esc", label: "Back" }]}>
        <Loading text="Loading masters..." />
      </Screen>
    );
  }

  return (
    <Screen
      title={title}
      hints={[
        { key: "Ctrl+S", label: initial ? "Update Voucher" : "Save Voucher" },
        { key: "Esc", label: "Cancel" },
        { key: "Tab", label: "Next Field" },
      ]}
    >
      <div
        className="form"
        style={{ maxWidth: isInv || isReturn ? 1060 : 980 }}
        tabIndex={-1}
        onKeyDown={onFormKey}
      >
        <div className="doc-head">
          <div className="inline-field">
            <label>Date</label>
            <DateInput aria-label="Date" value={date} onChange={setDate} />
          </div>
          {company.cost_centres_enabled && (
            <div className="inline-field">
              <label>Cost Centre</label>
              <select
                value={costCentreId ?? ""}
                onChange={(e) => setCostCentreId(e.target.value === "" ? null : Number(e.target.value))}
              >
                <option value="">None</option>
                {costCentres.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                    {c.category_name ? ` (${c.category_name})` : ""}
                  </option>
                ))}
              </select>
            </div>
          )}
          <div className="inline-field">
            <label>Voucher No.</label>
            {initial ? (
              <div style={{ padding: "4px 0", color: "var(--peacock)", fontWeight: 700 }}>
                {prefix}
                {vno}
              </div>
            ) : (
              <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                {prefix && (
                  <span style={{ color: "var(--peacock)", fontWeight: 700 }}>{prefix}</span>
                )}
                <input
                  type="text"
                  inputMode="numeric"
                  value={vnoText}
                  onChange={(e) => setVnoText(e.target.value)}
                  placeholder="Auto"
                  style={{ width: 110 }}
                />
                <span className="plain" style={{ fontSize: 11 }}>
                  Empty = auto
                </span>
              </div>
            )}
          </div>
          {isInv && (
            <>
              <div className="inline-field">
                <label>Party A/c</label>
                <Combobox
                  options={ledgerOptions}
                  value={partyId}
                  onChange={setPartyId}
                  placeholder="Type party ledger..."
                  autoFocus
                />
              </div>
              <div className="inline-field">
                <label>{isSales ? "Sales Ledger" : "Purchase Ledger"}</label>
                <Combobox
                  options={itemLedgerOptions}
                  value={itemLedgerId}
                  onChange={setItemLedgerId}
                  placeholder={isSales ? "Sales ledger..." : "Purchase ledger..."}
                />
              </div>
            </>
          )}
          {isReturn && (
            <div className="inline-field" style={{ minWidth: 420 }}>
              <label>Original {origKind === "sales" ? "Sales Invoice" : "Purchase Invoice"}</label>
              {initial ? (
                <div style={{ padding: "4px 0", color: "var(--peacock)", fontWeight: 700 }}>
                  {voucherTitle(source?.voucher_type ?? origKind)} #{source?.voucher_no ?? initial.ref_voucher_no ?? "?"}
                </div>
              ) : (
                <Combobox
                  options={invoiceOptions}
                  value={refId}
                  onChange={(id) => void chooseInvoice(id)}
                  placeholder={`Select ${origKind} invoice...`}
                  autoFocus
                />
              )}
            </div>
          )}
        </div>

        {date && date > todayISO() && (
          <div className="state-msg">Warning: this date is in the future.</div>
        )}

        {isInstrument && (
          <div className="doc-head">
            <div className="inline-field">
              <label>Instrument</label>
              <select
                value={instType}
                onChange={(e) => {
                  const v = e.target.value;
                  setInstType(v);
                  if (v === "" || v === "cash") {
                    setInstNo("");
                    setInstDate("");
                  }
                }}
              >
                <option value="">None</option>
                <option value="cash">Cash</option>
                <option value="cheque">Cheque</option>
                <option value="neft">NEFT</option>
                <option value="rtgs">RTGS</option>
                <option value="upi">UPI</option>
                <option value="card">Card</option>
                <option value="other">Other</option>
              </select>
            </div>
            {instType !== "" && instType !== "cash" && (
              <>
                <div className="inline-field">
                  <label>Instrument No.</label>
                  <input
                    type="text"
                    value={instNo}
                    onChange={(e) => setInstNo(e.target.value)}
                    placeholder="e.g. 123456"
                    style={{ maxWidth: 180 }}
                  />
                </div>
                <div className="inline-field">
                  <label>Instrument Date</label>
                  <DateInput aria-label="Instrument Date" value={instDate} onChange={setInstDate} />
                </div>
              </>
            )}
          </div>
        )}

        {isReturn && source && (
          <div className="summary-chips" style={{ marginBottom: 8 }}>
            <span>
              Party: <b>{source.party_name}</b>
            </span>
            <span>
              {isSales ? "Sales" : "Purchase"} Ledger: <b>{source.item_ledger_name}</b>
            </span>
            <span>Invoice date: {formatDate(source.date)}</span>
            <span>{source.is_interstate ? "Inter-state (IGST)" : "Intra-state (CGST + SGST)"}</span>
          </div>
        )}

        {isReturn && sourceLoading && <Loading text="Loading invoice lines..." />}
        {isReturn && !source && !sourceLoading && (
          <div className="state-msg">
            Select the original {origKind === "sales" ? "sales" : "purchase"} invoice to see the
            items you can return.
          </div>
        )}

        {isReturn && source && (
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th>Item</th>
                  <th>HSN</th>
                  <th className="num">Sold</th>
                  <th className="num">Already Returned</th>
                  <th className="num">Can Return</th>
                  <th className="num" style={{ width: 120 }}>
                    Return Qty
                  </th>
                  <th className="num">Rate</th>
                  <th className="num">Amount</th>
                  <th className="num">GST</th>
                </tr>
              </thead>
              <tbody>
                {returnLines.map((rl) => (
                  <tr key={rl.it.voucher_item_id}>
                    <td>
                      {rl.it.item_name}
                      {rl.it.batch_no && (
                        <div className="plain" style={{ fontSize: 11 }}>Batch: {rl.it.batch_no}</div>
                      )}
                      {rl.it.discount_amount > 0 && (
                        <div className="plain" style={{ fontSize: 11 }}>
                          Discount in bill: {formatPaise(rl.it.discount_amount, cur)}
                        </div>
                      )}
                    </td>
                    <td>{rl.it.hsn || "—"}</td>
                    <td className="num">
                      {formatQty(rl.it.sold_qty, rl.it.unit_decimals)} {rl.it.unit_name}
                    </td>
                    <td className="num">
                      {formatQty(rl.it.returned_qty, rl.it.unit_decimals)}
                    </td>
                    <td className="num">
                      {formatQty(rl.it.returnable_qty, rl.it.unit_decimals)}
                    </td>
                    <td>
                      <input
                        className="num"
                        style={{ width: "100%" }}
                        type="text"
                        inputMode="decimal"
                        placeholder="0"
                        disabled={rl.it.returnable_qty <= 0}
                        value={rl.qtyRaw}
                        onChange={(e) => {
                          const v = e.target.value;
                          setRetQty((q) => ({ ...q, [rl.it.voucher_item_id]: v }));
                        }}
                      />
                    </td>
                    <td className="num">{formatPaise(rl.it.rate, cur)}</td>
                    <td className="num">{formatPaise(rl.amount, cur)}</td>
                    <td className="num">
                      {rl.it.gst_rate > 0 ? (
                        <>
                          {formatPaise(rl.tax.total, cur)}
                          <div className="plain" style={{ fontSize: 11 }}>
                            {rl.it.gst_rate}%
                          </div>
                        </>
                      ) : (
                        "—"
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr className="total">
                  <td colSpan={7}>Total</td>
                  <td className="num">{formatPaise(itemTotal, cur)}</td>
                  <td className="num">
                    {formatPaise(taxTotals.cgst + taxTotals.sgst + taxTotals.igst, cur)}
                  </td>
                </tr>
              </tfoot>
            </table>
          </div>
        )}

        {isReturn && source && (
          <>
            <div className="summary-chips" style={{ marginTop: 8 }}>
              <span>
                Taxable: <b>{formatPaise(itemTotal, cur)}</b>
              </span>
              {interstate ? (
                <span>
                  IGST: <b>{formatPaise(taxTotals.igst, cur)}</b>
                </span>
              ) : (
                <>
                  <span>
                    CGST: <b>{formatPaise(taxTotals.cgst, cur)}</b>
                  </span>
                  <span>
                    SGST: <b>{formatPaise(taxTotals.sgst, cur)}</b>
                  </span>
                </>
              )}
              <span>
                Total: <b>{formatPaise(grandTotal, cur)}</b>
              </span>
              <span className="muted">{interstate ? "Inter-state (IGST)" : "Intra-state (CGST + SGST)"}</span>
            </div>
            <div className="state-msg" style={{ marginTop: 8 }}>
              {vtype === "sales_return"
                ? `Dr ${source.item_ledger_name} ${formatPaise(itemTotal, cur)}${
                    taxTotals.cgst + taxTotals.sgst + taxTotals.igst > 0
                      ? ` + GST ${formatPaise(taxTotals.cgst + taxTotals.sgst + taxTotals.igst, cur)}`
                      : ""
                  } / Cr ${source.party_name} ${formatPaise(grandTotal, cur)}`
                : `Dr ${source.party_name} ${formatPaise(grandTotal, cur)} / Cr ${source.item_ledger_name} ${formatPaise(itemTotal, cur)}${
                    taxTotals.cgst + taxTotals.sgst + taxTotals.igst > 0
                      ? ` + GST ${formatPaise(taxTotals.cgst + taxTotals.sgst + taxTotals.igst, cur)}`
                      : ""
                  }`}
            </div>
          </>
        )}

        {!isInv && !isReturn && (
          <>
            <div className="table-wrap">
              <table className="grid">
                <thead>
                  <tr>
                    <th style={{ width: "48%" }}>Particulars</th>
                    <th className="num" style={{ width: "20%" }}>
                      Debit
                    </th>
                    <th className="num" style={{ width: "20%" }}>
                      Credit
                    </th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  {lines.map((l, i) => (
                    <tr key={i}>
                      <td>
                        <Combobox
                          options={ledgerOptions}
                          value={l.led_id}
                          onChange={(id) =>
                            setLines((ls) => ls.map((x, idx) => (idx === i ? { ...x, led_id: id } : x)))
                          }
                          placeholder="Type ledger name..."
                          autoFocus={i === 0}
                        />
                      </td>
                      <td>
                        <input
                          className="num"
                          style={{ width: "100%" }}
                          type="text"
                          inputMode="decimal"
                          value={l.debit}
                          onChange={(e) => {
                            const v = e.target.value;
                            setLines((ls) =>
                              ls.map((x, idx) =>
                                idx === i
                                  ? { ...x, debit: v, credit: v.trim() !== "" ? "" : x.credit }
                                  : x
                              )
                            );
                          }}
                        />
                      </td>
                      <td>
                        <input
                          className="num"
                          style={{ width: "100%" }}
                          type="text"
                          inputMode="decimal"
                          value={l.credit}
                          onChange={(e) => {
                            const v = e.target.value;
                            setLines((ls) =>
                              ls.map((x, idx) =>
                                idx === i
                                  ? { ...x, credit: v, debit: v.trim() !== "" ? "" : x.debit }
                                  : x
                              )
                            );
                          }}
                        />
                      </td>
                      <td>
                        <button
                          className="small danger"
                          title="Remove line"
                          onClick={() =>
                            setLines((ls) =>
                              ls.length > 2
                                ? ls.filter((_, idx) => idx !== i)
                                : ls.map((x, idx) =>
                                    idx === i ? { led_id: null, debit: "", credit: "" } : x
                                  )
                            )
                          }
                        >
                          ×
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
                <tfoot>
                  <tr className="total">
                    <td>Total</td>
                    <td className="num">{formatPaise(debits, cur)}</td>
                    <td className="num">{formatPaise(credits, cur)}</td>
                    <td></td>
                  </tr>
                </tfoot>
              </table>
            </div>
            <div className="row">
              <button
                className="small"
                onClick={() => setLines((ls) => [...ls, { led_id: null, debit: "", credit: "" }])}
              >
                + Add Line
              </button>
              <span
                className={diff === 0 && debits > 0 ? "pos" : diff === 0 ? "muted" : "neg"}
              >
                {diff === 0
                  ? debits > 0
                    ? "Balanced"
                    : "Enter debit and credit amounts"
                  : `Difference: ${formatPaise(Math.abs(diff), cur)} ${
                      diff > 0 ? "(excess debit)" : "(excess credit)"
                    }`}
              </span>
            </div>
          </>
        )}

        {isSettlement && settleLedgerIds.length > 0 && (
          <div style={{ marginTop: 12 }}>
            {settleLedgerIds.map((lid) => {
              const rows = settlementRows(lid);
              if (rows.length === 0) return null;
              const lname = ledgers.find((l) => l.id === lid)?.name ?? "";
              const line = lines.find((l) => l.led_id === lid);
              const postedRaw = (vtype === "receipt" ? line?.credit : line?.debit) ?? "";
              const postedParsed = parseAmount(postedRaw.trim());
              const posted = isNaN(postedParsed) ? 0 : postedParsed;
              const used = rows.reduce((s, r) => {
                const p = parseAmount((allocAmounts[r.bill_voucher_id] ?? "").trim());
                return s + (isNaN(p) ? 0 : p);
              }, 0);
              return (
                <div key={lid} style={{ marginTop: 8 }}>
                  <div className="summary-chips">
                    <span>
                      <b>Settle Bills</b> · {lname}
                    </span>
                    <span>
                      {vtype === "receipt" ? "Receipt" : "Payment"}:{' '}
                      <b>{formatPaise(posted, cur)}</b>
                    </span>
                    <span>
                      Allocated: <b>{formatPaise(used, cur)}</b>
                    </span>
                    <span>
                      Unallocated: <b>{formatPaise(Math.max(0, posted - used), cur)}</b>
                    </span>
                  </div>
                  <div className="table-wrap">
                    <table className="grid">
                      <thead>
                        <tr>
                          <th>Bill</th>
                          <th>Date</th>
                          <th className="num">Open Balance</th>
                          <th className="num" style={{ width: 140 }}>
                            Allocate
                          </th>
                        </tr>
                      </thead>
                      <tbody>
                        {rows.map((r) => (
                          <tr key={r.bill_voucher_id}>
                            <td>
                              {voucherTitle(r.bill_voucher_type)} #{r.bill_voucher_no}
                            </td>
                            <td>{formatDate(r.bill_date)}</td>
                            <td className="num">{formatPaise(r.available, cur)}</td>
                            <td>
                              <input
                                className="num"
                                style={{ width: "100%" }}
                                type="text"
                                inputMode="decimal"
                                placeholder="0.00"
                                value={allocAmounts[r.bill_voucher_id] ?? ""}
                                onChange={(e) => {
                                  const v = e.target.value;
                                  setAllocAmounts((m) => ({ ...m, [r.bill_voucher_id]: v }));
                                }}
                              />
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </div>
              );
            })}
          </div>
        )}

        {isInv && (
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th style={{ width: "32%" }}>Stock Item</th>
                  <th className="num" style={{ width: "10%" }}>
                    Quantity
                  </th>
                  <th className="num" style={{ width: "12%" }}>
                    Rate
                  </th>
                  <th className="num" style={{ width: "11%" }}>
                    Discount
                  </th>
                  <th className="num" style={{ width: "12%" }}>
                    Amount
                  </th>
                  <th className="num" style={{ width: "9%" }}>
                    GST
                  </th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {rows.map((r, i) => {
                  const it = stockItems.find((s) => s.id === r.item_id);
                  const a = rowAmt(r);
                  const tx = rowTax(r);
                  return (
                    <tr key={i}>
                      <td>
                        <Combobox
                          options={itemOptions}
                          value={r.item_id}
                          onChange={(id) =>
                            setRows((rs) =>
                              rs.map((x, idx) =>
                                idx === i
                                  ? { ...x, item_id: id, batch_no: "", expiry_date: "", godown_id: null }
                                  : x
                              )
                            )
                          }
                          placeholder="Type item name..."
                        />
                        {it?.track_batches && (
                          <div style={{ display: "flex", gap: 4, marginTop: 4, flexWrap: "wrap" }}>
                            <input
                              type="text"
                              value={r.batch_no}
                              onChange={(e) => {
                                const v = e.target.value;
                                setRows((rs) => rs.map((x, idx) => (idx === i ? { ...x, batch_no: v } : x)));
                              }}
                              placeholder={isSales ? "Batch (blank = FEFO)" : "Batch no"}
                              style={{ flex: "1 1 110px", minWidth: 90 }}
                            />
                            {!isSales && (
                              <DateInput aria-label="Expiry date"
                                value={r.expiry_date}
                                onChange={(v) => {
                                  setRows((rs) =>
                                    rs.map((x, idx) => (idx === i ? { ...x, expiry_date: v } : x))
                                  );
                                }}
                                title="Expiry date (optional)"
                                style={{ flex: "1 1 120px", minWidth: 120 }}
                              />
                            )}
                          </div>
                        )}
                        {godowns.length > 1 && (
                          <select
                            value={r.godown_id ?? primaryGodownId ?? ""}
                            onChange={(e) => {
                              const v = e.target.value ? Number(e.target.value) : null;
                              setRows((rs) => rs.map((x, idx) => (idx === i ? { ...x, godown_id: v } : x)));
                            }}
                            title="Godown"
                            style={{ marginTop: 4, width: "100%" }}
                          >
                            {godowns.map((g) => (
                              <option key={g.id} value={g.id}>
                                {g.name}
                              </option>
                            ))}
                          </select>
                        )}
                      </td>
                      <td>
                        <input
                          className="num"
                          style={{ width: "100%" }}
                          type="text"
                          inputMode="decimal"
                          value={r.qty}
                          onChange={(e) => {
                            const v = e.target.value;
                            setRows((rs) => rs.map((x, idx) => (idx === i ? { ...x, qty: v } : x)));
                          }}
                        />
                        {it && <div className="plain" style={{ fontSize: 11 }}>{it.unit_name}</div>}
                      </td>
                      <td>
                        <input
                          className="num"
                          style={{ width: "100%" }}
                          type="text"
                          inputMode="decimal"
                          value={r.rate}
                          onChange={(e) => {
                            const v = e.target.value;
                            setRows((rs) => rs.map((x, idx) => (idx === i ? { ...x, rate: v } : x)));
                          }}
                        />
                      </td>
                      <td>
                        <input
                          className="num"
                          style={{ width: "100%" }}
                          type="text"
                          value={r.discount}
                          onChange={(e) => {
                            const v = e.target.value;
                            setRows((rs) => rs.map((x, idx) => (idx === i ? { ...x, discount: v } : x)));
                          }}
                          placeholder="10% or 50"
                          title="Percent (e.g. 10%) or amount"
                        />
                      </td>
                      <td className="num">{isNaN(a) ? "—" : formatPaise(a, cur)}</td>
                      <td className="num">
                        {it && it.gst_rate > 0 ? (
                          <>
                            {formatPaise(tx.total, cur)}
                            <div className="plain" style={{ fontSize: 11 }}>
                              {it.gst_rate}%
                            </div>
                          </>
                        ) : (
                          "—"
                        )}
                      </td>
                      <td>
                        <button
                          className="small danger"
                          title="Remove line"
                          onClick={() =>
                            setRows((rs) =>
                              rs.length > 1
                                ? rs.filter((_, idx) => idx !== i)
                                : [
                                    {
                                      item_id: null,
                                      qty: "",
                                      rate: "",
                                      discount: "",
                                      batch_no: "",
                                      expiry_date: "",
                                      godown_id: null,
                                    },
                                  ]
                            )
                          }
                        >
                          ×
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
              <tfoot>
                <tr className="total">
                  <td colSpan={4}>Total</td>
                  <td className="num">{formatPaise(itemTotal, cur)}</td>
                  <td className="num">
                    {formatPaise(taxTotals.cgst + taxTotals.sgst + taxTotals.igst, cur)}
                  </td>
                  <td></td>
                </tr>
              </tfoot>
            </table>
            <div className="row" style={{ marginTop: 8 }}>
              <button
                className="small"
                onClick={() =>
                  setRows((rs) => [
                    ...rs,
                    {
                      item_id: null,
                      qty: "",
                      rate: "",
                      discount: "",
                      batch_no: "",
                      expiry_date: "",
                      godown_id: null,
                    },
                  ])
                }
              >
                + Add Item
              </button>
            </div>
            <div className="summary-chips" style={{ marginTop: 8 }}>
              <span>
                Taxable: <b>{formatPaise(itemTotal, cur)}</b>
              </span>
              {interstate ? (
                <span>
                  IGST: <b>{formatPaise(taxTotals.igst, cur)}</b>
                </span>
              ) : (
                <>
                  <span>
                    CGST: <b>{formatPaise(taxTotals.cgst, cur)}</b>
                  </span>
                  <span>
                    SGST: <b>{formatPaise(taxTotals.sgst, cur)}</b>
                  </span>
                </>
              )}
              {chargeTotal > 0 && (
                <span>
                  Charges: <b>{formatPaise(chargeTotal, cur)}</b>
                </span>
              )}
              <span>
                Grand Total: <b>{formatPaise(grandTotal, cur)}</b>
              </span>
              <span className="muted">
                {partyId
                  ? `${interstate ? "Inter-state" : "Intra-state"}${
                      partyLedger?.state ? ` · ${partyLedger.state}` : ""
                    }`
                  : "Select a party to see GST"}
              </span>
            </div>
            <div className="state-msg" style={{ marginTop: 8 }}>
              {isSales
                ? `Dr Party ${formatPaise(grandTotal, cur)} / Cr ${itemLedgerId ? itemLedgerOptions.find((o) => o.id === itemLedgerId)?.label ?? "Sales" : "Sales"} ${formatPaise(itemTotal, cur)}${
                    allTax.cgst + allTax.sgst + allTax.igst > 0
                      ? ` + GST ${formatPaise(allTax.cgst + allTax.sgst + allTax.igst, cur)}`
                      : ""
                  }${chargeTotal > 0 ? ` + Charges ${formatPaise(chargeTotal, cur)}` : ""}`
                : `Dr ${itemLedgerId ? itemLedgerOptions.find((o) => o.id === itemLedgerId)?.label ?? "Purchases" : "Purchases"} ${formatPaise(itemTotal, cur)}${
                    allTax.cgst + allTax.sgst + allTax.igst > 0
                      ? ` + GST ${formatPaise(allTax.cgst + allTax.sgst + allTax.igst, cur)}`
                      : ""
                  }${chargeTotal > 0 ? ` + Charges ${formatPaise(chargeTotal, cur)}` : ""} / Cr Party ${formatPaise(grandTotal, cur)}`}
            </div>
          </div>
        )}

        {(isInv || (isReturn && source)) && (
          <div className="table-wrap" style={{ marginTop: 12 }}>
            <div className="summary-chips" style={{ marginBottom: 6 }}>
              <b>Other Charges</b>
              <span className="muted">
                GST on a charge posts to the CGST/SGST/IGST ledger like item GST.
              </span>
            </div>
            {charges.length > 0 && (
              <table className="grid">
                <thead>
                  <tr>
                    <th style={{ width: "45%" }}>Charge Ledger</th>
                    <th className="num" style={{ width: "20%" }}>
                      Amount
                    </th>
                    <th className="num" style={{ width: "15%" }}>
                      GST %
                    </th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  {charges.map((c, i) => (
                    <tr key={i}>
                      <td>
                        <Combobox
                          options={ledgerOptions}
                          value={c.ledger_id}
                          onChange={(id) =>
                            setCharges((cs) => cs.map((x, idx) => (idx === i ? { ...x, ledger_id: id } : x)))
                          }
                          placeholder="Type ledger name..."
                        />
                      </td>
                      <td>
                        <input
                          className="num"
                          style={{ width: "100%" }}
                          type="text"
                          inputMode="decimal"
                          value={c.amount}
                          onChange={(e) => {
                            const v = e.target.value;
                            setCharges((cs) => cs.map((x, idx) => (idx === i ? { ...x, amount: v } : x)));
                          }}
                        />
                      </td>
                      <td>
                        <input
                          className="num"
                          style={{ width: "100%" }}
                          type="text"
                          inputMode="decimal"
                          value={c.gst_rate}
                          onChange={(e) => {
                            const v = e.target.value;
                            setCharges((cs) => cs.map((x, idx) => (idx === i ? { ...x, gst_rate: v } : x)));
                          }}
                        />
                      </td>
                      <td>
                        <button
                          className="small danger"
                          title="Remove charge"
                          onClick={() => setCharges((cs) => cs.filter((_, idx) => idx !== i))}
                        >
                          ×
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
            {chargeTotal > 0 && (
              <div className="state-msg" style={{ marginTop: 6 }}>
                Charge GST: {formatPaise(chargeTax.cgst + chargeTax.sgst + chargeTax.igst, cur)}
                {chargeTax.cgst > 0 ? ` (CGST ${formatPaise(chargeTax.cgst, cur)}, SGST ${formatPaise(chargeTax.sgst, cur)})` : ""}
                {chargeTax.igst > 0 ? ` (IGST ${formatPaise(chargeTax.igst, cur)})` : ""}
              </div>
            )}
            <div className="row" style={{ marginTop: 6 }}>
              <button
                className="small"
                onClick={() => setCharges((cs) => [...cs, { ledger_id: null, amount: "", gst_rate: "0" }])}
              >
                + Add Charge
              </button>
            </div>
          </div>
        )}

        <div className="inline-field">
          <label>Narration</label>
          <textarea
            rows={2}
            value={narration}
            onChange={(e) => setNarration(e.target.value)}
            placeholder="Optional notes..."
          />
        </div>

        {formErr && <div className="formerror">{formErr}</div>}

        <div className="row voucher-actions">
          <button className="primary" onClick={() => void save()} disabled={busy}>
            {initial ? "Update Voucher" : "Save Voucher"}
          </button>
          <button onClick={onCancel}>Cancel</button>
        </div>
      </div>
    </Screen>
  );
}

function StockJournalEntry({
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
  const [items, setItems] = useState<StockItem[]>([]);
  const [godowns, setGodowns] = useState<Godown[]>([]);
  const [date, setDate] = useState(initial ? initial.date : defaultDate(company));
  const [narration, setNarration] = useState(initial?.narration ?? "");
  const [prefix, setPrefix] = useState(initial?.voucher_prefix ?? "");
  const [vnoText, setVnoText] = useState(initial ? String(initial.voucher_no) : "");
  const emptySjRow = {
    item_id: null as number | null,
    qty: "",
    batch_no: "",
    expiry_date: "",
    godown_id: null as number | null,
    to_item_id: null as number | null,
    to_godown_id: null as number | null,
    to_batch_no: "",
    to_expiry_date: "",
  };
  const [rows, setRows] = useState<
    {
      item_id: number | null;
      qty: string;
      batch_no: string;
      expiry_date: string;
      godown_id: number | null;
      to_item_id: number | null;
      to_godown_id: number | null;
      to_batch_no: string;
      to_expiry_date: string;
    }[]
  >(() =>
    initial && initial.items.length > 0
      ? initial.items.map((it) => ({
          item_id: it.item_id,
          qty: String(it.qty),
          batch_no: it.batch_no,
          expiry_date: it.expiry_date,
          godown_id: it.godown_id,
          to_item_id: it.to_item_id && it.to_item_id !== it.item_id ? it.to_item_id : null,
          to_godown_id: it.to_godown_id,
          to_batch_no: it.to_batch_no ?? "",
          to_expiry_date: it.to_expiry_date ?? "",
        }))
      : [emptySjRow]
  );
  const [formErr, setFormErr] = useState("");
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(true);
  const formRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!loading) formRef.current?.focus();
  }, [loading]);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const [its, gs, prefixes] = await Promise.all([
          api.listStockItems(company.id),
          api.listGodowns(company.id),
          api.listVoucherPrefixes(company.id),
        ]);
        if (cancelled) return;
        setItems(its);
        setGodowns(gs);
        setPrefix(initial?.voucher_prefix ?? prefixes.find((p) => p.voucher_type === "stock_journal")?.prefix ?? "");
        if (!initial) {
          const n = await api.nextVoucherNo(company.id, "stock_journal");
          if (!cancelled) setVnoText(String(n));
        }
      } catch (e) {
        if (!cancelled) setFormErr(errMsg(e));
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [company.id, initial]);

  const itemOptions = items.map((it) => ({ id: it.id, label: it.name, sub: it.unit_name }));

  async function save() {
    if (busy) return;
    setFormErr("");
    if (!date) {
      setFormErr("Select a voucher date.");
      return;
    }
    let manualNo: number | null = null;
    if (!initial) {
      const raw = vnoText.trim();
      if (raw !== "") {
        if (!/^\d+$/.test(raw) || Number(raw) <= 0) {
          setFormErr("Voucher number must be a whole number greater than zero.");
          return;
        }
        manualNo = Number(raw);
      }
    }
    const out: {
      item_id: number;
      qty: number;
      rate: number;
      godown_id: number | null;
      to_godown_id: number | null;
      batch_no?: string | null;
      expiry_date?: string | null;
      to_item_id?: number | null;
      to_batch_no?: string | null;
      to_expiry_date?: string | null;
    }[] = [];
    for (let i = 0; i < rows.length; i++) {
      const r = rows[i];
      if (!r.item_id && r.qty.trim() === "") continue;
      if (!r.item_id) {
        setFormErr(`Line ${i + 1}: select a stock item.`);
        return;
      }
      const q = parseQty(r.qty);
      if (isNaN(q) || q <= 0) {
        setFormErr(`Line ${i + 1}: enter a quantity greater than zero.`);
        return;
      }
      if (!r.godown_id) {
        setFormErr(`Line ${i + 1}: select the From godown.`);
        return;
      }
      if (!r.to_godown_id) {
        setFormErr(`Line ${i + 1}: select the To godown.`);
        return;
      }
      const it = items.find((x) => x.id === r.item_id);
      if (it?.track_batches && r.batch_no.trim() === "") {
        setFormErr(`Line ${i + 1}: enter a batch number for '${it.name}'.`);
        return;
      }
      const toIt = r.to_item_id ? items.find((x) => x.id === r.to_item_id) : null;
      const reclass = !!toIt && toIt.id !== r.item_id;
      if (!reclass && r.godown_id === r.to_godown_id) {
        setFormErr(`Line ${i + 1}: From and To godowns must be different.`);
        return;
      }
      if (reclass && toIt?.track_batches && r.to_batch_no.trim() === "") {
        setFormErr(`Line ${i + 1}: enter a batch number for '${toIt.name}'.`);
        return;
      }
      out.push({
        item_id: r.item_id,
        qty: q,
        rate: 0,
        godown_id: r.godown_id,
        to_godown_id: r.to_godown_id,
        batch_no: it?.track_batches ? r.batch_no.trim() : null,
        expiry_date: it?.track_batches ? r.expiry_date.trim() || null : null,
        to_item_id: reclass ? r.to_item_id : null,
        to_batch_no: reclass && toIt?.track_batches ? r.to_batch_no.trim() : null,
        to_expiry_date: reclass && toIt?.track_batches ? r.to_expiry_date.trim() || null : null,
      });
    }
    if (out.length === 0) {
      setFormErr("Add at least one stock item line.");
      return;
    }
    try {
      const expired = await api.stockJournalExpiredBatches(company.id, date, out);
      if (expired.length > 0) {
        const parts = expired.map((eb) => {
          const si = items.find((x) => x.id === eb.item_id);
          return `${eb.item_name} batch ${eb.batch_no} (expired ${formatDate(
            eb.expiry_date
          )}, qty ${formatQty(eb.qty, si?.unit_decimals ?? 2)})`;
        });
        const ok = await confirmDialog(
          `This stock journal moves expired batch stock: ${parts.join("; ")}. Save anyway?`
        );
        if (!ok) return;
      }
    } catch {
      // The expiry check is a warning only; the server still validates the voucher.
    }
    const input: VoucherInput = {
      company_id: company.id,
      voucher_type: "stock_journal",
      date,
      narration: narration.trim() || null,
      items: out,
    };
    if (!initial) input.voucher_no = manualNo;
    setBusy(true);
    try {
      const saved = initial ? await api.updateVoucher(initial.id, input) : await api.createVoucher(input);
      onSaved(saved);
    } catch (e) {
      setFormErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  if (loading) {
    return (
      <Screen title="Stock Journal Voucher" hints={[{ key: "Esc", label: "Back" }]}>
        <Loading text="Loading masters..." />
      </Screen>
    );
  }

  return (
    <Screen
      title={`Stock Journal Voucher${initial ? " (Alter)" : ""}`}
      hints={[
        { key: "Ctrl+S", label: initial ? "Update Voucher" : "Save Voucher" },
        { key: "Esc", label: "Cancel" },
      ]}
    >
      <div
        ref={formRef}
        className="form"
        style={{ maxWidth: 1280 }}
        tabIndex={-1}
        onKeyDown={(e) => {
          if (e.ctrlKey && (e.key === "s" || e.key === "a")) {
            e.preventDefault();
            void save();
          } else if (e.key === "Escape") {
            e.preventDefault();
            onCancel();
          }
        }}
      >
        <div className="doc-head">
          <div className="inline-field">
            <label>Date</label>
            <DateInput aria-label="Date" value={date} onChange={setDate} />
          </div>
          <div className="inline-field">
            <label>Voucher No.</label>
            {initial ? (
              <div style={{ padding: "4px 0", color: "var(--peacock)", fontWeight: 700 }}>
                {prefix}
                {initial.voucher_no}
              </div>
            ) : (
              <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                {prefix && <span style={{ color: "var(--peacock)", fontWeight: 700 }}>{prefix}</span>}
                <input
                  type="text"
                  inputMode="numeric"
                  value={vnoText}
                  onChange={(e) => setVnoText(e.target.value)}
                  placeholder="Auto"
                  style={{ width: 110 }}
                />
              </div>
            )}
          </div>
        </div>
        <div className="table-wrap">
          <table className="grid">
            <thead>
              <tr>
                <th style={{ width: "22%" }}>Stock Item</th>
                <th className="num">Qty</th>
                <th>Batch</th>
                <th>Expiry</th>
                <th>From Godown</th>
                <th>To Item</th>
                <th>To Godown</th>
                <th>To Batch</th>
                <th>To Expiry</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r, i) => {
                const it = items.find((x) => x.id === r.item_id);
                const toIt = r.to_item_id ? items.find((x) => x.id === r.to_item_id) : null;
                const reclass = !!toIt && toIt.id !== r.item_id;
                const set = (patch: Partial<(typeof rows)[number]>) =>
                  setRows((rs) => rs.map((x, idx) => (idx === i ? { ...x, ...patch } : x)));
                return (
                  <tr key={i}>
                    <td>
                      <Combobox
                        options={itemOptions}
                        value={r.item_id}
                        onChange={(id) => set({ item_id: id })}
                        placeholder="Type item name..."
                      />
                    </td>
                    <td>
                      <input
                        className="num"
                        style={{ width: "100%" }}
                        type="text"
                        inputMode="decimal"
                        value={r.qty}
                        onChange={(e) => set({ qty: e.target.value })}
                      />
                      {it && <div className="plain" style={{ fontSize: 11 }}>{it.unit_name}</div>}
                    </td>
                    <td>
                      {it?.track_batches ? (
                        <input
                          type="text"
                          style={{ width: "100%" }}
                          value={r.batch_no}
                          onChange={(e) => set({ batch_no: e.target.value })}
                          placeholder="Batch no"
                        />
                      ) : (
                        <span className="plain">—</span>
                      )}
                    </td>
                    <td>
                      {it?.track_batches ? (
                        <DateInput aria-label="Expiry date"
                          value={r.expiry_date}
                          onChange={(v) => set({ expiry_date: v })}
                        />
                      ) : (
                        <span className="plain">—</span>
                      )}
                    </td>
                    <td>
                      <select
                        value={r.godown_id ?? ""}
                        onChange={(e) => set({ godown_id: e.target.value ? Number(e.target.value) : null })}
                      >
                        <option value="">Select</option>
                        {godowns.map((g) => (
                          <option key={g.id} value={g.id}>{g.name}</option>
                        ))}
                      </select>
                    </td>
                    <td>
                      <Combobox
                        options={itemOptions}
                        value={r.to_item_id}
                        onChange={(id) =>
                          set({
                            to_item_id: id && id !== r.item_id ? id : null,
                            to_batch_no: "",
                            to_expiry_date: "",
                          })
                        }
                        placeholder="Same item"
                      />
                    </td>
                    <td>
                      <select
                        value={r.to_godown_id ?? ""}
                        onChange={(e) => set({ to_godown_id: e.target.value ? Number(e.target.value) : null })}
                      >
                        <option value="">Select</option>
                        {godowns.map((g) => (
                          <option key={g.id} value={g.id}>{g.name}</option>
                        ))}
                      </select>
                    </td>
                    <td>
                      {reclass && toIt?.track_batches ? (
                        <input
                          type="text"
                          style={{ width: "100%" }}
                          value={r.to_batch_no}
                          onChange={(e) => set({ to_batch_no: e.target.value })}
                          placeholder="Batch no"
                        />
                      ) : (
                        <span className="plain">—</span>
                      )}
                    </td>
                    <td>
                      {reclass && toIt?.track_batches ? (
                        <DateInput
                          aria-label="To expiry date"
                          value={r.to_expiry_date}
                          onChange={(v) => set({ to_expiry_date: v })}
                        />
                      ) : (
                        <span className="plain">—</span>
                      )}
                    </td>
                    <td>
                      <button
                        className="small danger"
                        title="Remove line"
                        onClick={() =>
                          setRows((rs) => (rs.length > 1 ? rs.filter((_, idx) => idx !== i) : [emptySjRow]))
                        }
                      >
                        ×
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          <div className="row" style={{ marginTop: 8 }}>
            <button
              className="small"
              onClick={() =>
                setRows((rs) => [...rs, emptySjRow])
              }
            >
              + Add Item
            </button>
          </div>
        </div>
        <div className="state-msg" style={{ marginTop: 8 }}>
          Stock Journal moves stock between godowns. To change one item into another, pick the new item
          in To Item; the new item takes the FIFO cost of the old item and both sides can sit in the
          same godown. It does not post any ledger entry. For a batch-wise item, use an existing batch
          and its expiry date.
        </div>
        <div className="inline-field">
          <label>Narration</label>
          <textarea
            rows={2}
            value={narration}
            onChange={(e) => setNarration(e.target.value)}
            placeholder="Optional notes..."
          />
        </div>
        {formErr && <div className="formerror">{formErr}</div>}
        <div className="row voucher-actions">
          <button className="primary" onClick={() => void save()} disabled={busy}>
            {initial ? "Update Voucher" : "Save Voucher"}
          </button>
          <button onClick={onCancel}>Cancel</button>
        </div>
      </div>
    </Screen>
  );
}
