import { useEffect, useState } from "react";
import {
  api,
  errMsg,
  roleLabel,
  type AppSettings,
  type LanClient,
  type LanInfo,
  type SessionUser,
  type UpdateInstallResult,
  type UpdateInfo,
  type User,
  type UserRole,
} from "../api";
import { Screen, isTyping, useGlobalKeys } from "../components";
import { confirmDialog } from "../confirm";
import { formatDate } from "../format";

interface EditForm {
  id: number | null;
  name: string;
  role: UserRole;
  active: boolean;
  password: string;
}

export default function Users({
  currentUser,
  onBack,
  notify,
  onSettingsSaved,
}: {
  currentUser: SessionUser;
  onBack: () => void;
  notify: (text: string) => void;
  onSettingsSaved: (s: AppSettings) => void;
}) {
  const [users, setUsers] = useState<User[]>([]);
  const [err, setErr] = useState("");
  const [msg, setMsg] = useState("");
  const [edit, setEdit] = useState<EditForm | null>(null);
  const [formErr, setFormErr] = useState("");
  const [busy, setBusy] = useState(false);

  const [oldPw, setOldPw] = useState("");
  const [newPw, setNewPw] = useState("");
  const [newPw2, setNewPw2] = useState("");
  const [pwMsg, setPwMsg] = useState("");
  const [pwErr, setPwErr] = useState("");
  const [recoveryCode, setRecoveryCode] = useState("");

  const [info, setInfo] = useState<UpdateInfo | null>(null);
  const [updMsg, setUpdMsg] = useState("");
  const [updErr, setUpdErr] = useState("");
  const [updBusy, setUpdBusy] = useState(false);
  const [installResult, setInstallResult] = useState<UpdateInstallResult | null>(null);

  const [settings, setSettings] = useState<AppSettings>({
    idle_minutes: 15,
    auto_backup_keep: 5,
    auto_backup_hours: 0,
    update_check_on_startup: true,
    update_beta_channel: false,
  });
  const [settingsMsg, setSettingsMsg] = useState("");
  const [settingsErr, setSettingsErr] = useState("");

  const [lan, setLan] = useState<LanInfo | null>(null);
  const [lanErr, setLanErr] = useState("");
  const [lanBusy, setLanBusy] = useState(false);
  const [clients, setClients] = useState<LanClient[]>([]);
  const [clientsErr, setClientsErr] = useState("");

  async function loadSettings() {
    try {
      setSettings(await api.getAppSettings());
      setSettingsErr("");
    } catch (e) {
      setSettingsErr(errMsg(e));
    }
  }

  async function saveSettings() {
    setSettingsMsg("");
    setSettingsErr("");
    try {
      const s = await api.setAppSettings(
        Number(settings.idle_minutes),
        Number(settings.auto_backup_keep),
        Number(settings.auto_backup_hours),
        !!settings.update_check_on_startup,
        !!settings.update_beta_channel
      );
      setSettings(s);
      onSettingsSaved(s);
      setSettingsMsg("App settings saved.");
      notify("App settings saved.");
    } catch (e) {
      setSettingsErr(errMsg(e));
    }
  }

  async function loadLan() {
    try {
      setLan(await api.lanInfo());
      setLanErr("");
    } catch (e) {
      setLanErr(errMsg(e));
    }
  }

  async function loadClients() {
    try {
      setClients(await api.listLanClients());
      setClientsErr("");
    } catch (e) {
      setClientsErr(errMsg(e));
    }
  }

  async function signOutClient(c: LanClient) {
    if (!await confirmDialog(`Sign out ${c.user} on ${c.client}?`)) return;
    setClientsErr("");
    try {
      await api.signOutClient(c.id);
      notify(`${c.user} on ${c.client} was signed out.`);
      await loadClients();
    } catch (e) {
      setClientsErr(errMsg(e));
      await loadClients();
    }
  }

  async function toggleLan(enabled: boolean) {
    setLanBusy(true);
    setLanErr("");
    try {
      const info = await api.setLanShare(enabled);
      setLan(info);
      await loadClients();
      notify(
        enabled
          ? "Sharing the books on the local network is on."
          : "Sharing the books on the local network is off."
      );
    } catch (e) {
      setLanErr(errMsg(e));
    } finally {
      setLanBusy(false);
    }
  }

  async function loadUsers() {
    try {
      const list = await api.listUsers();
      setUsers(list);
      setErr("");
    } catch (e) {
      setErr(errMsg(e));
    }
  }

  async function loadUpdate() {
    try {
      const i = await api.checkUpdates(false);
      setInfo(i);
      setUpdErr("");
    } catch (e) {
      setUpdErr(errMsg(e));
    }
  }

  useEffect(() => {
    void loadUsers();
    void loadUpdate();
    void loadSettings();
    void loadLan();
    void loadClients();
  }, []);

  function startAdd() {
    setEdit({ id: null, name: "", role: "operator", active: true, password: "" });
    setFormErr("");
    setMsg("");
  }

  function startEdit(u: User) {
    setEdit({ id: u.id, name: u.name, role: u.role, active: u.active, password: "" });
    setFormErr("");
    setMsg("");
  }

  async function saveUser() {
    if (!edit || busy) return;
    if (!edit.name.trim()) {
      setFormErr("Enter a user name.");
      return;
    }
    if (!edit.id && edit.password.length < 4) {
      setFormErr("Password must have at least 4 characters.");
      return;
    }
    setBusy(true);
    setFormErr("");
    try {
      if (edit.id == null) {
        await api.createUser({
          name: edit.name.trim(),
          role: edit.role,
          password: edit.password,
          active: edit.active,
        });
        notify(`User '${edit.name.trim()}' added.`);
      } else {
        await api.updateUser(edit.id, {
          name: edit.name.trim(),
          role: edit.role,
          active: edit.active,
          password: edit.password ? edit.password : null,
        });
        notify(`User '${edit.name.trim()}' saved.`);
      }
      setEdit(null);
      await loadUsers();
    } catch (e) {
      setFormErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function removeUser(u: User) {
    if (busy) return;
    if (!await confirmDialog(`Delete user '${u.name}'? This cannot be undone.`)) return;
    setBusy(true);
    setMsg("");
    try {
      await api.deleteUser(u.id);
      notify(`User '${u.name}' deleted.`);
      await loadUsers();
    } catch (e) {
      setErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  async function savePassword() {
    setPwMsg("");
    setPwErr("");
    if (!oldPw || !newPw) {
      setPwErr("Enter the current password and the new password.");
      return;
    }
    if (newPw !== newPw2) {
      setPwErr("The two new passwords do not match.");
      return;
    }
    try {
      await api.changePassword(oldPw, newPw);
      setOldPw("");
      setNewPw("");
      setNewPw2("");
      setPwMsg("Your password is changed.");
      notify("Password changed.");
    } catch (e) {
      setPwErr(errMsg(e));
    }
  }

  async function makeRecoveryCode() {
    setPwMsg("");
    setPwErr("");
    setRecoveryCode("");
    try {
      const code = await api.createRecoveryCode(currentUser.id);
      setRecoveryCode(code);
      setPwMsg("Recovery code made. Write it down now. It is shown only one time.");
      notify("Recovery code made.");
    } catch (e) {
      setPwErr(errMsg(e));
    }
  }

  async function checkNow() {
    if (updBusy) return;
    setUpdMsg("");
    setUpdErr("");
    setUpdBusy(true);
    try {
      const i = await api.checkUpdates(true);
      setInfo(i);
      setInstallResult(null);
    } catch (e) {
      setUpdErr(errMsg(e));
    } finally {
      setUpdBusy(false);
    }
  }

  async function openPage() {
    setUpdMsg("");
    setUpdErr("");
    try {
      await api.openUpdatePage();
      setUpdMsg("The release page is open in your web browser.");
    } catch (e) {
      setUpdErr(errMsg(e));
    }
  }

  async function installNow() {
    if (!info || updBusy) return;
    if (
      !await confirmDialog(
        `Download and install ZledgerCraft ${info.latest_version} from GitHub Releases? The file is checked with its SHA-256 checksum.`
      )
    ) {
      return;
    }
    setUpdMsg("");
    setUpdErr("");
    setUpdBusy(true);
    try {
      const result = await api.installUpdate();
      setInstallResult(result);
      setUpdMsg(result.message);
      notify(result.message);
    } catch (e) {
      setUpdErr(errMsg(e));
    } finally {
      setUpdBusy(false);
    }
  }

  async function rollbackNow() {
    if (updBusy) return;
    if (
      !await confirmDialog(
        "Put the previous ZledgerCraft version back? The app will restart to use it."
      )
    ) {
      return;
    }
    setUpdMsg("");
    setUpdErr("");
    setUpdBusy(true);
    try {
      const result = await api.rollbackUpdate();
      setInstallResult(result);
      setUpdMsg(result.message);
      notify(result.message);
    } catch (e) {
      setUpdErr(errMsg(e));
    } finally {
      setUpdBusy(false);
    }
  }

  async function restartNow() {
    setUpdErr("");
    try {
      await api.restartApp();
    } catch (e) {
      setUpdErr(errMsg(e));
    }
  }

  useGlobalKeys(
    (e) => {
      if (e.key === "Escape") {
        if (edit) {
          e.preventDefault();
          if (!busy) setEdit(null);
          return;
        }
        if (!isTyping(e)) {
          e.preventDefault();
          onBack();
        }
      }
    },
    [edit, busy]
  );

  return (
    <Screen
      title="Users & Settings"
      hints={[
        { key: "Esc", label: "Back" },
        { key: "Ctrl+S", label: "Save" },
        { key: "", label: "Use the row buttons to edit or delete" },
      ]}
    >
      <div className="panel" style={{ marginBottom: 16 }}>
        <h3>Users</h3>
        <div className="row" style={{ marginBottom: 10 }}>
          <button className="primary" onClick={startAdd} disabled={busy}>
            Add User
          </button>
          <button onClick={() => void loadUsers()} disabled={busy}>
            Refresh
          </button>
        </div>
        {err && <div className="formerror">{err}</div>}
        {msg && <div className="state-msg">{msg}</div>}
        {edit && (
          <div
            className="form"
            style={{ marginBottom: 14 }}
            onKeyDown={(e) => {
              if (e.ctrlKey && (e.key === "s" || e.key === "a")) {
                e.preventDefault();
                void saveUser();
              }
            }}
          >
            <div className="field">
              <label>User Name *</label>
              <input
                type="text"
                autoFocus
                value={edit.name}
                onChange={(e) => setEdit({ ...edit, name: e.target.value })}
                placeholder="e.g. Ravi"
              />
            </div>
            <div className="field">
              <label>Role</label>
              <select
                value={edit.role}
                onChange={(e) => setEdit({ ...edit, role: e.target.value as UserRole })}
              >
                <option value="owner">Owner</option>
                <option value="operator">Operator</option>
                <option value="viewer">Viewer</option>
              </select>
              <span className="plain">
                {edit.role === "owner"
                  ? "Does everything."
                  : edit.role === "operator"
                    ? "Enters masters and vouchers, sees reports."
                    : "Reads reports and lists only."}
              </span>
            </div>
            <div className="field">
              <label>{edit.id == null ? "Password *" : "New Password"}</label>
              <input
                type="password"
                value={edit.password}
                onChange={(e) => setEdit({ ...edit, password: e.target.value })}
                placeholder={
                  edit.id == null ? "At least 4 characters" : "Leave empty to keep the password"
                }
                autoComplete="new-password"
              />
            </div>
            <div className="field">
              <label>Active</label>
              <input
                type="checkbox"
                checked={edit.active}
                onChange={(e) => setEdit({ ...edit, active: e.target.checked })}
              />
              <span className="plain">Switched-off users cannot sign in.</span>
            </div>
            {formErr && <div className="formerror">{formErr}</div>}
            <div className="row">
              <button className="primary" onClick={() => void saveUser()} disabled={busy}>
                {edit.id == null ? "Add User" : "Save User"}
              </button>
              <button onClick={() => setEdit(null)} disabled={busy}>
                Cancel (Esc)
              </button>
            </div>
          </div>
        )}
        <div className="table-wrap">
          <table className="grid">
            <thead>
              <tr>
                <th>User Name</th>
                <th>Role</th>
                <th>Status</th>
                <th>Created</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {users.map((u) => (
                <tr key={u.id}>
                  <td>
                    {u.name}
                    {u.id === currentUser.id ? " (you)" : ""}
                  </td>
                  <td>{roleLabel(u.role)}</td>
                  <td>{u.active ? "Active" : "Switched off"}</td>
                  <td>{formatDate(u.created_at.slice(0, 10))}</td>
                  <td style={{ textAlign: "right", whiteSpace: "nowrap" }}>
                    <button className="small" onClick={() => startEdit(u)} disabled={busy}>
                      Edit
                    </button>{" "}
                    {u.id !== currentUser.id && (
                      <button
                        className="small danger"
                        onClick={() => void removeUser(u)}
                        disabled={busy}
                      >
                        Delete
                      </button>
                    )}
                  </td>
                </tr>
              ))}
              {users.length === 0 && (
                <tr>
                  <td colSpan={5} className="plain">
                    No users found.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
        <div className="state-msg">
          The last owner cannot be deleted, switched off or changed to another role. You cannot
          delete your own account.
        </div>
      </div>

      <div className="panel" style={{ marginBottom: 16 }}>
        <h3>App Settings</h3>
        <div className="form" style={{ boxShadow: "none", padding: 0, border: 0, maxWidth: 640 }}>
          <div className="field">
            <label>Idle Lock (minutes)</label>
            <input
              type="number"
              min={5}
              max={120}
              value={settings.idle_minutes}
              onChange={(e) => setSettings({ ...settings, idle_minutes: Number(e.target.value) })}
              style={{ maxWidth: 100 }}
            />
            <span className="plain">Lock the screen after 5 to 120 minutes with no activity.</span>
          </div>
          <div className="field">
            <label>Auto-Backup Copies Kept</label>
            <input
              type="number"
              min={1}
              max={20}
              value={settings.auto_backup_keep}
              onChange={(e) =>
                setSettings({ ...settings, auto_backup_keep: Number(e.target.value) })
              }
              style={{ maxWidth: 100 }}
            />
            <span className="plain">Backups written on exit; keep 1 to 20.</span>
          </div>
          <div className="field">
            <label>Scheduled Backup (hours)</label>
            <input
              type="number"
              min={0}
              max={24}
              value={settings.auto_backup_hours}
              onChange={(e) =>
                setSettings({ ...settings, auto_backup_hours: Number(e.target.value) })
              }
              style={{ maxWidth: 100 }}
            />
            <span className="plain">
              Write an auto backup every 1 to 24 hours while the app is open. 0 is off (backup on
              exit only).
            </span>
          </div>
          <div className="field">
            <label>Check for updates at start</label>
            <input
              type="checkbox"
              checked={!!settings.update_check_on_startup}
              onChange={(e) =>
                setSettings({ ...settings, update_check_on_startup: e.target.checked })
              }
            />
            <span className="plain">
              After sign-in, read the latest GitHub release of ZledgerCraft. An update notice shows
              at the top of the screen. No personal data is sent.
            </span>
          </div>
          <div className="field">
            <label>Include beta (pre-release) updates</label>
            <input
              type="checkbox"
              checked={!!settings.update_beta_channel}
              onChange={(e) =>
                setSettings({ ...settings, update_beta_channel: e.target.checked })
              }
            />
            <span className="plain">
              Offer pre-release builds from GitHub Releases too. Turn this on only if you want to
              test new builds early.
            </span>
          </div>
          {settingsErr && <div className="formerror">{settingsErr}</div>}
          {settingsMsg && (
            <div className="state-msg" style={{ marginTop: 0 }}>
              {settingsMsg}
            </div>
          )}
          <div className="row">
            <button className="primary" onClick={() => void saveSettings()}>
              Save Settings
            </button>
            <button onClick={() => void loadSettings()}>Reset</button>
          </div>
        </div>
      </div>

      <div className="panel" style={{ marginBottom: 16 }}>
        <h3>Local Network (LAN) Sharing</h3>
        <div className="form" style={{ boxShadow: "none", padding: 0, border: 0, maxWidth: 640 }}>
          <div className="field">
            <label>Share books on the local network</label>
            <input
              type="checkbox"
              checked={!!lan?.enabled}
              disabled={lanBusy}
              onChange={(e) => void toggleLan(e.target.checked)}
            />
            <span className="plain">
              Other computers in the same local network can open the address below in a web browser
              and sign in with their own user. Keep this computer and the app open.
            </span>
          </div>
          {lan?.enabled && (
            <div className="state-msg" style={{ marginTop: 0 }}>
              {lan.urls.length > 0 ? (
                <>
                  Open this address in a browser on the other computer: <b>{lan.urls[0]}</b>
                </>
              ) : (
                <>
                  Sharing is on. Find this computer's local network address and add port {lan.port}.
                </>
              )}
            </div>
          )}
          {lanErr && <div className="formerror">{lanErr}</div>}
          {lan?.enabled && (
            <div style={{ marginTop: 12 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 6 }}>
                <b>Signed-in clients</b>
                <button type="button" onClick={() => void loadClients()}>
                  Refresh
                </button>
              </div>
              <table className="grid">
                <thead>
                  <tr>
                    <th>User</th>
                    <th>Role</th>
                    <th>Client</th>
                    <th>Last active</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  {clients.length === 0 && (
                    <tr>
                      <td colSpan={5}>No clients are signed in.</td>
                    </tr>
                  )}
                  {clients.map((c) => (
                    <tr key={c.id}>
                      <td>
                        {c.user}
                        {c.current ? " (this screen)" : ""}
                      </td>
                      <td>{roleLabel(c.role)}</td>
                      <td>{c.client}</td>
                      <td>{c.last_active_secs < 5 ? "just now" : `${c.last_active_secs}s ago`}</td>
                      <td>
                        {!c.current && (
                          <button type="button" onClick={() => void signOutClient(c)}>
                            Sign out
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              {clientsErr && <div className="formerror">{clientsErr}</div>}
            </div>
          )}
          <span className="plain">
            Use only a trusted local network. The connection is not encrypted.
          </span>
        </div>
      </div>

      <div className="panels">
        <div className="panel" style={{ flex: 1, minWidth: 320 }}>
          <h3>Change My Password</h3>
          <div className="form" style={{ boxShadow: "none", padding: 0, border: 0 }}>
            <div className="field">
              <label>Current Password</label>
              <input
                type="password"
                value={oldPw}
                onChange={(e) => setOldPw(e.target.value)}
                autoComplete="current-password"
              />
            </div>
            <div className="field">
              <label>New Password</label>
              <input
                type="password"
                value={newPw}
                onChange={(e) => setNewPw(e.target.value)}
                placeholder="At least 4 characters"
                autoComplete="new-password"
              />
            </div>
            <div className="field">
              <label>Repeat New Password</label>
              <input
                type="password"
                value={newPw2}
                onChange={(e) => setNewPw2(e.target.value)}
                autoComplete="new-password"
              />
            </div>
            {pwErr && <div className="formerror">{pwErr}</div>}
            {pwMsg && <div className="state-msg" style={{ marginTop: 0 }}>{pwMsg}</div>}
            <div className="row">
              <button onClick={() => void savePassword()}>Change Password</button>
              <button onClick={() => void makeRecoveryCode()}>Create Recovery Code</button>
            </div>
            {recoveryCode && (
              <div className="state-msg" style={{ marginTop: 0 }}>
                Recovery code: <strong>{recoveryCode}</strong>. Write it down now. It is shown
                only one time. Use it with Forgot Password? on the sign-in screen to set a new
                password if you forget yours.
              </div>
            )}
          </div>
        </div>

        <div className="panel" style={{ flex: 1, minWidth: 320 }}>
          <h3>Check for Updates</h3>
          <div className="kv">
            <span>Current version</span>
            <span>{info ? info.current_version : "..."}</span>
          </div>
          {info && info.latest_version && (
            <div className="kv">
              <span>Latest release on GitHub</span>
              <span>{info.latest_version}</span>
            </div>
          )}
          {info && (
            <div className="state-msg">
              {info.message}
            </div>
          )}
          {info?.update_available && info.asset_name && (
            <div className="plain" style={{ marginTop: 6 }}>
              File: {info.asset_name}
              {info.asset_size > 0
                ? ` (${(info.asset_size / (1024 * 1024)).toFixed(1)} MB)`
                : ""}
            </div>
          )}
          {updErr && <div className="formerror">{updErr}</div>}
          {updMsg && <div className="state-msg" style={{ marginTop: 0 }}>{updMsg}</div>}
          {installResult && installResult.sha256 && (
            <div className="state-msg" style={{ marginTop: 0 }}>
              SHA-256 checked:{" "}
              <span style={{ wordBreak: "break-all", fontFamily: "monospace", fontSize: 11 }}>
                {installResult.sha256}
              </span>
            </div>
          )}
          <div className="row" style={{ marginTop: 10 }}>
            <button onClick={() => void checkNow()} disabled={updBusy}>
              {updBusy ? "Checking..." : "Check for Updates"}
            </button>
            <button
              className="primary"
              onClick={() => void installNow()}
              disabled={!info?.update_available || !info?.asset_name || updBusy}
            >
              {updBusy ? "Downloading..." : "Download and Install Update"}
            </button>
            <button
              onClick={() => void openPage()}
              disabled={!info?.update_available && !info?.release_url}
            >
              Open Release Page
            </button>
            {info?.rollback_available && (
              <button onClick={() => void rollbackNow()} disabled={updBusy}>
                Roll Back to Previous Version
              </button>
            )}
            {installResult?.needs_restart && (
              <button className="primary" onClick={() => void restartNow()}>
                Restart Now
              </button>
            )}
          </div>
          <div className="state-msg">
            Check for Updates reads the latest release of ZledgerCraft on GitHub
            (github.com/minatolun-dotcom/ZledgerCraft). An update is downloaded from GitHub Releases
            and checked with its SHA-256 checksum before it is installed. Needs an internet
            connection.
          </div>
        </div>
      </div>
    </Screen>
  );
}
