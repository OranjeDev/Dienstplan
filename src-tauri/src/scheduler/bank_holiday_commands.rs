//! Tauri-Kommandos der Bank-/Versicherungsfeiertage.

use super::bank_holidays::{get_settings, set_settings, BankHolidaySettings};
use crate::database::open_connection;
use tauri::AppHandle;

#[tauri::command]
pub fn get_bank_holiday_settings_command(app: AppHandle) -> Result<BankHolidaySettings, String> {
    get_settings(&open_connection(&app)?)
}

#[tauri::command]
pub fn set_bank_holiday_settings_command(
    app: AppHandle,
    settings: BankHolidaySettings,
) -> Result<BankHolidaySettings, String> {
    set_settings(&open_connection(&app)?, settings)
}
