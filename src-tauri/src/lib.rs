mod database;
mod migrations;
mod scheduler;
mod security;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(security::auth::AuthState::new())
        .manage(security::enrollment::EnrollmentState::default())
        .setup(|app| {
            // Ein Fehler wird in der Oberfläche angezeigt; Anmeldung und Erstzugang
            // bleiben dann gesperrt (nichts wird neu angelegt oder ersetzt).
            let error = database::initialize_database(app.handle()).err();
            tauri::Manager::manage(app, security::startup::StartupState::new(error));

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            security::commands::auth_status_command,
            security::commands::auth_card_login_command,
            security::commands::auth_logout_command,
            security::commands::auth_touch_command,
            security::commands::enrollment_begin_command,
            security::commands::enrollment_scan_command,
            security::commands::enrollment_confirm_command,
            security::commands::enrollment_cancel_command,
            security::commands::cards_list_command,
            security::commands::card_change_begin_command,
            security::commands::card_change_scan_command,
            security::commands::card_change_cancel_command,
            database::get_employees_command,
            database::create_employee_command,
            database::update_employee_command,
            database::delete_employee_command,
            database::get_free_requests_command,
            database::create_free_request_command,
            database::update_free_request_command,
            database::delete_free_request_command,
            database::get_shifts_command,
            database::create_shift_command,
            database::update_shift_command,
            database::delete_shift_command,
            scheduler::commands::check_planning_feasibility_command,
            scheduler::commands::generate_schedule_draft_command,
            scheduler::commands::list_schedule_drafts_command,
            scheduler::commands::get_schedule_draft_command,
            scheduler::commands::update_draft_assignment_command,
            scheduler::commands::validate_schedule_draft_command,
            scheduler::commands::revalidate_schedule_draft_command,
            scheduler::commands::apply_schedule_draft_command,
            scheduler::commands::discard_schedule_draft_command,
            scheduler::commands::delete_schedule_draft_command,
            scheduler::commands::update_position_draft_command,
            scheduler::commands::get_month_schedule_command,
            scheduler::release_commands::get_month_releases_command,
            scheduler::release_commands::check_draft_release_command,
            scheduler::release_commands::approve_draft_release_command,
            scheduler::release_commands::check_plan_release_command,
            scheduler::release_commands::approve_plan_release_command,
            scheduler::release_commands::withdraw_release_command,
            scheduler::vacation_commands::get_vacation_overview_command,
            scheduler::vacation_commands::set_holiday_settings_command,
            scheduler::vacation_commands::set_employee_work_week_command,
            scheduler::vacation_commands::set_vacation_entitlement_command,
            scheduler::vacation_commands::preview_vacation_command,
            scheduler::vacation_commands::create_vacation_entry_command,
            scheduler::vacation_commands::update_vacation_entry_command,
            scheduler::vacation_commands::cancel_vacation_entry_command,
            scheduler::vacation_commands::add_special_day_command,
            scheduler::vacation_commands::delete_special_day_command,
            scheduler::catalog_commands::get_catalog_overview_command,
            scheduler::catalog_commands::create_shift_definition_command,
            scheduler::catalog_commands::update_shift_definition_command,
            scheduler::catalog_commands::set_shift_definition_active_command,
            scheduler::catalog_commands::delete_shift_definition_command,
            scheduler::catalog_commands::create_position_command,
            scheduler::catalog_commands::update_position_command,
            scheduler::catalog_commands::set_position_active_command,
            scheduler::catalog_commands::delete_position_command,
            scheduler::permission_commands::get_permission_matrix_command,
            scheduler::permission_commands::set_position_permission_command,
            scheduler::permission_commands::set_position_permissions_command
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
