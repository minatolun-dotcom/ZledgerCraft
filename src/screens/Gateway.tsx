import { useEffect, useState } from "react";
import {
  api,
  errMsg,
  type BackupInfo,
  type Company,
  type CompanyOverview,
  type DbHealth,
  type SessionUser,
  type VoucherType,
} from "../api";
import { DateInput, Modal, Screen, isTyping, useGlobalKeys, useScrollSel } from "../components";
import { confirmDialog } from "../confirm";
import { formatDate, todayISO } from "../format";

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(2)} MB`;
}

export default function Gateway({
  company,
  user,
  onMasters,
  onVouchers,
  onReports,
  onPayroll,
  onUsers,
  onSwitch,
  notify,
  fail,
  onCompanyUpdated,
}: {
  company: Company;
  user: SessionUser;
  onMasters: () => void;
  onVouchers: (t: VoucherType | null) => void;
  onReports: () => void;
  onPayroll: () => void;
  onUsers: () => void;
  onSwitch: (keepBanner?: boolean) => void;
  notify: (text: string) => void;
  fail: (text: string) => void;
  onCompanyUpdated?: (c: Company) => void;
}) {
  const [sel, setSel] = useState(0);
  const menuRef = useScrollSel<HTMLUListElement>(sel);
  const [ov, setOv] = useState<CompanyOverview | null>(null);
  const [dataOpen, setDataOpen] = useState(false);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [health, setHealth] = useState<DbHealth | null>(null);
  const [dataMsg, setDataMsg] = useState("");
  const [busy, setBusy] = useState(false);
  const [encPass, setEncPass] = useState("");
  const [restoreTarget, setRestoreTarget] = useState<string | null>(null);
  const [restorePass, setRestorePass] = useState("");
  const [restoreErr, setRestoreErr] = useState("");
  const [lockOpen, setLockOpen] = useState(false);
  const [lockVal, setLockVal] = useState("");
  const [lockShown, setLockShown] = useState(company.lock_date ?? "");
  const [lockMsg, setLockMsg] = useState("");
  const [lockBusy, setLockBusy] = useState(false);
  const [closeOpen, setCloseOpen] = useState(false);
  const [closeMsg, setCloseMsg] = useState("");
  const [closeBusy, setCloseBusy] = useState(false);

  useEffect(() => {
    api
      .companyOverview(company.id)
      .then(setOv)
      .catch((e) => fail(errMsg(e)));
  }, [company.id]);

  async function loadBackups() {
    try {
      setBackups(await api.listBackups());
    } catch (e) {
      setDataMsg(errMsg(e));
    }
  }

  function openData() {
    setDataOpen(true);
    setDataMsg("");
    setHealth(null);
    setEncPass("");
    setRestoreTarget(null);
    setRestorePass("");
    setRestoreErr("");
    void loadBackups();
  }

  useEffect(() => {
    setLockShown(company.lock_date ?? "");
  }, [company.lock_date, company.id]);

  function openLock() {
    setLockVal(lockShown);
    setLockMsg("");
    setLockOpen(true);
  }

  async function saveLock() {
    if (lockBusy) return;
    setLockBusy(true);
    setLockMsg("");
    try {
      const c = await api.setLockDate(company.id, lockVal);
      setLockShown(c.lock_date);
      setLockMsg(c.lock_date ? `Books are locked up to ${c.lock_date}.` : "Lock cleared. All dates are open.");
      notify(c.lock_date ? `Books locked up to ${c.lock_date}.` : "Lock cleared.");
    } catch (e) {
      setLockMsg(errMsg(e));
    } finally {
      setLockBusy(false);
    }
  }

  async function doCloseYear() {
    if (closeBusy) return;
    setCloseBusy(true);
    setCloseMsg("");
    try {
      const res = await api.closeFinancialYear(company.id);
      setCloseOpen(false);
      setLockShown(res.company.lock_date);
      onCompanyUpdated?.(res.company);
      const ov2 = await api.companyOverview(company.id).catch(() => null);
      if (ov2) setOv(ov2);
      notify(`Year closed up to ${res.fy_end}. New books start ${res.next_books_from}.`);
    } catch (e) {
      setCloseMsg(errMsg(e));
    } finally {
      setCloseBusy(false);
    }
  }

  async function backupNow() {
    if (busy) return;
    setBusy(true);
    setDataMsg("");
    try {
      const path = await api.backupDatabase();
      await loadBackups();
      setDataMsg(`Backup saved: ${path}`);
      notify("Backup saved.");
    } catch (e) {
      setDataMsg(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function backupEncrypted() {
    if (busy) return;
    if (encPass.trim().length < 8) {
      setDataMsg("Passphrase must have at least 8 characters.");
      return;
    }
    setBusy(true);
    setDataMsg("");
    try {
      const path = await api.backupDatabaseEncrypted(encPass);
      setEncPass("");
      await loadBackups();
      setDataMsg(`Encrypted backup saved: ${path}`);
      notify("Encrypted backup saved.");
    } catch (e) {
      setDataMsg(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function restoreEncrypted() {
    if (busy || !restoreTarget) return;
    if (!restorePass) {
      setRestoreErr("Enter the backup passphrase.");
      return;
    }
    setBusy(true);
    setRestoreErr("");
    setDataMsg("");
    try {
      const safety = await api.restoreEncryptedBackup(restoreTarget, restorePass);
      setRestoreTarget(null);
      setRestorePass("");
      notify(`Backup restored. Safety copy saved: ${safety}`);
      onSwitch(true);
    } catch (e) {
      setRestoreErr(errMsg(e));
      setBusy(false);
    }
  }

  async function verifyDb() {
    if (busy) return;
    setBusy(true);
    setDataMsg("");
    try {
      setHealth(await api.verifyDatabase());
    } catch (e) {
      setDataMsg(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function mergeBackup(name: string) {
    if (busy) return;
    if (
      !await confirmDialog(
        `Merge companies from backup '${name}' into the current books?\n\nCompanies with the same name are skipped. A safety backup is saved first.`
      )
    )
      return;
    setBusy(true);
    setDataMsg("");
    try {
      const res = await api.mergeBackup(name);
      const msg = `Merged ${res.merged.length} compan${res.merged.length === 1 ? "y" : "ies"}${
        res.skipped.length > 0 ? `, skipped ${res.skipped.length}` : ""
      }. Safety copy saved: ${res.safety}`;
      notify(msg);
      onSwitch(true);
    } catch (e) {
      setDataMsg(errMsg(e));
      setBusy(false);
    }
  }

  async function restore(name: string) {
    if (busy) return;
    if (
      !await confirmDialog(
        `Restore backup '${name}'?\n\nThis replaces all current data. A safety backup of the current data is saved first.`
      )
    )
      return;
    setBusy(true);
    setDataMsg("");
    try {
      const safety = await api.restoreBackup(name);
      notify(`Backup restored. Safety copy saved: ${safety}`);
      onSwitch(true);
    } catch (e) {
      setDataMsg(errMsg(e));
      setBusy(false);
    }
  }

  const isOwner = user.role === "owner";
  const items: { key: string; label: string; desc: string; act: () => void }[] = [
    { key: "M", label: "Masters", desc: "Groups, ledgers, stock", act: onMasters },
    { key: "T", label: "Transactions", desc: "Vouchers & Day Book", act: () => onVouchers(null) },
    { key: "R", label: "Reports", desc: "P&L, Balance Sheet, GST, Stock...", act: onReports },
    { key: "P", label: "Payroll", desc: "Employees, attendance, payslips, PF/ESI/TDS", act: onPayroll },
    ...(isOwner
      ? [
          { key: "B", label: "Backup & Data", desc: "Backup, restore, verify", act: openData },
          { key: "L", label: "Lock Books", desc: "Lock vouchers up to a date", act: openLock },
          {
            key: "Y",
            label: "Close Financial Year",
            desc: "Carry balances to the next year",
            act: () => {
              setCloseMsg("");
              setCloseOpen(true);
            },
          },
        ]
      : []),
    { key: "C", label: "Change Company", desc: "Switch books", act: () => onSwitch() },
    ...(isOwner
      ? [
          {
            key: "U",
            label: "Users & Settings",
            desc: "Users, roles, settings, updates",
            act: onUsers,
          },
        ]
      : []),
  ];

  useGlobalKeys(
    (e) => {
      if (dataOpen) {
        if (e.key === "Escape") {
          e.preventDefault();
          if (!busy) setDataOpen(false);
        }
        return;
      }
      if (lockOpen) {
        if (e.key === "Escape") {
          e.preventDefault();
          if (!lockBusy) setLockOpen(false);
        }
        return;
      }
      if (closeOpen) {
        if (e.key === "Escape") {
          e.preventDefault();
          if (!closeBusy) setCloseOpen(false);
        }
        return;
      }
      if (isTyping(e)) return;
      if (e.altKey && (e.key === "F8" || e.key === "F9")) {
        e.preventDefault();
        onVouchers(e.key === "F8" ? "sales_return" : "purchase_return");
        return;
      }
      const fkeys: Record<string, VoucherType> = {
        F4: "contra",
        F5: "payment",
        F6: "receipt",
        F7: "journal",
        F8: "sales",
        F9: "purchase",
      };
      if (fkeys[e.key]) {
        e.preventDefault();
        onVouchers(fkeys[e.key]);
        return;
      }
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, items.length - 1));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key === "Enter") {
        e.preventDefault();
        items[sel]?.act();
      } else if (e.key === "Escape") {
        e.preventDefault();
        onSwitch();
      } else {
        const k = e.key.toUpperCase();
        const idx = items.findIndex((it) => it.key === k);
        if (idx >= 0) {
          e.preventDefault();
          setSel(idx);
          items[idx].act();
        }
      }
    },
    [sel, company.id, dataOpen, busy, lockOpen, lockBusy, closeOpen, closeBusy]
  );

  return (
    <Screen
      title="Gateway of Tally"
      hints={[
        { key: "↑↓", label: "Move" },
        { key: "Enter", label: "Select" },
        { key: "Esc", label: "Change Company" },
        { key: "F4", label: "Contra" },
        { key: "F5", label: "Payment" },
        { key: "F6", label: "Receipt" },
        { key: "F7", label: "Journal" },
        { key: "F8", label: "Sales" },
        { key: "F9", label: "Purchase" },
        { key: "Alt+F8", label: "Credit Note" },
        { key: "Alt+F9", label: "Debit Note" },
      ]}
    >
      {user.role === "viewer" && (
        <div className="state-msg" style={{ marginTop: 0, marginBottom: 12 }}>
          You are signed in as a viewer. You can read reports and lists, but you cannot change
          books.
        </div>
      )}
      {company.year_closed_until && (
        <div
          className="state-msg"
          style={{
            border: "1px solid var(--peacock)",
            color: "var(--peacock)",
            fontWeight: 700,
            padding: "8px 12px",
            marginBottom: 12,
          }}
        >
          Year closed up to {formatDate(company.year_closed_until)}. New books start{" "}
          {formatDate(company.books_from)}. Old year vouchers are read-only.
        </div>
      )}
      <div className="panels">
        <div className="panel" style={{ minWidth: 360 }}>
          <h3>Sections</h3>
          <ul className="menu" role="listbox" aria-label="Sections" ref={menuRef}>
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
                    it.act();
                  }
                }}
                onDoubleClick={() => it.act()}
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
          <div className="kv">
            <span>Books from</span>
            <span>{formatDate(company.books_from)}</span>
          </div>
          <div className="kv">
            <span>Financial year ends</span>
            <span>{formatDate(company.fy_end)}</span>
          </div>
          <div className="kv">
            <span>Today</span>
            <span>{formatDate(todayISO())}</span>
          </div>
          <div className="kv">
            <span>State</span>
            <span>{company.state || "—"}</span>
          </div>
          <div className="kv">
            <span>GSTIN</span>
            <span>{company.gstin || "—"}</span>
          </div>
          <div className="kv">
            <span>Books locked up to</span>
            <span>{lockShown ? formatDate(lockShown) : "—"}</span>
          </div>
          <div className="kv">
            <span>Ledgers</span>
            <span>{ov ? ov.ledgers : "..."}</span>
          </div>
          <div className="kv">
            <span>Stock items</span>
            <span>{ov ? ov.stock_items : "..."}</span>
          </div>
          <div className="kv">
            <span>Vouchers</span>
            <span>{ov ? ov.vouchers : "..."}</span>
          </div>
          {company.address && <div className="state-msg">{company.address}</div>}
          <div className="state-msg">
            Quick keys: F4 Contra · F5 Payment · F6 Receipt · F7 Journal · F8 Sales · F9 Purchase.
            Start with Masters to create ledgers and stock items.
          </div>
        </div>
      </div>
      {dataOpen && (
        <Modal
          open
          onClose={() => !busy && setDataOpen(false)}
          width={760}
          maxWidth="92vw"
          labelledBy="backup-title"
        >
          <>
            <h3 id="backup-title" style={{ marginTop: 0, color: "var(--peacock)" }}>
              Backup &amp; Data
            </h3>
            {dataMsg && <div className="state-msg">{dataMsg}</div>}
            {health && (
              <div className={health.ok ? "pos" : "formerror"} style={{ marginBottom: 8 }}>
                {health.ok ? "OK: " : "Problem: "}
                {health.detail}
                {health.ok ? ` Companies: ${health.companies}. Vouchers: ${health.vouchers}.` : ""}
              </div>
            )}
            <div className="state-msg" style={{ marginTop: 0 }}>
              Backups are stored in the app data folder. Restore replaces all companies and books.
              Merge adds companies from a backup that are not in the books yet; a company with the
              same name is skipped. A safety backup is saved before every restore or merge.
            </div>
            <div className="table-wrap">
              <table className="grid">
                <thead>
                  <tr>
                    <th>Backup File</th>
                    <th>Saved</th>
                    <th className="num">Size</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  {backups.map((b) => (
                    <tr key={b.name}>
                      <td>
                        {b.name}
                        {b.encrypted && <span className="plain"> · encrypted</span>}
                      </td>
                      <td>{new Date(b.modified).toLocaleString()}</td>
                      <td className="num">{formatBytes(b.size_bytes)}</td>
                      <td style={{ textAlign: "right" }}>
                        {!b.encrypted && (
                          <button
                            className="small"
                            disabled={busy}
                            style={{ marginRight: 6 }}
                            onClick={() => void mergeBackup(b.name)}
                          >
                            Merge
                          </button>
                        )}
                        <button
                          className="small danger"
                          disabled={busy}
                          onClick={() => {
                            if (b.encrypted) {
                              setRestoreTarget(b.name);
                              setRestorePass("");
                              setRestoreErr("");
                            } else {
                              void restore(b.name);
                            }
                          }}
                        >
                          Restore
                        </button>
                      </td>
                    </tr>
                  ))}
                  {backups.length === 0 && (
                    <tr>
                      <td colSpan={4} className="plain">
                        No backups yet. Click Backup Now to create one.
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
            {restoreTarget && (
              <div className="panel" style={{ marginTop: 12 }}>
                <div style={{ marginBottom: 6 }}>
                  Enter the passphrase for <b>{restoreTarget}</b>. The backup is checked first; your
                  current data stays as it is if the passphrase is wrong.
                </div>
                <div className="row">
                  <input
                    type="password"
                    aria-label="Backup passphrase"
                    placeholder="Backup passphrase"
                    autoFocus
                    value={restorePass}
                    onChange={(e) => setRestorePass(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") void restoreEncrypted();
                    }}
                    disabled={busy}
                  />
                  <button className="danger" onClick={() => void restoreEncrypted()} disabled={busy}>
                    Restore Backup
                  </button>
                  <button
                    onClick={() => {
                      setRestoreTarget(null);
                      setRestorePass("");
                      setRestoreErr("");
                    }}
                    disabled={busy}
                  >
                    Cancel
                  </button>
                </div>
                {restoreErr && (
                  <div className="formerror" style={{ marginTop: 6 }}>
                    {restoreErr}
                  </div>
                )}
              </div>
            )}
            <div className="row" style={{ marginTop: 12 }}>
              <button onClick={() => void verifyDb()} disabled={busy}>
                Verify Database
              </button>
              <button onClick={() => setDataOpen(false)} disabled={busy}>
                Close (Esc)
              </button>
              <button className="primary" onClick={() => void backupNow()} disabled={busy}>
                Backup Now
              </button>
            </div>
            <div className="panel" style={{ marginTop: 12 }}>
              <div style={{ marginBottom: 6 }}>
                <b>Encrypted backup</b>: protect the backup with a passphrase. Keep the passphrase
                safe. Without it, the encrypted backup cannot be restored.
              </div>
              <div className="row">
                <input
                  type="password"
                  aria-label="New backup passphrase"
                  placeholder="Passphrase (at least 8 characters)"
                  value={encPass}
                  onChange={(e) => setEncPass(e.target.value)}
                  disabled={busy}
                />
                <button onClick={() => void backupEncrypted()} disabled={busy}>
                  Encrypted Backup
                </button>
              </div>
            </div>
          </>
        </Modal>
      )}
      {lockOpen && (
        <Modal
          open
          onClose={() => !lockBusy && setLockOpen(false)}
          width={460}
          maxWidth="92vw"
          labelledBy="lock-title"
        >
          <>
            <h3 id="lock-title" style={{ marginTop: 0, color: "var(--peacock)" }}>
              Lock Books
            </h3>
            <div className="state-msg" style={{ marginTop: 0 }}>
              Current lock date: {lockShown || "None"}. Vouchers dated on or before the lock date
              cannot be added, edited or deleted.
            </div>
            <div className="inline-field">
              <label>Lock Date</label>
              <DateInput aria-label="Lock Date" value={lockVal} onChange={setLockVal} />
              <span className="plain">Leave empty and save to clear the lock.</span>
            </div>
            {lockMsg && <div className="state-msg">{lockMsg}</div>}
            <div className="row">
              <button onClick={() => setLockOpen(false)} disabled={lockBusy}>
                Cancel (Esc)
              </button>
              <button className="primary" onClick={() => void saveLock()} disabled={lockBusy}>
                Save
              </button>
            </div>
          </>
        </Modal>
      )}
      {closeOpen && (
        <Modal
          open
          onClose={() => !closeBusy && setCloseOpen(false)}
          width={480}
          maxWidth="92vw"
          labelledBy="close-year-title"
        >
          <>
            <h3 id="close-year-title" style={{ marginTop: 0, color: "var(--peacock)" }}>
              Close Financial Year
            </h3>
            <div className="state-msg" style={{ marginTop: 0 }}>
              Close <b>{formatDate(company.books_from)}</b> to <b>{formatDate(company.fy_end)}</b>?
              <br />
              A safety backup is saved first. The closing balances are recorded, the next year
              starts on {formatDate(company.fy_end)} + 1 day, and the old year becomes read-only.
              This cannot be undone from the app; restore the backup if needed.
            </div>
            {closeMsg && <div className="state-msg">{closeMsg}</div>}
            <div className="row">
              <button onClick={() => setCloseOpen(false)} disabled={closeBusy}>
                Cancel (Esc)
              </button>
              <button className="primary" onClick={() => void doCloseYear()} disabled={closeBusy}>
                {closeBusy ? "Closing..." : "Close Year"}
              </button>
            </div>
          </>
        </Modal>
      )}
    </Screen>
  );
}
