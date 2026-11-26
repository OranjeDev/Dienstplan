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
}
