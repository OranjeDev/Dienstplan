import type { PlanStatus, Severity } from "../../types/planning"

export function parseIsoDate(value: string) {
  return new Date(`${value}T12:00:00`)
}

/** „Di 01.12.“ */
export function formatDay(value: string) {
  const date = parseIsoDate(value)
  return date.toLocaleDateString("de-DE", {
    weekday: "short",
    day: "2-digit",
    month: "2-digit",
  })
}

/** „01.12.2026“ */
export function formatDate(value: string) {
  return parseIsoDate(value).toLocaleDateString("de-DE", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
  })
}

/** SQLite-Zeitstempel (UTC, „YYYY-MM-DD HH:MM:SS“) lokal anzeigen. */
export function formatTimestamp(value: string | null) {
  if (!value) return "—"
  const date = new Date(`${value.replace(" ", "T")}Z`)
  if (Number.isNaN(date.getTime())) return value
  return date.toLocaleString("de-DE", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  })
}

export function formatHours(value: number) {
  const rounded = Math.round(value * 10) / 10
  return `${rounded.toLocaleString("de-DE")} h`
}

export function formatSignedHours(value: number) {
  const rounded = Math.round(value * 10) / 10
  if (rounded === 0) return "±0 h"
  return `${rounded > 0 ? "+" : "−"}${Math.abs(rounded).toLocaleString("de-DE")} h`
}

export function monthLabel(year: number, month: number) {
  return new Date(year, month - 1, 1).toLocaleDateString("de-DE", {
    month: "long",
    year: "numeric",
  })
}

export function isoDate(year: number, month: number, day: number) {
  return `${year}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`
}

export function daysOfMonth(year: number, month: number) {
  const count = new Date(year, month, 0).getDate()
  return Array.from({ length: count }, (_, index) => {
    const date = new Date(year, month - 1, index + 1)
    return {
      iso: isoDate(year, month, index + 1),
      day: index + 1,
      weekday: date.toLocaleDateString("de-DE", { weekday: "short" }),
      weekend: date.getDay() === 0 || date.getDay() === 6,
    }
  })
}

export const STATUS_TEXT: Record<PlanStatus, { label: string; hint: string }> = {
  Complete: {
    label: "Complete",
    hint: "Alle Schichten besetzt, keine Regelverletzung",
  },
  Incomplete: {
    label: "Incomplete",
    hint: "Offene Besetzungen vorhanden",
  },
  Invalid: {
    label: "Invalid",
    hint: "Harte Regel verletzt – nicht übernehmbar",
  },
}

export const SEVERITY_TEXT: Record<Severity, string> = {
  Error: "Fehler",
  Warning: "Warnungen",
  Info: "Hinweise",
}

export function initials(name: string) {
  const parts = name.trim().split(/\s+/)
  return `${parts[0]?.charAt(0) ?? ""}${parts.length > 1 ? parts[parts.length - 1].charAt(0) : ""}`
}
