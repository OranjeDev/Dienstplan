import { invoke } from "@tauri-apps/api/core"
import type { BankHolidaySettings } from "../types/bankHolidays"

export const getBankHolidaySettings = () => invoke<BankHolidaySettings>("get_bank_holiday_settings_command")

export const setBankHolidaySettings = (settings: BankHolidaySettings) =>
  invoke<BankHolidaySettings>("set_bank_holiday_settings_command", { settings })
