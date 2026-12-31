import { useEffect, useRef, useState } from "react";

// In-app confirm box. Screens call `await confirmDialog("...")` instead of
// `window.confirm("...")`, so the app shows its own Bazaar Bold dialog and not
// the webview box titled "JavaScript - tauri://localhost".

type ConfirmRequest = {
  id: number;
  message: string;
  resolve: (ok: boolean) => void;
};

let pushRequest: ((req: ConfirmRequest) => void) | null = null;
let nextId = 1;

export function confirmDialog(message: string): Promise<boolean> {
  return new Promise((resolve) => {
    if (!pushRequest) {
      // No host mounted: use the webview box as a fallback.
      resolve(window.confirm(message));
      return;
    }
    pushRequest({ id: nextId++, message, resolve });
  });
}

export function ConfirmHost() {
  const [queue, setQueue] = useState<ConfirmRequest[]>([]);
  const okRef = useRef<HTMLButtonElement | null>(null);
  const modalRef = useRef<HTMLDivElement | null>(null);
  const current = queue[0] ?? null;

  useEffect(() => {
    pushRequest = (req) => setQueue((q) => [...q, req]);
    return () => {
      pushRequest = null;
    };
  }, []);

  useEffect(() => {
    if (!current) return;
    const prev = document.activeElement as HTMLElement | null;
    okRef.current?.focus();
    return () => {
      if (prev && document.contains(prev)) prev.focus();
    };
  }, [current?.id]);

  function answer(ok: boolean) {
    if (!current) return;
    current.resolve(ok);
    setQueue((q) => q.slice(1));
  }

  // Capture phase: stop keys from reaching the form or global shortcuts behind the dialog.
  useEffect(() => {
    if (!current) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        answer(false);
      } else if (e.key === "Enter") {
        e.preventDefault();
        e.stopPropagation();
        const el = document.activeElement as HTMLElement | null;
        if (el?.dataset?.confirmAction === "cancel") answer(false);
        else answer(true);
      } else if (e.key === "Tab") {
        const list = Array.from(
          modalRef.current?.querySelectorAll<HTMLElement>("button:not(:disabled)") ?? []
        );
        if (list.length === 0) return;
        const first = list[0];
        const last = list[list.length - 1];
        const active = document.activeElement as HTMLElement | null;
        const inside = modalRef.current?.contains(active) ?? false;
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
    return () => window.removeEventListener("keydown", onKey, true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [current?.id]);

  if (!current) return null;
  return (
    <div className="modal-back" role="presentation" onClick={() => answer(false)}>
      <div
        ref={modalRef}
        className="modal"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="confirm-title"
        style={{ width: 580, maxWidth: "92vw" }}
        onClick={(e) => e.stopPropagation()}
      >
        <h3 id="confirm-title">Please Confirm</h3>
        <div className="confirm-text">{current.message}</div>
        <div className="row confirm-actions">
          <button type="button" data-confirm-action="cancel" onClick={() => answer(false)}>
            Cancel (Esc)
          </button>
          <button
            type="button"
            className="primary"
            data-confirm-action="ok"
            ref={okRef}
            onClick={() => answer(true)}
          >
            OK (Enter)
          </button>
        </div>
      </div>
    </div>
  );
}
