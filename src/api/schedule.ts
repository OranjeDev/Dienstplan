import { invoke } from "@tauri-apps/api/core"
import type { MonthView } from "../types/schedule"

/** Alle Daten der Monatsansicht in einem Aufruf (keine Einzelabfragen je Zelle). */
export function getMonthSchedule(year: number, month: number) {
  return invoke<MonthView>("get_month_schedule_command", { year, month })
}
