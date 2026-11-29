// Reine Hilfsfunktionen der Krankmeldung (testbar ohne Oberfläche).

import type { ConflictEffect } from "../types/sickness"

export const CONFLICT_EFFECT_LABEL: Record<ConflictEffect, string> = {
  replace: "wird durch „Krank“ ersetzt",
  keep: "bleibt unverändert bestehen",
  block: "verhindert die Eintragung",
}

/** Fehlertext zum Zeitraum (ISO-Daten) oder "" bei gültigem Zeitraum. */
export function sicknessRangeError(start: string, end: string): string {
  if (!start || !end) return "Bitte ersten und letzten Krankheitstag wählen."
  return end < start ? "Der letzte Krankheitstag liegt vor dem ersten." : ""
}

/** Kalendertage einschließlich Start- und Endtag (zeitzonenunabhängig). */
export const calendarDayCount = (start: string, end: string) =>
  Math.round((Date.parse(end) - Date.parse(start)) / 86_400_000) + 1
