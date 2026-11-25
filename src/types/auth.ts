// Anmeldung und Benutzerverwaltung (Phase 7 / Schritt 6, Phase 1).
// Das Frontend erhält nur Anzeigeinformationen: keinen Sitzungstoken, keinen
// Schlüssel, keine Passwörter. Maßgeblich ist immer die Prüfung im Backend.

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
  mustChangePassword: boolean
}

export type AccountHint = {
  username: string
  role: Role
  roleLabel: string
}

export type AuthStatus = {
  setupRequired: boolean
  session: SessionView | null
  accounts: AccountHint[]
  minPasswordLength: number
}

export type SetupChallenge = {
  /** Wird nur einmal ausgegeben. */
  recoveryKey: string
  /** 1-basierte Positionen der Gruppen, die zur Bestätigung abgefragt werden */
  challengePositions: number[]
}

export type UserRecord = {
  id: string
  username: string
  role: Role
  active: boolean
  mustChangePassword: boolean
  createdAt: string
  lastLoginAt: string | null
  passwordChangedAt: string | null
}
