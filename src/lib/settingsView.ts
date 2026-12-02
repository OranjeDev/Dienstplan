// Reine Hilfsfunktionen der Einstellungsseite (Planungseinstellungen Modell 2).
// Ausführen der Tests: npm run test:ui
import type {
  PlanningSettings,
  PlanningSettingsOverview,
  PositionSettingsRow,
  PositionStaffing,
} from "../types/settings"

export type DayKey = "weekday" | "saturday" | "sunday" | "holiday"

export const DAY_KEYS: DayKey[] = ["weekday", "saturday", "sunday", "holiday"]

export const DAY_LABEL: Record<DayKey, string> = {
  weekday: "Mo–Fr",
  saturday: "Samstag",
  sunday: "Sonntag",
  holiday: "Feiertag",
}

/** Formularwerte als Text; leere Besetzung = Bedarf aus dem Katalog. */
export type SettingsForm = {
  febMin: string
  febMax: string
  otherMin: string
  otherMax: string
  maxHours: string
  minHours: string
  freeMin: string
  freeMax: string
  historyMonths: string
  staffing: Record<string, Record<DayKey, string>>
}

/** Gleiche Grenze wie im Backend (`MAX_FAIRNESS_HISTORY_MONTHS`). */
export const MAX_HISTORY_MONTHS = 36

/** Gleicher Schwellenwert wie im Backend (`FEW_ELIGIBLE_PER_SLOT`). */
export const FEW_ELIGIBLE_PER_SLOT = 2

const text = (value: number | null | undefined) => (value === null || value === undefined ? "" : String(value))

export function toForm(overview: PlanningSettingsOverview): SettingsForm {
  const { settings } = overview
  const staffing: SettingsForm["staffing"] = {}
  for (const row of overview.positions) {
    const own = settings.staffing.find((entry) => entry.positionId === row.positionId)
    staffing[row.positionId] = {
      weekday: text(own?.weekday),
      saturday: text(own?.saturday),
      sunday: text(own?.sunday),
      holiday: text(own?.holiday),
    }
  }
  return {
    febMin: String(settings.dutyTargetFebruary.min),
    febMax: String(settings.dutyTargetFebruary.max),
    otherMin: String(settings.dutyTargetOtherMonths.min),
    otherMax: String(settings.dutyTargetOtherMonths.max),
    maxHours: String(settings.maxMonthlyHours),
    minHours: String(settings.minMonthlyHours),
    freeMin: decimalText(settings.freeDaysPerWeek.min),
    freeMax: decimalText(settings.freeDaysPerWeek.max),
    historyMonths: String(settings.fairnessHistoryMonths),
    staffing,
  }
}

/** Zahl mit deutschem Komma, z. B. „1,5“. */
export const decimalText = (value: number) => String(value).replace(".", ",")

function decimal(value: string, label: string, min: number, max: number): number {
  const trimmed = value.trim().replace(",", ".")
  const parsed = Number(trimmed)
  if (trimmed === "" || !/^\d+(\.\d+)?$/.test(trimmed) || !Number.isFinite(parsed)) {
    throw new Error(`${label}: bitte eine Zahl eingeben (z. B. 1,5).`)
  }
  if (parsed < min || parsed > max) throw new Error(`${label}: erlaubt sind ${min} bis ${max}.`)
  return parsed
}

function wholeNumber(value: string, label: string, min: number, max: number): number {
  const trimmed = value.trim()
  if (!/^\d+$/.test(trimmed)) throw new Error(`${label}: bitte eine ganze Zahl eingeben.`)
  const parsed = Number(trimmed)
  if (parsed < min || parsed > max) throw new Error(`${label}: erlaubt sind ${min} bis ${max}.`)
  return parsed
}

/** Formular → Einstellungen; wirft einen verständlichen Fehler bei ungültiger Eingabe. */
export function fromForm(form: SettingsForm, positions: PositionSettingsRow[], maxStaffing: number): PlanningSettings {
  const febMin = wholeNumber(form.febMin, "Februar, untere Grenze", 0, 29)
  const febMax = wholeNumber(form.febMax, "Februar, obere Grenze", 0, 29)
  if (febMin > febMax) throw new Error("Februar: Die untere Grenze darf nicht über der oberen liegen.")
  const otherMin = wholeNumber(form.otherMin, "Übrige Monate, untere Grenze", 0, 31)
  const otherMax = wholeNumber(form.otherMax, "Übrige Monate, obere Grenze", 0, 31)
  if (otherMin > otherMax) throw new Error("Übrige Monate: Die untere Grenze darf nicht über der oberen liegen.")
  const hoursText = form.maxHours.trim().replace(",", ".")
  const maxMonthlyHours = Number(hoursText)
  if (hoursText === "" || !Number.isFinite(maxMonthlyHours) || maxMonthlyHours < 8 || maxMonthlyHours > 400) {
    throw new Error("Stundenobergrenze: erlaubt sind 8 bis 400 Stunden.")
  }
  const minText = form.minHours.trim().replace(",", ".")
  const minMonthlyHours = Number(minText)
  if (minText === "" || !Number.isFinite(minMonthlyHours) || minMonthlyHours < 0 || minMonthlyHours > 400) {
    throw new Error("Mindeststunden: erlaubt sind 0 bis 400 Stunden (0 = keine Vorgabe).")
  }
  if (minMonthlyHours > maxMonthlyHours) {
    throw new Error("Mindeststunden dürfen nicht höher sein als die Stundenobergrenze.")
  }
  const freeMin = decimal(form.freeMin, "Freie Tage je Woche, untere Grenze", 0, 7)
  const freeMax = decimal(form.freeMax, "Freie Tage je Woche, obere Grenze", 0, 7)
  if (freeMin > freeMax) throw new Error("Freie Tage je Woche: Die untere Grenze darf nicht über der oberen liegen.")
  const fairnessHistoryMonths = wholeNumber(form.historyMonths, "Rückblick Sonntage/Feiertage", 0, MAX_HISTORY_MONTHS)

  const staffing: PositionStaffing[] = []
  for (const row of positions) {
    const values = form.staffing[row.positionId]
    if (!values) continue
    const entry: PositionStaffing = { positionId: row.positionId, weekday: null, saturday: null, sunday: null, holiday: null }
    for (const key of DAY_KEYS) {
      if (values[key].trim() === "") continue
      entry[key] = wholeNumber(values[key], `${row.code}, ${DAY_LABEL[key]}`, 0, maxStaffing)
    }
    if (DAY_KEYS.some((key) => entry[key] !== null)) staffing.push(entry)
  }
  return {
    dutyTargetFebruary: { min: febMin, max: febMax },
    dutyTargetOtherMonths: { min: otherMin, max: otherMax },
    maxMonthlyHours,
    minMonthlyHours,
    freeDaysPerWeek: { min: freeMin, max: freeMax },
    fairnessHistoryMonths,
    staffing,
  }
}

const fmt = (value: number) => {
  const rounded = Math.round(value * 10) / 10
  return Number.isInteger(rounded) ? String(rounded) : String(rounded).replace(".", ",")
}

/**
 * Widersprüche zwischen Dienst-Zielbereich, Mindeststunden, Obergrenze und
 * freien Tagen je Woche für einen Monat mit `days` Tagen (ohne Abwesenheit).
 * Gleiche Rechnung wie `PlanningSettings::rule_conflicts` im Backend.
 */
export function ruleConflicts(settings: PlanningSettings, month: number, days: number, hoursPerDuty = 8): string[] {
  const result: string[] = []
  if (days <= 0 || hoursPerDuty <= 0) return result
  const free = settings.freeDaysPerWeek
  const weeks = days / 7
  const most = days - free.min * weeks
  const fewest = Math.max(0, days - free.max * weeks)
  const label = `${fmt(free.min)}–${fmt(free.max)} freie Tage je Woche (bei ${days} Tagen ${fmt(fewest)}–${fmt(most)} Dienste)`
  const target = month === 2 ? settings.dutyTargetFebruary : settings.dutyTargetOtherMonths
  if (target.min > most + 1e-9) {
    result.push(
      `Dienst-Zielbereich ${target.min}–${target.max} passt nicht zu ${label}: Er ließe nur ${fmt(Math.max(0, days - target.max) / weeks)}–${fmt(Math.max(0, days - target.min) / weeks)} freie Tage je Woche zu.`,
    )
  } else if (target.max < fewest - 1e-9) {
    result.push(
      `Dienst-Zielbereich ${target.min}–${target.max} passt nicht zu ${label}: Er ergäbe mehr als ${fmt(free.max)} freie Tage je Woche.`,
    )
  }
  const needed = Math.ceil(settings.minMonthlyHours / hoursPerDuty)
  if (settings.minMonthlyHours > 0 && needed > most + 1e-9) {
    result.push(`Mindeststunden ${fmt(settings.minMonthlyHours)} h brauchen ${needed} Dienste; ${label} lassen höchstens ${Math.floor(most)} zu.`)
  }
  const cap = Math.floor(settings.maxMonthlyHours / hoursPerDuty)
  if (cap < Math.ceil(fewest) - 1e-9) {
    result.push(
      `Stundenobergrenze ${fmt(settings.maxMonthlyHours)} h erlaubt höchstens ${cap} Dienste; ${label} verlangen mindestens ${Math.ceil(fewest)}.`,
    )
  }
  return result
}

/** Vergleichbare Form (sortiert, ohne leere Einträge). */
function canonical(settings: PlanningSettings): string {
  const staffing = settings.staffing
    .filter((entry) => DAY_KEYS.some((key) => entry[key] !== null && entry[key] !== undefined))
    .map((entry) => ({
      positionId: entry.positionId,
      weekday: entry.weekday ?? null,
      saturday: entry.saturday ?? null,
      sunday: entry.sunday ?? null,
      holiday: entry.holiday ?? null,
    }))
    .sort((a, b) => a.positionId.localeCompare(b.positionId))
  return JSON.stringify({ ...settings, staffing })
}

export function sameSettings(a: PlanningSettings, b: PlanningSettings): boolean {
  return canonical(a) === canonical(b)
}

/** Höchster Tagesbedarf einer Position nach den Formularwerten (an Arbeitstagen der Schicht). */
export function liveMaxDemand(row: PositionSettingsRow, values: Record<DayKey, string> | undefined, holidaysConfigured: boolean): number {
  if (!row.plannable) return 0
  const value = (key: DayKey) => {
    const raw = values?.[key].trim() ?? ""
    return raw === "" || !/^\d+$/.test(raw) ? null : Number(raw)
  }
  const daily: number[] = []
  if (row.runsOn.weekday) daily.push(value("weekday") ?? row.catalogDemand)
  if (row.runsOn.saturday) daily.push(value("saturday") ?? row.catalogDemand)
  if (row.runsOn.sunday) daily.push(value("sunday") ?? row.catalogDemand)
  const holiday = value("holiday")
  if (holidaysConfigured && daily.length > 0 && holiday !== null) daily.push(holiday)
  return daily.length === 0 ? 0 : Math.max(...daily)
}

/** Hinweis bei wenigen berechtigten Mitarbeitern (gleiche Abstufung wie im Backend). */
export function eligibilityHint(eligibleActive: number, eligiblePlannable: number, demand: number): string | null {
  if (demand === 0) return null
  if (eligiblePlannable === 0) {
    return eligibleActive === 0
      ? "Kein aktiver Mitarbeiter ist für diese Position berechtigt. Die Plätze bleiben offen, bis unter „Positionsfreigaben“ Berechtigungen vergeben werden."
      : "Kein berechtigter Mitarbeiter ist automatisch planbar (ausgeschlossen). Der Generator kann diese Plätze nicht besetzen."
  }
  if (eligiblePlannable < demand) {
    return `Nur ${eligiblePlannable} berechtigte planbare Mitarbeiter bei einem Tagesbedarf von ${demand}. Diese Besetzung ist nicht erreichbar; Plätze bleiben offen. Die Einstellung umgeht keine fehlenden Berechtigungen.`
  }
  if (eligiblePlannable < demand * FEW_ELIGIBLE_PER_SLOT) {
    return `Nur ${eligiblePlannable} berechtigte planbare Mitarbeiter bei einem Tagesbedarf von ${demand}. Wegen Ruhezeiten, Wochenregeln, Urlaub und Wünschen können Plätze offen bleiben.`
  }
  return null
}

/** Freie Kalendertage, die sich aus einem Zielbereich ergeben, z. B. „5–6“. */
export function freeDaysLabel(min: number, max: number, daysInMonth: number): string {
  const most = Math.max(0, daysInMonth - min)
  const least = Math.max(0, daysInMonth - max)
  return least === most ? String(least) : `${least}–${most}`
}
