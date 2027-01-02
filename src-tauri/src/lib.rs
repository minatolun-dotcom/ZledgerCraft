mod auth;
mod commands;
mod core;
mod db;
mod lan;
#[rustfmt::skip]
mod lan_dispatch;
mod login_limit;
mod merge;
mod models;
mod payroll;
mod pdf;
mod reports;
mod updater;
mod xlsx;

#[cfg(test)]
mod tests;

use commands::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            db::secure_dir(&dir);
            let backups = dir.join("backups");
            if backups.is_dir() {
                db::secure_dir(&backups);
                if let Ok(entries) = std::fs::read_dir(&backups) {
                    for entry in entries.flatten() {
                        if entry.path().is_file() {
                            db::secure_file(&entry.path());
                        }
                    }
                }
            }
            let conn = db::open(&dir.join("zledgercraft.db")).map_err(|e| e.to_string())?;
            let share = auth::lan_share(&conn).unwrap_or(false);
            app.manage(AppState::new(conn));
            if share {
                // Sharing was left on: start the LAN web server again.
                let state = app.state::<AppState>();
                if let Err(err) = lan::start(state.inner(), app.handle(), lan::LAN_PORT) {
                    if let Ok(mut handle) = state.lan.lock() {
                        handle.error = err;
                    }
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::auth_status,
            commands::setup_owner,
            commands::login,
            commands::logout,
            commands::list_users,
            commands::create_user,
            commands::update_user,
            commands::delete_user,
            commands::change_password,
            commands::create_recovery_code,
            commands::recover_password,
            commands::get_app_settings,
            commands::set_app_settings,
            commands::check_updates,
            commands::install_update,
            commands::rollback_update,
            commands::restart_app,
            commands::open_update_page,
            commands::list_companies,
            commands::create_company,
            commands::delete_company,
            commands::create_demo_company,
            commands::set_lock_date,
            commands::company_overview,
            commands::list_groups,
            commands::create_group,
            commands::delete_group,
            commands::list_ledgers,
            commands::create_ledger,
            commands::update_ledger,
            commands::delete_ledger,
            commands::list_stock_groups,
            commands::create_stock_group,
            commands::delete_stock_group,
            commands::list_units,
            commands::create_unit,
            commands::delete_unit,
            commands::list_stock_items,
            commands::create_stock_item,
            commands::update_stock_item,
            commands::delete_stock_item,
            commands::list_godowns,
            commands::create_godown,
            commands::delete_godown,
            commands::next_voucher_no,
            commands::create_voucher,
            commands::update_voucher,
            commands::delete_voucher,
            commands::get_voucher,
            commands::list_invoice_options,
            commands::return_source,
            commands::open_bills,
            commands::day_book,
            commands::trial_balance,
            commands::profit_and_loss,
            commands::balance_sheet,
            commands::stock_summary,
            commands::batch_summary,
            commands::stock_reorder,
            commands::ledger_report,
            commands::list_audit,
            commands::gst_summary,
            commands::gst_register,
            commands::outstanding,
            commands::post_interest,
            commands::sale_expired_batches,
            commands::voucher_expired_batches,
            commands::purchase_expired_batches,
            commands::inbound_expired_batches,
            commands::return_expired_batches,
            commands::stock_journal_expired_batches,
            commands::manufacturing_expired_batches,
            commands::bank_reconciliation,
            commands::set_bank_reconciled,
            commands::hsn_summary,
            commands::party_statement,
            commands::outstanding_summary,
            commands::list_voucher_prefixes,
            commands::set_voucher_prefix,
            commands::list_import_files,
            commands::preview_import_csv,
            commands::import_csv,
            commands::preview_bank_statement,
            commands::apply_bank_statement,
            commands::export_csv,
            commands::backup_database,
            commands::scheduled_backup,
            commands::backup_database_encrypted,
            commands::restore_encrypted_backup,
            commands::list_backups,
            commands::restore_backup,
            commands::verify_database,
            commands::set_cost_centres_enabled,
            commands::list_cost_categories,
            commands::create_cost_category,
            commands::delete_cost_category,
            commands::list_cost_centres,
            commands::create_cost_centre,
            commands::delete_cost_centre,
            commands::get_bom,
            commands::save_bom,
            commands::list_order_options,
            commands::order_book,
            commands::cost_centre_summary,
            commands::cost_centre_allocation,
            commands::list_financial_years,
            commands::close_financial_year,
            commands::gstr1_working_file,
            commands::export_gstr1_json,
            commands::gstr3b_summary,
            commands::einvoice_file,
            commands::exception_report,
            commands::health_check,
            commands::export_json,
            commands::save_pdf,
            commands::list_pay_heads,
            commands::create_pay_head,
            commands::update_pay_head,
            commands::delete_pay_head,
            commands::list_employees,
            commands::create_employee,
            commands::update_employee,
            commands::delete_employee,
            commands::get_attendance,
            commands::save_attendance,
            commands::run_payroll,
            commands::payroll_month_view,
            commands::payslip,
            commands::salary_register,
            commands::pay_head_breakup,
            commands::employee_ledger,
            commands::statutory_report,
            commands::lan_info,
            commands::set_lan_share,
            commands::list_lan_clients,
            commands::sign_out_client,
            commands::merge_backup,
        ])
        .build(tauri::generate_context!())
        .expect("error while building ZledgerCraft");

    app.run(|handle, event| {
        // Backup on exit: keep the last few auto backups. No company means no backup.
        if let tauri::RunEvent::Exit = event {
            if let Some(state) = handle.try_state::<AppState>() {
                if let (Ok(conn), Ok(dir)) = (
                    state.db.lock(),
                    handle.path().app_data_dir().map(|d| d.join("backups")),
                ) {
                    let keep = auth::auto_backup_keep(&conn)
                        .map(|k| k.max(1) as usize)
                        .unwrap_or(core::AUTO_BACKUP_KEEP);
                    let _ = core::auto_backup(&conn, &dir, keep);
                }
            }
        }
    });
}
