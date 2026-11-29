import { invoke } from "@tauri-apps/api/core"
import type { SicknessConflict, SicknessResult } from "../types/sickness"

/** Schreibt nur ohne Konflikte oder mit genau der bestätigten Konfliktliste. */
export const recordSickness = (
  employeeId: string,
  start: string,
  end: string,
  confirmed: SicknessConflict[] | null,
) => invoke<SicknessResult>("record_sickness_command", { employeeId, start, end, confirmed })
