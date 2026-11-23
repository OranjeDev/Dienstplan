/** Diensttypen im Dienstplan (Werte von `shifts.shift_type`). */
export const SHIFT_TYPES = [
  "Früh",
  "Tag",
  "Spät",
  "Nacht",
  "Frei",
  "Urlaub",
  "Krank",
] as const

/** Arbeitsschichten in Planungsreihenfolge. */
export const WORK_SHIFTS = ["Früh", "Tag", "Spät", "Nacht"] as const

export const SHIFT_HOURS: Record<string, number> = {
  Früh: 8,
  Tag: 8,
  Spät: 8,
  Nacht: 8,
  Frei: 0,
  Urlaub: 0,
  Krank: 0,
}

export const SHIFT_COLORS: Record<string, string> = {
  Früh: "#f2c65f",
  Tag: "#e8d48a",
  Spät: "#df9b55",
  Nacht: "#b7a9d6",
  Frei: "#e7e4de",
  Urlaub: "#a9cda4",
  Krank: "#e4a4a0",
}

/** Uhrzeiten zur Anzeige. */
export const SHIFT_TIMES: Record<string, string> = {
  Früh: "06:00–14:00",
  Tag: "08:00–16:00",
  Spät: "14:00–22:00",
  Nacht: "22:00–06:00",
}

/** Verbindlicher Tagesbedarf je Schicht. */
export const SHIFT_DEMAND: Record<string, number> = {
  Früh: 3,
  Tag: 1,
  Spät: 3,
  Nacht: 2,
}

export const DAILY_DEMAND = Object.values(SHIFT_DEMAND).reduce(
  (sum, value) => sum + value,
  0,
)
