import { useState } from "react";
import { api, errMsg, type SessionUser } from "../api";
import { Screen, isTyping, useGlobalKeys } from "../components";

/**
 * First-run owner setup and the sign-in screen.
 * No tab row: the user is not signed in yet.
 */
export default function Auth({
  mode,
  notice,
  onDone,
}: {
  mode: "setup" | "login";
  notice?: string;
  onDone: (user: SessionUser) => void;
}) {
  const [name, setName] = useState(() => {
    try {
      return localStorage.getItem("zc_last_user") ?? "";
    } catch {
      return "";
    }
  });
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);
  const [recovering, setRecovering] = useState(false);
  const [recCode, setRecCode] = useState("");
  const [recNew, setRecNew] = useState("");
  const [recNew2, setRecNew2] = useState("");
  const [okMsg, setOkMsg] = useState("");

  const isSetup = mode === "setup";

  async function submit() {
    if (busy) return;
    setErr("");
    if (!name.trim()) {
      setErr("Enter a user name.");
      return;
    }
    if (recovering) {
      if (!recCode.trim()) {
        setErr("Enter the recovery code.");
        return;
      }
      if (!recNew) {
        setErr("Enter a new password.");
        return;
      }
      if (recNew !== recNew2) {
        setErr("The two new passwords do not match.");
        return;
      }
      setBusy(true);
      try {
        await api.recoverPassword(name.trim(), recCode.trim(), recNew);
        setRecovering(false);
        setRecCode("");
        setRecNew("");
        setRecNew2("");
        setPassword("");
        setConfirm("");
        setOkMsg("Password changed. Sign in with the new password.");
      } catch (e) {
        setErr(errMsg(e));
      } finally {
        setBusy(false);
      }
      return;
    }
    if (!password) {
      setErr("Enter a password.");
      return;
    }
    if (isSetup && confirm !== password) {
      setErr("The two passwords do not match.");
      return;
    }
    setBusy(true);
    try {
      const user = isSetup
        ? await api.setupOwner({ name: name.trim(), password })
        : await api.login({ name: name.trim(), password });
      // Remember the user name only. The password is never saved.
      try {
        localStorage.setItem("zc_last_user", user.name);
      } catch {
        // Storage may be off; the sign-in still works.
      }
      onDone(user);
    } catch (e) {
      setErr(errMsg(e));
    } finally {
      setBusy(false);
    }
  }

  useGlobalKeys(
    (e) => {
      if (e.ctrlKey && (e.key === "s" || e.key === "a")) {
        if (isTyping(e)) {
          e.preventDefault();
          void submit();
        }
      }
    },
    [name, password, confirm, busy, isSetup, recovering, recCode, recNew, recNew2]
  );

  const title = isSetup ? "Create Owner Account" : recovering ? "Reset Password" : "Sign In";
  const submitLabel = isSetup
    ? "Create Owner Account"
    : recovering
      ? "Reset Password"
      : "Sign In";

  return (
    <Screen
      title={title}
      hints={[
        { key: "Ctrl+S", label: submitLabel },
        { key: "Enter", label: submitLabel },
      ]}
    >
      <div
        className="form auth-form"
        onKeyDown={(e) => {
          if (e.ctrlKey && (e.key === "s" || e.key === "a")) {
            e.preventDefault();
            void submit();
          } else if (e.key === "Enter") {
            e.preventDefault();
            void submit();
          }
        }}
      >
        <div className="state-msg" style={{ marginTop: 0 }}>
          {isSetup
            ? "This is the first run on this computer. Create the owner account. The owner can add more users later."
            : recovering
              ? "Enter your user name, the recovery code from Users and Settings, and a new password. The code works one time."
              : okMsg
                ? okMsg
                : notice
                  ? notice
                  : "Enter your user name and password to open the books."}
        </div>
        <div className="field">
          <label>User Name *</label>
          <input
            type="text"
            autoFocus
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={isSetup ? "e.g. Asha" : "Your user name"}
            autoComplete="username"
          />
        </div>
        {recovering && (
          <>
            <div className="field">
              <label>Recovery Code *</label>
              <input
                type="text"
                value={recCode}
                onChange={(e) => setRecCode(e.target.value)}
                placeholder="XXXX-XXXX-XXXX-XXXX"
                autoComplete="off"
              />
            </div>
            <div className="field">
              <label>New Password *</label>
              <input
                type="password"
                value={recNew}
                onChange={(e) => setRecNew(e.target.value)}
                placeholder="At least 8 characters"
                autoComplete="new-password"
              />
            </div>
            <div className="field">
              <label>Repeat New Password *</label>
              <input
                type="password"
                value={recNew2}
                onChange={(e) => setRecNew2(e.target.value)}
                placeholder="Type the new password again"
                autoComplete="new-password"
              />
            </div>
          </>
        )}
        {!recovering && (
          <>
            <div className="field">
              <label>Password *</label>
              <input
                type="password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder={isSetup ? "At least 4 characters" : "Your password"}
                autoComplete={isSetup ? "new-password" : "current-password"}
              />
            </div>
            {isSetup && (
              <div className="field">
                <label>Repeat Password *</label>
                <input
                  type="password"
                  value={confirm}
                  onChange={(e) => setConfirm(e.target.value)}
                  placeholder="Type the password again"
                  autoComplete="new-password"
                />
              </div>
            )}
          </>
        )}
        {err && <div className="formerror">{err}</div>}
        <div className="row form-actions">
          <button className="primary" onClick={() => void submit()} disabled={busy}>
            {busy ? "Please wait..." : submitLabel}
          </button>
          {!isSetup && !recovering && (
            <button
              type="button"
              onClick={() => {
                setRecovering(true);
                setErr("");
                setOkMsg("");
                setPassword("");
              }}
            >
              Forgot Password?
            </button>
          )}
          {recovering && (
            <button
              type="button"
              onClick={() => {
                setRecovering(false);
                setErr("");
                setRecCode("");
                setRecNew("");
                setRecNew2("");
              }}
            >
              Back to Sign In
            </button>
          )}
        </div>
        {isSetup && (
          <div className="state-msg" style={{ marginTop: 0 }}>
            Roles: Owner does everything. Operator enters masters and vouchers and sees reports.
            Viewer only reads reports and lists.
          </div>
        )}
        {!isSetup && !recovering && (
          <div className="state-msg" style={{ marginTop: 0 }}>
            Forgot your password? Make a recovery code in Users and Settings first. Then use
            Forgot Password? here.
          </div>
        )}
      </div>
    </Screen>
  );
}
