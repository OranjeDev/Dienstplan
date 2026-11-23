mod database;
mod migrations;
mod scheduler;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            database::initialize_database(&app.handle())
                .map_err(|error| Box::<dyn std::error::Error>::from(error))?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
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
            database::delete_shift_command
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
