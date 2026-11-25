// Dienstplanfreigabe (Phase 7, Schritt 5). Spiegelt `scheduler::release` (serde camelCase).

import type { TeamQuality } from "./planning"

export type FindingLevel = "blocking" | "warning" | "info"

export type ReleaseFinding = {
  level: FindingLevel
  code: string
  message: string
  employeeId: string | null
  date: string | null
}

export type ReleaseSource = "draft" | "plan"

export type ReleaseState = "entwurf" | "pruefbereit" | "veraltet" | "freigegeben" | "zurueckgezogen" | "verworfen"

export type ReleaseCoverage = {
  required: number
  filled: number
  open: number
  ratePercent: number
}

export type ReleaseCheck = {
  source: ReleaseSource
  year: number
  month: number
  draftId: string | null
  planningModel: number
  state: ReleaseState
  canRelease: boolean
  blocking: ReleaseFinding[]
  warnings: ReleaseFinding[]
  infos: ReleaseFinding[]
  coverage: ReleaseCoverage
  quality: TeamQuality | null
  duties: number
  employeesInPlan: number
  checkedAt: string
  fingerprint: string
}

export type ReleaseRecord = {
  id: string
  year: number
  month: number
  version: number
  status: "freigegeben" | "zurückgezogen"
  source: ReleaseSource
  draftId: string | null
  planningModel: number
  fingerprint: string
  contentHash: string
  previousReleaseId: string | null
  approvedBy: string
  approvedAt: string
  withdrawnBy: string | null
  /** Rolle zum Zeitpunkt der Aktion (nur bei verifizierter Identität) */
  approvedByRole: string | null
  withdrawnByRole: string | null
  /** false: Historischer Eintrag – ursprüngliche Identität nicht verifiziert */
  identityVerified: boolean
  withdrawnAt: string | null
  withdrawReason: string | null
  duties: number
  check: ReleaseCheck | null
}

export type ReleaseEvent = {
  releaseId: string
  version: number
  kind: "freigegeben" | "zurückgezogen"
  actor: string
  actorRole: string | null
  identityVerified: boolean
  note: string
  occurredAt: string
}

export type ImpactItem = {
  kind: "missing" | "changed" | "extra" | "permission" | "inactive" | "vacation"
  employeeId: string
  employeeName: string
  date: string | null
  message: string
}

export type MonthReleases = {
  year: number
  month: number
  locked: boolean
  active: ReleaseRecord | null
  history: ReleaseRecord[]
  events: ReleaseEvent[]
  impact: ImpactItem[]
}

export type ReleaseOutcome = {
  outcome: "released" | "rejected"
  message: string
  check: ReleaseCheck
  release: ReleaseRecord | null
}
