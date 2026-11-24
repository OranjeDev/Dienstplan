/**
 * Darstellung der Qualitäts- und Belastungsanalyse (Phase 7, Schritt 2).
 * Reine Funktionen ohne Abhängigkeiten, damit sie ohne Oberfläche testbar sind.
 * Es wird nichts berechnet, was das Backend nicht bereits liefert – nur
 * Beschriftung, Gruppierung und Formatierung.
 */

export type Level = "balanced" | "slight" | "clear"

type Deviation = { actual: number; expected: number; deviation: number; level: Level }

const LEVEL_LABEL: Record<Level, string> = {
  balanced: "ausgewogen",
  slight: "leicht ungleich",
  clear: "deutlich ungleich",
}

export function levelLabel(level: Level | null | undefined): string {
  return level ? LEVEL_LABEL[level] : "nicht vergleichbar"
}

/** CSS-Klasse je Einordnung; ohne Vergleich neutral. */
export function levelClass(level: Level | null | undefined): string {
  return level ? `q-${level}` : "q-none"
}

const decimal = (value: number, digits = 1) =>
  value.toLocaleString("de-DE", { minimumFractionDigits: 0, maximumFractionDigits: digits })

/** Mit Vorzeichen, gleiche Rundung wie `decimal`; „±0“ bei Null. */
const signedDecimal = (value: number, digits = 1) => {
  const text = value.toLocaleString("de-DE", { maximumFractionDigits: digits, signDisplay: "exceptZero" })
  if (text === "0" || text === "-0" || text === "+0") return "±0"
  return text.replace("-", "−")
}

/** „3 (Soll 2,4 · +0,6)“ bzw. „–“, wenn der Mitarbeiter nicht vergleichbar ist. */
export function deviationText(d: Deviation | null | undefined): string {
  if (!d) return "–"
  return `${decimal(d.actual, 0)} (Soll ${decimal(d.expected)} · ${signedDecimal(d.deviation)})`
}

/** „±0,7 Dienste“ – typische Abweichung vom fairen Anteil. */
export function rmsText(rms: number): string {
  return `±${decimal(rms)} Dienste`
}

export const DIMENSION_LABEL: Record<string, string> = {
  hours: "Stunden",
  nights: "Nachtdienste",
  saturdays: "Samstage",
  sundays: "Sonntage",
  holidays: "Feiertage",
  positions: "Positionen",
}

export function recoveryLabel(recovery: "violation" | "minimum" | "comfortable"): string {
  switch (recovery) {
    case "violation":
      return "Regelverletzung"
    case "minimum":
      return "Mindestpause"
    default:
      return "ausreichend"
  }
}

export const KIND_LABEL: Record<string, string> = {
  singleNight: "Einzelne Nächte",
  thirdNight: "Dritte Nacht in Folge",
  sixthDay: "Sechster Arbeitstag in Folge",
  nightDayChange: "Wechsel Nacht ↔ Tag",
  shiftChange: "Schichtwechsel",
  positionChange: "Positionswechsel",
  backwardRotation: "Rückwärtsrotation",
  isolatedWork: "Einzelne Arbeitstage",
  isolatedFree: "Einzelne freie Tage",
  splitWeekend: "Getrennte Wochenenden",
}

type Entry = { kind: string; notable: boolean; message: string; date: string }

export type SequenceGroup = { kind: string; label: string; notable: boolean; entries: Entry[] }

/** Dienstfolgen nach Art gruppiert; Auffälligkeiten zuerst, dann weniger günstige. */
export function groupSequence(entries: Entry[]): SequenceGroup[] {
  const groups = new Map<string, SequenceGroup>()
  for (const entry of entries) {
    const group = groups.get(entry.kind) ?? {
      kind: entry.kind,
      label: KIND_LABEL[entry.kind] ?? entry.kind,
      notable: entry.notable,
      entries: [],
    }
    group.entries.push(entry)
    groups.set(entry.kind, group)
  }
  return [...groups.values()].sort(
    (a, b) => Number(b.notable) - Number(a.notable) || b.entries.length - a.entries.length || a.label.localeCompare(b.label, "de"),
  )
}

type FindingLike = { class: "violation" | "notable" | "deviation" | "notice" }

/** Befunde nach Klasse getrennt (Regelverletzungen niemals mit weichen Befunden gemischt). */
export function splitFindings<T extends FindingLike>(findings: T[]) {
  return {
    violations: findings.filter((f) => f.class === "violation"),
    notable: findings.filter((f) => f.class === "notable"),
    deviations: findings.filter((f) => f.class === "deviation"),
    notices: findings.filter((f) => f.class === "notice"),
  }
}

/** Gesamtbewertung in einem Satz – ohne eigene Rechnung, nur aus den Zählern. */
export function teamHeadline(team: {
  status: string
  violations: number
  openPositions: number
  flaggedEmployees: number
}): string {
  if (team.violations > 0) {
    return `${team.violations} Regelverletzung${team.violations === 1 ? "" : "en"} – der Plan ist ungültig`
  }
  const parts: string[] = []
  parts.push(team.openPositions > 0 ? `${team.openPositions} offene Position${team.openPositions === 1 ? "" : "en"}` : "vollständig besetzt")
  parts.push("keine Regelverletzung")
  if (team.flaggedEmployees > 0) {
    parts.push(`${team.flaggedEmployees} Mitarbeiter mit deutlicher Abweichung`)
  }
  return parts.join(" · ")
}
