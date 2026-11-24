import { invoke } from "@tauri-apps/api/core"
import type { EntryInput, HolidayOptions, VacationOverview, VacationPreview } from "../types/vacation"

/** Alle Änderungen liefern die aktuelle Jahresübersicht zurück. */
export const getVacationOverview = (year: number) =>
  invoke<VacationOverview>("get_vacation_overview_command", { year })

export const setHolidaySettings = (year: number, state: string | null, options: HolidayOptions) =>
  invoke<VacationOverview>("set_holiday_settings_command", { year, state, options })

export const setEmployeeWorkWeek = (year: number, employeeId: string, weekdays: number | null) =>
  invoke<VacationOverview>("set_employee_work_week_command", { year, employeeId, weekdays })

export const setVacationEntitlement = (
  year: number,
  employeeId: string,
  entitlement: number | null,
  carryOver: number | null,
) => invoke<VacationOverview>("set_vacation_entitlement_command", { year, employeeId, entitlement, carryOver })

export const previewVacation = (employeeId: string, start: string, end: string, excludeId: string | null) =>
  invoke<VacationPreview>("preview_vacation_command", { employeeId, start, end, excludeId })

export const createVacationEntry = (year: number, entry: EntryInput) =>
  invoke<VacationOverview>("create_vacation_entry_command", { year, entry })

export const updateVacationEntry = (year: number, entry: EntryInput) =>
  invoke<VacationOverview>("update_vacation_entry_command", { year, entry })

export const cancelVacationEntry = (year: number, entryId: string) =>
  invoke<VacationOverview>("cancel_vacation_entry_command", { year, entryId })

export const addSpecialDay = (year: number, date: string, name: string, note: string) =>
  invoke<VacationOverview>("add_special_day_command", { year, date, name, note })

export const deleteSpecialDay = (year: number, specialDayId: string) =>
  invoke<VacationOverview>("delete_special_day_command", { year, specialDayId })
