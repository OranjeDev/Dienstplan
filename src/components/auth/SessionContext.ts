import { createContext, useContext } from "react"
import type { SessionView } from "../../types/auth"

/**
 * Die angemeldete Person – nur zur Anzeige (Name, Rolle, Anzeigeberechtigungen).
 * Die Berechtigungsprüfung geschieht im Backend; ausgeblendete Schaltflächen
 * sind Komfort, keine Sicherheit.
 */
export const SessionContext = createContext<SessionView | null>(null)

export function useSession(): SessionView | null {
  return useContext(SessionContext)
}
