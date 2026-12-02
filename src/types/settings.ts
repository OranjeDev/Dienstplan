/** Planungseinstellungen des positionsbasierten Modells 2 (Einstellungsseite). */

export type DutyTargetRange = { min: number; max: number }

/** Abweichende Besetzung einer Position; `null` = Bedarf aus dem Katalog. */
export type PositionStaffing = {
  positionId: string
  weekday: number | null
  saturday: number | null
  sunday: number | null
  holiday: number | null
}

export type PlanningSettings = {
  dutyTargetFebruary: DutyTargetRange
  dutyTargetOtherMonths: DutyTargetRange
  /** Harte Obergrenze der Monatsstunden je aktivem Mitarbeiter (Generator). */
  maxMonthlyHours: number
  /** Weiche Mindeststunden je aktivem Mitarbeiter (gearbeitet + Gutschrift); 0 = keine Vorgabe. */
  minMonthlyHours: number
  /** Zielbereich freier Tage je Woche (Durchschnitt im Monat); Urlaub/Krank zählen nicht als frei. */
  freeDaysPerWeek: FreeDaysRange
  /** Rückblick für die monatsübergreifende Sonntags-/Feiertagsfairness in Monaten; 0 = aus. */
  fairnessHistoryMonths: number
  staffing: PositionStaffing[]
}

export type FreeDaysRange = { min: number; max: number }

export type RunsOn = { weekday: boolean; saturday: boolean; sunday: boolean }

export type PositionSettingsRow = {
  positionId: string
  code: string
  name: string
  shiftName: string
  workdaysLabel: string
  runsOn: RunsOn
  plannable: boolean
  catalogDemand: number
  eligibleActive: number
  eligiblePlannable: number
  maxDailyDemand: number
  hint: string | null
}

export type PlanningSettingsOverview = {
  settings: PlanningSettings
  defaults: PlanningSettings
  isDefault: boolean
  hash: string
  positions: PositionSettingsRow[]
  holidaysConfigured: boolean
  maxStaffing: number
}

/** Schnappschuss der Einstellungen in einem Modell-2-Entwurf. */
export type SettingsSnapshot = {
  hash: string
  isDefault: boolean
  settings: PlanningSettings
}
