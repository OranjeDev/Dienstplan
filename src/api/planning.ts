import { Channel, invoke } from "@tauri-apps/api/core"
import type {
  ApplyResult,
  DraftDetail,
  DraftReport,
  DraftSummary,
  FeasibilityReport,
  GenerationProgress,
  PositionDraftChange,
  ShiftKind,
} from "../types/planning"

export function checkFeasibility(year: number, month: number) {
  return invoke<FeasibilityReport>("check_planning_feasibility_command", {
    year,
    month,
  })
}

/** Erzeugt immer einen zusätzlichen Entwurf; der Dienstplan bleibt unverändert. */
/**
 * Erzeugt immer einen zusätzlichen Entwurf; der Dienstplan bleibt unverändert.
 * `planningModel`: 2 = positionsbasiert, 3 = Übergang (Schichttypen).
 */
export function generateDraft(
  year: number,
  month: number,
  planningModel: number,
  onProgress: (progress: GenerationProgress) => void,
) {
  const channel = new Channel<GenerationProgress>()
  channel.onmessage = onProgress
  return invoke<DraftDetail>("generate_schedule_draft_command", {
    year,
    month,
    planningModel,
    onProgress: channel,
  })
}

/** Manuelle Änderungen an einem positionsbasierten Entwurf (atomar, mit Prüfung). */
export function updatePositionDraft(draftId: string, changes: PositionDraftChange[]) {
  return invoke<DraftDetail>("update_position_draft_command", { draftId, changes })
}

export function listDrafts(year: number, month: number) {
  return invoke<DraftSummary[]>("list_schedule_drafts_command", { year, month })
}

export function getDraft(draftId: string) {
  return invoke<DraftDetail>("get_schedule_draft_command", { draftId })
}

/** `shiftType = null` entfernt den Entwurfsdienst. */
export function updateDraftAssignment(
  draftId: string,
  employeeId: string,
  date: string,
  shiftType: ShiftKind | null,
) {
  return invoke<DraftDetail>("update_draft_assignment_command", {
    draftId,
    employeeId,
    date,
    shiftType,
  })
}

export function validateDraft(draftId: string) {
  return invoke<DraftReport>("validate_schedule_draft_command", { draftId })
}

/** „Erneut prüfen“ gegen die aktuellen Ausgangsdaten. */
export function revalidateDraft(draftId: string) {
  return invoke<DraftDetail>("revalidate_schedule_draft_command", { draftId })
}

export function applyDraft(draftId: string, acknowledgedIncomplete: boolean) {
  return invoke<ApplyResult>("apply_schedule_draft_command", {
    draftId,
    acknowledgedIncomplete,
  })
}

export function discardDraft(draftId: string) {
  return invoke<DraftSummary>("discard_schedule_draft_command", { draftId })
}

export function deleteDraft(draftId: string) {
  return invoke<void>("delete_schedule_draft_command", { draftId })
}
