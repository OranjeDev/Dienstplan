import { invoke } from "@tauri-apps/api/core"
import type { PlanningSettings, PlanningSettingsOverview } from "../types/settings"

export function getPlanningSettings() {
  return invoke<PlanningSettingsOverview>("get_planning_settings_command")
}

/** Prüft und speichert die Einstellungen; liefert die aktualisierte Übersicht. */
export function savePlanningSettings(settings: PlanningSettings) {
  return invoke<PlanningSettingsOverview>("save_planning_settings_command", { settings })
}

/** Alle Planungseinstellungen auf die Standardwerte zurücksetzen. */
export function resetPlanningSettings() {
  return invoke<PlanningSettingsOverview>("reset_planning_settings_command")
}
