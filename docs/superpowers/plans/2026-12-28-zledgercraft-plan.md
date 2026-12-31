# ZledgerCraft v1 plan

1. Scaffold Tauri 2 + React + TS project, icons, configs.
2. Backend: db schema + models + core (companies, masters, vouchers, audit).
3. Backend: reports (FIFO stock, day book, ledger, TB, P&L, BS, stock summary).
4. Backend: Tauri commands + setup + backup.
5. Rust tests for accounting rules and reports (TDD: write tests with core).
6. Frontend: api, format helpers, shared components, Tally theme.
7. Frontend: company select/create, gateway, backup.
8. Frontend: masters (groups, ledgers, stock groups, units, stock items).
9. Frontend: voucher entry (accounting + inventory), day book, edit/delete.
10. Frontend: reports.
11. Build: typecheck, vite build, cargo test, tauri AppImage build.
12. Smoke check: AppImage file + desktop entry + database creation in headless test.
