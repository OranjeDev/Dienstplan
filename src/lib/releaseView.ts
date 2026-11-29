// Reine Hilfsfunktionen der Freigabe-Oberfläche (testbar ohne Oberfläche).

import type { ReleaseCheck, ReleaseFinding, ReleaseState, MonthReleases } from "../types/release"

export const STATE_LABEL: Record<ReleaseState, string> = {
  entwurf: "Entwurf",
  pruefbereit: "Prüfbereit",
  veraltet: "Veraltet",
  freigegeben: "Freigegeben",
  zurueckgezogen: "Zurückgezogen",
  verworfen: "Verworfen",
}

/** Tonalität des Statuskennzeichens (CSS-Klasse). */
export function stateTone(state: ReleaseState): "ok" | "warn" | "bad" | "info" {
  switch (state) {
    case "pruefbereit":
    case "freigegeben":
      return "ok"
    case "veraltet":
    case "zurueckgezogen":
      return "warn"
    case "verworfen":
      return "bad"
    default:
      return "info"
  }
}

/** Erklärung, warum ein Plan freigegeben werden kann oder nicht. */
export function releaseVerdict(check: ReleaseCheck): string {
  if (check.canRelease) {
    return check.warnings.length > 0
      ? `Freigabe möglich – ${check.warnings.length} Warnung(en) bleiben sichtbar und verhindern die Freigabe nicht.`
      : "Freigabe möglich – keine blockierenden Fehler und keine Warnungen."
  }
  const count = check.blocking.length
  return count === 1
    ? "Freigabe nicht möglich – 1 blockierender Fehler muss zuerst behoben werden."
    : `Freigabe nicht möglich – ${count} blockierende Fehler müssen zuerst behoben werden.`
}

/** Zustände, in denen ein Entwurf nicht mehr zur Freigabe ansteht (nur Statushinweis). */
export function isArchivedState(state: ReleaseState): boolean {
  return state === "zurueckgezogen" || state === "verworfen" || state === "freigegeben"
}

/**
 * Nach einer Zurückziehung wird der Dienstplan selbst korrigiert (der
 * übernommene Entwurf bleibt schreibgeschützt). Nie bei gesperrtem Monat.
 */
export function offersScheduleEdit(months: Pick<MonthReleases, "locked" | "history">): boolean {
  return !months.locked && months.history.length > 0
}

/** Gleiche Befunde (Text) zusammenfassen: „Text (×3)“ – für lange Listen. */
export function groupFindings(findings: ReleaseFinding[]): { message: string; count: number; code: string }[] {
  const map = new Map<string, { message: string; count: number; code: string }>()
  for (const finding of findings) {
    const key = finding.code + "|" + finding.message
    const existing = map.get(key)
    if (existing) existing.count += 1
    else map.set(key, { message: finding.message, count: 1, code: finding.code })
  }
  return [...map.values()]
}

/** „2026-12-05T10:15:00Z“ → „05.12.2026, 11:15“ (lokale Zeit). */
export function formatTimestamp(iso: string): string {
  const date = new Date(iso)
  if (Number.isNaN(date.getTime())) return iso
  return date.toLocaleString("de-DE", { dateStyle: "short", timeStyle: "short" })
}

export const percentLabel = (value: number) =>
  value.toLocaleString("de-DE", { minimumFractionDigits: 0, maximumFractionDigits: 1 }) + " %"

/** Kennzeichnung historischer Freigaben ohne verifizierte Identität. */
export const LEGACY_IDENTITY_NOTE = "Historischer Eintrag – ursprüngliche Identität nicht verifiziert"

/** Person der Freigabe/Rücknahme mit Rolle bzw. Hinweis auf nicht verifizierte Herkunft. */
export function actorLabel(name: string, role: string | null, verified: boolean): string {
  if (!verified) {
    return name === "Lokale Planung"
      ? "Lokale Planung (nicht persönlich identifiziert)"
      : `${name} (${LEGACY_IDENTITY_NOTE})`
  }
  const roleText = role === "objektleiter" ? "Objektleiter" : role === "dienstplanverantwortlicher" ? "Dienstplanverantwortlicher" : null
  return roleText ? `${name} (${roleText})` : name
}
