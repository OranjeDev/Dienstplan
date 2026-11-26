// Anmeldung per Mitarbeiter-Ausweis. Das Frontend erhält nur Anzeigeinformationen;
// Identität, Rolle und Berechtigungen bestimmt allein das Backend.

export type Role = "objektleiter" | "dienstplanverantwortlicher"

export type Permissions = {
  plan: boolean
  release: boolean
  manageUsers: boolean
  security: boolean
}

export type SessionView = {
  userId: string
  username: string
  role: Role
  roleLabel: string
  permissions: Permissions
}

export type AuthStatus = {
  session: SessionView | null
  /** Nur für den Warnhinweis; entschieden wird im Backend. */
  testMode: boolean
  /** Keine Objektleiter-Karte registriert: Erstzugang anbieten. */
  enrollmentRequired: boolean
  /** Datenbank fehlt oder ist beschädigt: alles gesperrt. */
  startupError: string | null
}

export type FlowStage = "stepUp" | "firstScan" | "secondScan" | "confirmRecovery" | "done"

export type FlowView = {
  stage: FlowStage
  mismatch: boolean
  /** Nur einmal, beim Erstzugang nach dem zweiten Einlesen */
  recoveryKey: string | null
  challengePositions: number[]
}

export type CardChange = { kind: "add" } | { kind: "replace"; cardRecordId: string } | { kind: "revoke"; cardRecordId: string }

export type CardRecord = {
  id: string
  active: boolean
  createdAt: string
  revokedAt: string | null
  revokeReason: string
}
