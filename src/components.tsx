import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type InputHTMLAttributes,
  type ReactNode,
  type Ref,
} from "react";
import { roleLabel, type Company, type SessionUser } from "./api";
import { formatDate, todayISO } from "./format";

export interface Hint {
  key: string;
  label: string;
}

export type NavSection = "gateway" | "vouchers" | "reports" | "payroll" | "masters";

const NAV_TABS: { section: NavSection; label: string; key: string }[] = [
  { section: "gateway", label: "Gateway", key: "G" },
  { section: "vouchers", label: "Vouchers", key: "V" },
  { section: "reports", label: "Reports", key: "R" },
  { section: "payroll", label: "Payroll", key: "P" },
  { section: "masters", label: "Masters", key: "M" },
];

export function Screen({ title, children, hints }: { title: string; children: ReactNode; hints: Hint[] }) {
  return (
    <div className="screen">
      <div className="titlebar">
        <h1>{title}</h1>
      </div>
      <main className="content">{children}</main>
      <footer className="hints">
        {hints.map((h, i) => (
          <span key={i}>
            {h.key && <b>{h.key}</b>}
            {h.label}
          </span>
        ))}
      </footer>
    </div>
  );
}

// Keep the selected menu row visible in the scroll area.
export function useScrollSel<T extends HTMLElement>(
  sel: number,
  itemSelector?: string,
  resetKey?: unknown
) {
  const ref = useRef<T | null>(null);
  useEffect(() => {
    const root = ref.current;
    if (!root) return;
    const row = itemSelector
      ? Array.from(root.querySelectorAll<HTMLElement>(itemSelector))[sel]
      : (root.children[sel] as HTMLElement | undefined);
    row?.scrollIntoView({ block: "nearest" });
  }, [sel, itemSelector, resetKey]);
  return ref;
}

// Native date picker plus the same day-month-year format the app uses elsewhere.
export function DateInput({
  value,
  onChange,
  className,
  style,
  ...rest
}: Omit<InputHTMLAttributes<HTMLInputElement>, "type" | "value" | "onChange"> & {
  value: string;
  onChange: (v: string) => void;
}) {
  return (
    <span className={"date-field" + (className ? " " + className : "")} style={style}>
      <input type="date" value={value} onChange={(e) => onChange(e.target.value)} {...rest} />
      <span className="date-fmt">{value ? formatDate(value) : ""}</span>
    </span>
  );
}

const FOCUSABLE =
  'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])';

// Shared modal: backdrop click, Esc close, focus trap and focus return.
export function Modal({
  open,
  onClose,
  width,
  maxWidth = "92vw",
  labelledBy,
  children,
}: {
  open: boolean;
  onClose: () => void;
  width?: number;
  maxWidth?: string;
  labelledBy?: string;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDivElement | null>(null);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;

  useEffect(() => {
    if (!open) return;
    const prev = document.activeElement as HTMLElement | null;
    const el = ref.current;
    const focusables = () =>
      Array.from(el?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? []).filter(
        (n) => n.getClientRects().length > 0
      );

    if (el && !el.contains(document.activeElement)) {
      (focusables()[0] ?? el).focus();
    }

    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        closeRef.current();
      } else if (e.key === "Tab") {
        const list = focusables();
        if (list.length === 0) {
          e.preventDefault();
          el?.focus();
          return;
        }
        const first = list[0];
        const last = list[list.length - 1];
        const active = document.activeElement as HTMLElement | null;
        const inside = el?.contains(active) ?? false;
        if (e.shiftKey) {
          if (active === first || !inside) {
            e.preventDefault();
            last.focus();
          }
        } else if (active === last || !inside) {
          e.preventDefault();
          first.focus();
        }
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      if (prev && document.contains(prev)) prev.focus();
    };
  }, [open]);

  if (!open) return null;
  return (
    <div className="modal-back" onClick={onClose}>
      <div
        ref={ref}
        className="modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={labelledBy}
        tabIndex={-1}
        style={{ width, maxWidth }}
        onClick={(e) => e.stopPropagation()}
      >
        {children}
      </div>
    </div>
  );
}

export function BrandHeader({
  company,
  section,
  onNavigate,
  onSwitch,
  user,
  onLock,
}: {
  company: Company | null;
  section?: NavSection | null;
  onNavigate?: (section: NavSection) => void;
  onSwitch?: () => void;
  user?: SessionUser | null;
  onLock?: () => void;
}) {
  const showTabs = Boolean(company && section && onNavigate);
  return (
    <>
      <div className="block-strip" aria-hidden="true" />
      <header className="topbar">
        <div className="brand">
          <div className="brand-mark" aria-hidden="true">Z</div>
          <div className="brand-text">
            <div className="brand-name">ZledgerCraft</div>
            <div className="brand-sub">
              {company ? `Books of ${company.name}` : "Accounting and inventory"}
            </div>
          </div>
        </div>
        <div className="topinfo">
          {company ? (
            <>
              <div className="company-chip">
                <b>{company.name}</b>
                <span>{company.gstin ? `GSTIN ${company.gstin}` : company.state || "Books"}</span>
              </div>
              <div className="topdate">
                <b>{formatDate(todayISO())}</b>
                <span>
                  FY {formatDate(company.books_from)} to {formatDate(company.fy_end)}
                </span>
              </div>
            </>
          ) : (
            <span className="head-note">Clean-room books for small business</span>
          )}
          {user && (
            <div className="user-chip">
              <b>{user.name}</b>
              <span>{roleLabel(user.role)}</span>
              {onLock && (
                <button type="button" className="small" onClick={onLock}>
                  Lock
                </button>
              )}
            </div>
          )}
        </div>
      </header>
      {showTabs && (
        <nav className="tab-row" aria-label="Main sections">
          {NAV_TABS.map((t) => (
            <button
              key={t.section}
              type="button"
              className={"tab" + (section === t.section ? " active" : "")}
              aria-current={section === t.section ? "page" : undefined}
              onClick={() => onNavigate?.(t.section)}
            >
              {t.label}
              <span className="tab-k">{t.key}</span>
            </button>
          ))}
          <span className="tab-spacer" />
          {onSwitch && (
            <button type="button" className="tab plain" onClick={onSwitch}>
              Change company
            </button>
          )}
        </nav>
      )}
    </>
  );
}

export function isTyping(e: { target: EventTarget | null }): boolean {
  const t = e.target as HTMLElement | null;
  if (!t) return false;
  const tag = t.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || t.isContentEditable;
}

export function useGlobalKeys(handler: (e: KeyboardEvent) => void, deps: unknown[]) {
  useEffect(() => {
    const h = (e: KeyboardEvent) => handler(e);
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
}

export interface ComboOption {
  id: number;
  label: string;
  sub?: string;
}

export function Combobox({
  options,
  value,
  onChange,
  placeholder,
  autoFocus,
  inputRef,
}: {
  options: ComboOption[];
  value: number | null;
  onChange: (id: number | null) => void;
  placeholder?: string;
  autoFocus?: boolean;
  inputRef?: Ref<HTMLInputElement>;
}) {
  const [text, setText] = useState("");
  const [open, setOpen] = useState(false);
  const [hi, setHi] = useState(0);
  const prevValue = useRef<number | null>(value);

  useEffect(() => {
    if (value != null) {
      const opt = options.find((o) => o.id === value);
      if (opt) setText(opt.label);
      prevValue.current = value;
    } else if (prevValue.current != null) {
      setText("");
      prevValue.current = null;
    }
  }, [value, options]);

  const filtered = useMemo(() => {
    const q = text.trim().toLowerCase();
    const list = q
      ? options.filter(
          (o) => o.label.toLowerCase().includes(q) || (o.sub ?? "").toLowerCase().includes(q)
        )
      : options;
    return list.slice(0, 40);
  }, [options, text]);

  useEffect(() => {
    if (hi >= filtered.length) setHi(0);
  }, [filtered.length, hi]);

  const pick = (o: ComboOption) => {
    prevValue.current = o.id;
    setText(o.label);
    setOpen(false);
    onChange(o.id);
  };

  const exact = () => {
    const q = text.trim().toLowerCase();
    if (!q) return null;
    return options.find((o) => o.label.toLowerCase() === q) ?? null;
  };

  return (
    <div className="combo">
      <input
        ref={inputRef}
        type="text"
        value={text}
        placeholder={placeholder}
        autoFocus={autoFocus}
        role="combobox"
        aria-expanded={open}
        onChange={(e) => {
          const v = e.target.value;
          setText(v);
          setOpen(true);
          setHi(0);
          if (value != null) {
            prevValue.current = null;
            onChange(null);
          }
        }}
        onFocus={() => setOpen(true)}
        onBlur={() => {
          setOpen(false);
          if (value == null) {
            const m = exact();
            if (m) pick(m);
          }
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") {
            e.preventDefault();
            setOpen(true);
            setHi((h) => Math.min(h + 1, Math.max(filtered.length - 1, 0)));
          } else if (e.key === "ArrowUp") {
            e.preventDefault();
            setHi((h) => Math.max(h - 1, 0));
          } else if (e.key === "Enter") {
            if (open && filtered[hi]) {
              e.preventDefault();
              pick(filtered[hi]);
            } else {
              const m = exact();
              if (m) {
                e.preventDefault();
                pick(m);
              }
            }
          } else if (e.key === "Escape") {
            if (open) {
              e.preventDefault();
              e.stopPropagation();
              setOpen(false);
            }
          }
        }}
      />
      {open && filtered.length > 0 && (
        <div className="drop">
          {filtered.map((o, i) => (
            <div
              key={o.id}
              className={"opt" + (i === hi ? " hi" : "")}
              onMouseDown={(e) => e.preventDefault()}
              onMouseEnter={() => setHi(i)}
              onClick={() => pick(o)}
            >
              <span>{o.label}</span>
              {o.sub && <span className="sub">{o.sub}</span>}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export function StateMessage({ text }: { text: string }) {
  return <div className="state-msg">{text}</div>;
}

// Text plus a small moving ring, so a wait is visible without a frozen screen.
export function Loading({ text = "Loading..." }: { text?: string }) {
  return (
    <div className="state-msg loading" role="status" aria-live="polite">
      <span className="spinner" aria-hidden="true" />
      {text}
    </div>
  );
}
