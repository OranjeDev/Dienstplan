export type ConflictEffect = "replace" | "keep" | "block"

export type SicknessConflict = { date: string; label: string; effect: ConflictEffect }

export type SicknessResult =
  | { status: "saved" }
  | { status: "needsConfirmation"; conflicts: SicknessConflict[] }
  | { status: "blocked"; conflicts: SicknessConflict[] }
