import { invoke } from "@tauri-apps/api/core"
import type { MonthReleases, ReleaseCheck, ReleaseOutcome } from "../types/release"

export const getMonthReleases = (year: number, month: number) =>
  invoke<MonthReleases>("get_month_releases_command", { year, month })

/** Reine Auswertung des Entwurfs – schreibt nichts. */
export const checkDraftRelease = (draftId: string) => invoke<ReleaseCheck>("check_draft_release_command", { draftId })

/** Prüft erneut, übernimmt und sperrt in einer Transaktion. */
export const approveDraftRelease = (draftId: string, approver: string, confirmed: boolean) =>
  invoke<ReleaseOutcome>("approve_draft_release_command", { draftId, approver, confirmed })

export const checkPlanRelease = (year: number, month: number) =>
  invoke<ReleaseCheck>("check_plan_release_command", { year, month })

export const approvePlanRelease = (year: number, month: number, approver: string, confirmed: boolean) =>
  invoke<ReleaseOutcome>("approve_plan_release_command", { year, month, approver, confirmed })

export const withdrawRelease = (releaseId: string, actor: string, reason: string, confirmed: boolean) =>
  invoke<MonthReleases>("withdraw_release_command", { releaseId, actor, reason, confirmed })
