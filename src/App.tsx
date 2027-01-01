import { useEffect, useState } from "react";
import {
  api,
  errMsg,
  type AppSettings,
  type Company,
  type SessionUser,
  type VoucherType,
} from "./api";
import { BrandHeader, Loading, type NavSection } from "./components";
import { ConfirmHost, confirmDialog } from "./confirm";
import Auth from "./screens/Auth";
import CompanySelect from "./screens/CompanySelect";
import Gateway from "./screens/Gateway";
import Masters from "./screens/Masters";
import Vouchers from "./screens/Vouchers";
import Reports from "./screens/Reports";
import Payroll from "./screens/Payroll";
import Users from "./screens/Users";

type View = "companies" | "users" | NavSection;

type BannerAction = { label: string; run: () => void | Promise<void> };
type BannerState = {
  kind: "info" | "error";
  text: string;
  sticky?: boolean;
  actions?: BannerAction[];
};

const DEFAULT_IDLE_MINUTES = 15;

function BannerView({ banner, onClose }: { banner: BannerState; onClose: () => void }) {
  return (
    <div
      className={"banner " + banner.kind}
      role={banner.kind === "error" ? "alert" : "status"}
      aria-live="polite"
      onClick={onClose}
    >
      <span>{banner.text}</span>
      {banner.actions?.map((a) => (
        <button
          key={a.label}
          className="banner-action"
          onClick={(e) => {
            e.stopPropagation();
            void a.run();
          }}
        >
          {a.label}
        </button>
      ))}
      <span className="banner-x" aria-hidden="true">×</span>
    </div>
  );
}

export default function App() {
  const [booting, setBooting] = useState(true);
  const [needsSetup, setNeedsSetup] = useState(false);
  const [session, setSession] = useState<SessionUser | null>(null);
  const [idleMinutes, setIdleMinutes] = useState(DEFAULT_IDLE_MINUTES);
  const [checkUpdatesOnStartup, setCheckUpdatesOnStartup] = useState(true);
  const [authNotice, setAuthNotice] = useState("");
  const [companies, setCompanies] = useState<Company[]>([]);
  const [company, setCompany] = useState<Company | null>(null);
  const [view, setView] = useState<View>("companies");
  const [banner, setBanner] = useState<BannerState | null>(null);
  const [vtype, setVtype] = useState<VoucherType | null>(null);
  const [vkey, setVkey] = useState(0);

  const notify = (text: string) => setBanner({ kind: "info", text });
  const fail = (text: string) => setBanner({ kind: "error", text });

  async function reloadCompanies() {
    try {
      setCompanies(await api.listCompanies());
    } catch (e) {
      fail(errMsg(e));
    }
  }

  useEffect(() => {
    (async () => {
      try {
        const status = await api.authStatus();
        setNeedsSetup(status.needs_setup);
        if (status.idle_minutes) setIdleMinutes(status.idle_minutes);
        if (status.session) {
          setSession(status.session);
          await reloadCompanies();
        }
      } catch (e) {
        fail(errMsg(e));
      } finally {
        setBooting(false);
      }
    })();
  }, []);

  useEffect(() => {
    if (!banner || banner.sticky) return;
    const t = setTimeout(() => setBanner(null), 8000);
    return () => clearTimeout(t);
  }, [banner]);

  async function lock(notice = "") {
    try {
      await api.logout();
    } catch {
      // The session is cleared on screen even if the call fails.
    }
    setSession(null);
    setCompany(null);
    setView("companies");
    setVtype(null);
    setBanner(null);
    setCompanies([]);
    setAuthNotice(notice);
  }

  // Lock the screen after the saved number of idle minutes.
  useEffect(() => {
    if (!session) return;
    const limitMs = Math.max(1, idleMinutes) * 60 * 1000;
    const notice = `The screen was locked after ${idleMinutes} minutes of no activity. Sign in again.`;
    let last = Date.now();
    const bump = () => {
      last = Date.now();
    };
    const events = ["mousedown", "mousemove", "keydown", "scroll", "touchstart"];
    events.forEach((ev) => window.addEventListener(ev, bump, true));
    const timer = window.setInterval(() => {
      if (Date.now() - last >= limitMs) {
        void lock(notice);
      }
    }, 15000);
    return () => {
      events.forEach((ev) => window.removeEventListener(ev, bump, true));
      window.clearInterval(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [session, idleMinutes]);

  // Read GitHub Releases after sign-in when the startup check is on.
  useEffect(() => {
    if (!session || !checkUpdatesOnStartup) return;
    let cancelled = false;
    (async () => {
      try {
        const info = await api.checkUpdates(true);
        if (!cancelled && info.update_available) {
          const version = info.latest_version;
          setBanner({
            kind: "info",
            sticky: true,
            text: `Update available: ZledgerCraft ${version}.`,
            actions: [
              { label: "Download and Install", run: () => void installFromNotice(version) },
            ],
          });
        }
      } catch {
        // A failed startup check stays quiet. The panel shows errors when asked.
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [session, checkUpdatesOnStartup]);

  // Write a scheduled backup when the saved number of hours has passed.
  useEffect(() => {
    if (!session) return;
    const tick = () => {
      void api.scheduledBackup().catch(() => {});
    };
    tick();
    const timer = window.setInterval(tick, 60000);
    return () => window.clearInterval(timer);
  }, [session]);

  // Ctrl+L locks the screen from any signed-in screen.
  useEffect(() => {
    if (!session) return;
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "l") {
        e.preventDefault();
        void lock("Screen locked. Sign in again.");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [session]);

  async function installFromNotice(version: string) {
    const ok = await confirmDialog(
      `Download and install ZledgerCraft ${version} from GitHub Releases? The file is checked with its SHA-256 checksum.`
    );
    if (!ok) return;
    setBanner({ kind: "info", sticky: true, text: `Downloading ZledgerCraft ${version}...` });
    try {
      const res = await api.installUpdate();
      if (res.needs_restart) {
        setBanner({
          kind: "info",
          sticky: true,
          text: res.message,
          actions: [
            {
              label: "Restart Now",
              run: () => {
                void api.restartApp().catch((e) => fail(errMsg(e)));
              },
            },
          ],
        });
      } else {
        setBanner({ kind: "info", text: res.message });
      }
    } catch (e) {
      fail(errMsg(e));
    }
  }

  async function onAuthed(user: SessionUser) {
    // Load the company list first so Company Select opens in list mode.
    await reloadCompanies();
    try {
      const s = await api.getAppSettings();
      if (s.idle_minutes) setIdleMinutes(s.idle_minutes);
      setCheckUpdatesOnStartup(!!s.update_check_on_startup);
    } catch {
      // Keep the current idle value if the setting cannot be read.
    }
    setSession(user);
    setNeedsSetup(false);
    setAuthNotice("");
    setCompany(null);
    setVtype(null);
    setView("companies");
    setBanner(null);
  }

  const openCompany = (c: Company) => {
    setCompany(c);
    setBanner(null);
    setVtype(null);
    setView("gateway");
  };

  const switchCompany = async (keepBanner = false) => {
    setCompany(null);
    if (!keepBanner) setBanner(null);
    setView("companies");
    await reloadCompanies();
  };

  const openVouchers = (t: VoucherType | null) => {
    setVtype(t);
    setVkey((k) => k + 1);
    setBanner(null);
    setView("vouchers");
  };

  const goSection = (section: NavSection) => {
    if (section === "vouchers") {
      openVouchers(null);
      return;
    }
    setBanner(null);
    setView(section);
  };

  if (booting) {
    return (
      <div className="app">
        <BrandHeader company={null} />
        <div className="content">
          <Loading text="Loading ZledgerCraft..." />
        </div>
      </div>
    );
  }

  if (!session) {
    return (
      <div className="app">
        <BrandHeader company={null} />
        {banner && <BannerView banner={banner} onClose={() => setBanner(null)} />}
        <Auth
          mode={needsSetup ? "setup" : "login"}
          notice={authNotice}
          onDone={(u) => void onAuthed(u)}
        />
      </div>
    );
  }

  const section: NavSection | null =
    view === "companies" ? null : view === "users" ? "gateway" : view;

  return (
    <div className="app">
      <BrandHeader
        company={company}
        section={section}
        onNavigate={goSection}
        onSwitch={() => void switchCompany()}
        user={session}
        onLock={() => void lock()}
      />
      {banner && <BannerView banner={banner} onClose={() => setBanner(null)} />}
      {view === "companies" && (
        <CompanySelect
          companies={companies}
          onOpen={openCompany}
          onReload={reloadCompanies}
          notify={notify}
          fail={fail}
        />
      )}
      {view === "users" && (
        <Users
          currentUser={session}
          onBack={() => setView("gateway")}
          notify={notify}
          onSettingsSaved={(s: AppSettings) => {
            setIdleMinutes(s.idle_minutes);
            setCheckUpdatesOnStartup(!!s.update_check_on_startup);
          }}
        />
      )}
      {view === "gateway" && company && (
        <Gateway
          company={company}
          user={session}
          onMasters={() => setView("masters")}
          onVouchers={openVouchers}
          onReports={() => setView("reports")}
          onPayroll={() => setView("payroll")}
          onUsers={() => setView("users")}
          onSwitch={switchCompany}
          notify={notify}
          fail={fail}
          onCompanyUpdated={(c) => setCompany(c)}
        />
      )}
      {view === "masters" && company && (
        <Masters
          company={company}
          onBack={() => setView("gateway")}
          notify={notify}
          fail={fail}
          onCompanyUpdated={(c) => setCompany(c)}
        />
      )}
      {view === "vouchers" && company && (
        <Vouchers
          key={`${vtype ?? "menu"}:${vkey}`}
          company={company}
          initialType={vtype}
          onBack={() => {
            setVtype(null);
            setView("gateway");
          }}
          notify={notify}
          fail={fail}
        />
      )}
      {view === "reports" && company && (
        <Reports company={company} onBack={() => setView("gateway")} notify={notify} fail={fail} />
      )}
      {view === "payroll" && company && (
        <Payroll company={company} onBack={() => setView("gateway")} notify={notify} fail={fail} />
      )}
      <ConfirmHost />
    </div>
  );
}
