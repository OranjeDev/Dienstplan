import { formatTime } from "../../types/catalog"

/** „06:30“ → 390; ungültig → null */
export function minutesFromTime(value: string): number | null {
  const match = /^(\d{1,2}):(\d{2})$/.exec(value.trim())
  if (!match) return null
  const hours = Number(match[1])
  const minutes = Number(match[2])
  if (hours > 23 || minutes > 59) return null
  return hours * 60 + minutes
}

/** Dauer auch über Mitternacht, z. B. „8 h“ oder „7 h 30 min“. */
export function durationLabel(startMin: number, endMin: number) {
  const duration = endMin <= startMin ? endMin + 1440 - startMin : endMin - startMin
  const hours = Math.floor(duration / 60)
  const minutes = duration % 60
  return minutes === 0 ? `${hours} h` : `${hours} h ${minutes} min`
}

/** „22:00–06:00 (+1)“ */
export function timeRangeLabel(startMin: number, endMin: number) {
  return `${formatTime(startMin)}–${formatTime(endMin)}${endMin <= startMin ? " (+1)" : ""}`
}
