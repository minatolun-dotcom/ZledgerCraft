# Research: Big Features (foundation notes)

Date: 1 January 2027
Status: research only, no code changes.

This note covers the big features from the 2.23.0 feature discussion: cloud
sync (multi-user over the internet), multi-currency, auto bank feeds, a
mobile app, a macOS package and a Microsoft Store package.

## Summary

| Feature | Main blocker | Recommended path |
| --- | --- | --- |
| Multi-user over the internet | Server, sync conflicts, running cost | First offer "host the app in one place and reach it over a private VPN"; test Turso or PowerSync for real sync; do not build a custom sync engine |
| Cloud sync (multi-device) | Conflict rules for accounting data | Prototype with PowerSync or Turso Sync on a copy of the database; decide after a spike |
| Multi-currency | Large change to voucher, reports and GST rules | Separate design phase; base currency plus foreign amount and rate |
| Auto bank feeds | Only regulated entities can join the RBI Account Aggregator network | Keep file import; partner with a regulated FIU later |
| Mobile app | Data lives on one PC until sync exists | Wait for sync; Tauri 2 supports mobile |
| macOS package | Needs macOS to build and an Apple account to sign | Build unsigned DMG on a GitHub macOS runner first |
| Microsoft Store | Tauri does not make MSIX; Store submission is manual | Optional: wrap the built app in MSIX with `winapp` or `makeappx` |

## 1. Cloud sync / multi-user over the internet

### What the app has today
- One SQLite database on one host computer.
- LAN sharing: a local HTTP server (port 48120) with a JSON API and a
  browser client that signs in with its own user (2.20.0).
- Audit trail with user names.

### Options

**A. Remote access over a private VPN (smallest code change).**
Keep the LAN sharing server on the office PC. Put that PC and the remote
computers on a private VPN (for example WireGuard or Tailscale) so the
browser client can open `http://<host>:48120` from outside the LAN. No sync
engine, no conflict rules, one source of truth. Limits: the host PC must
stay on, and the connection is plain HTTP inside the VPN tunnel only. The
app should show a clear warning that LAN sharing must never be exposed
directly to the internet.

**B. Sync engine with local SQLite (real offline sync).**
Two products provide SQLite sync with an offline queue:
- **Turso** (embedded replicas and the newer Turso Sync with `push()` /
  `pull()`). Pricing page (checked 1 Jan 2027): Free plan has 5 GB
  storage, 500 million row reads and 10 million row writes a month, 3 GB
  of syncs; the Developer plan is $5.99 a month.
- **PowerSync**: syncs SQLite on the client with a server-side database
  (Postgres, MySQL, MongoDB, SQL Server, Azure DocumentDB). Pricing page
  (checked 1 Jan 2027): Free plan has 2 GB synced a month, 500 MB hosted on
  PowerSync Service and up to 50 peak concurrent clients. Its Tauri support
  is marked alpha in the docs and Windows is marked "untested".

Both need a server-side database and a schema/rule mapping from the current
SQLite tables. Accounting data makes conflicts serious: two users editing
the same voucher or entering stock movements offline must not both "win"
silently. The sync layer needs clear ownership rules (for example, one
writer per company, others read-only) before real offline writes.

**C. Custom sync server.**
Build a small relay server and a change log. Most control, most work and
most risk (auth, encryption, conflict handling, backups, hosting). Not
recommended as a first step.

### Recommendation
1. Ship a "Remote access" guide: VPN plus the existing LAN sharing (no new
   server code, maybe a warning banner in LAN settings).
2. Run a throwaway spike of PowerSync or Turso Sync on a copy of the
   database with one writer and one reader. Measure setup effort and cost.
3. Only after that decide on hosted multi-writer sync.

Sources: docs.turso.tech/sync/usage, docs.turso.tech/features/embedded-replicas/introduction,
turso.tech/pricing.md, powersync.com/pricing, docs.powersync.com/resources/supported-platforms,
docs.powersync.com/architecture/client-architecture.

## 2. Multi-currency

No external service is needed. This is accounting design work:
- Company base currency (INR today) and foreign currency ledgers.
- Store amount in foreign currency, rate and base amount on each line.
- Rate source: manual entry with RBI reference rate as a hint.
- Realised gain/loss on payment and unrealised revaluation at period end.
- Reports in base currency; GST and TDS stay in base currency.
- Rounding rules per currency and print view showing both amounts.

It touches vouchers, ledger masters, reports and the GST summary, so it
needs its own phase with a written rule sheet first. Tally allows this;
ZledgerCraft should keep the first version narrow: foreign receipts and
payments plus revaluation only.

## 3. Auto bank feeds (India)

The Reserve Bank of India Account Aggregator (AA) framework moves bank
statement data with the customer's consent. Key facts from primary sources
(checked 1 Jan 2027):
- The Department of Financial Services states that entities may join as a
  Financial Information Provider (bank, NBFC and others) or a Financial
  Information User (FIU), and that an FIU must be an entity registered with
  and regulated by a financial sector regulator. A small accounting app is
  not a regulated entity, so it cannot be an FIU itself.
- Sahamati (the RBI-recognised self-regulatory body) says only players
  regulated by RBI, SEBI, IRDAI or PFRDA can be FIPs and FIUs.
- Only 17 companies hold an RBI Account Aggregator certificate.
- From November 2026 a standard fee applies per bank account whose data is
  shared (a 7-month statement benchmark is about ₹5.88 to ₹6.55 per
  account, shared between the bank, the AA and Sahamati).

A third-party AA gateway (for example Setu) still needs the caller to be a
follow-up FIU. So auto bank feeds are not a solo-developer feature today.

Recommendation: keep the existing statement import (CSV, Excel, plus
OFX/QIF in Phase 35). Revisit auto feeds only with a regulated partner.

Sources: financialservices.gov.in/account-aggregator-framework,
sahamati.org.in/how-to-join-the-account-aggregator-network-to-share-and-access-financial-data,
sahamati.org.in/faq, docs.setu.co/data/account-aggregator/licenses-and-go-live/licenses,
Business Standard (12 Oct 2026) on the AA rate card.

## 4. Mobile app

Tauri 2 can build Android and iOS apps from the same frontend. The blocker
is data: the books live in one SQLite file on the office PC. A mobile app
without sync would be an empty shell, and sync is option B above. A mobile
app after sync also needs Android Studio/Xcode and a review-free direct
install path (APK) plus an Apple account for iOS. Recommendation: after
sync, not before.

## 5. macOS package

- Tauri builds `.app`/`.dmg` only on macOS; GitHub-hosted `macos-latest`
  runners are free for public repositories.
- Tauri docs: signing requires an Apple Developer account. The paid plan is
  $99 a year; the free plan is for testing and development only and cannot
  notarize, so a downloaded app shows as not verified.
- Recommendation: add an unsigned macOS build job on a macOS runner first
  (glass: users right-click and Open). Buy the Apple Developer account only
  if macOS demand is real. Linux and Windows stay the primary targets.

Sources: tauri.app/distribute/sign/macos/, tauri.app/distribute/macos-application-bundle/.

## 6. Microsoft Store (MSIX)

- The Store re-signs MSIX/AppX packages with a Microsoft certificate for
  free after certification (Microsoft Learn, app package requirements).
- Tauri only builds EXE/MSI installers. Its Store guide covers linking an
  EXE/MSI installer, which must still be signed and handle its own updates.
  For unsigned builds, wrap the built app in an MSIX outside Tauri (for
  example with Microsoft's `winapp` CLI or `makeappx`), submit it in
  Partner Center, and turn off the in-app GitHub updater in the Store build
  because the Store updates the package itself.
- Recommendation: optional later step. It needs a Windows build machine or
  Windows runner, a manifest and a manual first submission.

Sources: learn.microsoft.com/windows/apps/publish/publish-your-app/msix/app-package-requirements,
tauri.app/distribute/microsoft-store,
learn.microsoft.com/windows/apps/publish/faq/get-started-with-the-microsoft-store.

## Next step

No big feature starts until the small and medium phases are finished. After
that, the lowest-risk first step is the VPN remote-access guide, then a sync
spike on a database copy.
