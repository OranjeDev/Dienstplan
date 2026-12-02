import { invoke } from "@tauri-apps/api/core"
import type { WorkbookSpec } from "../lib/scheduleWorkbook"

/** Speicherdialog und Schreiben im Backend; null = vom Benutzer abgebrochen. */
export const saveScheduleXlsx = (fileName: string, workbook: WorkbookSpec) =>
  invoke<string | null>("save_schedule_xlsx_command", { fileName, workbook })

export const saveSchedulePdf = (fileName: string, bytes: Uint8Array) =>
  invoke<string | null>("save_schedule_pdf_command", { fileName, bytes: Array.from(bytes) })
