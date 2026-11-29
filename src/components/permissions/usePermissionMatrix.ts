import { useCallback, useEffect, useState } from "react"
import * as api from "../../api/permissions"
import type { PermissionMatrix } from "../../types/catalog"

export type SaveState =
  | { kind: "idle" }
  | { kind: "saving" }
  | { kind: "saved"; at: Date }
  | { kind: "error"; message: string }

/**
 * Lädt die Berechtigungsmatrix und speichert einzelne Ja/Nein-Änderungen
 * sofort in SQLite. Genutzt von Mitarbeiterliste und Positionsfreigaben.
 */
export function usePermissionMatrix() {
  const [matrix, setMatrix] = useState<PermissionMatrix | null>(null)
  const [loadError, setLoadError] = useState("")
  const [pending, setPending] = useState<Set<string>>(new Set())
  const [saveState, setSaveState] = useState<SaveState>({ kind: "idle" })

  const reload = useCallback(async () => {
    try {
      setMatrix(await api.getPermissionMatrix())
      setLoadError("")
    } catch (error) {
      setLoadError(String(error))
    }
  }, [])

  useEffect(() => {
    void reload()
  }, [reload])

  const toggle = useCallback(async (employeeId: string, positionId: string, allowed: boolean) => {
    const key = `${employeeId}|${positionId}`
    setPending((current) => new Set(current).add(key))
    setSaveState({ kind: "saving" })
    try {
      setMatrix(await api.setPermission({ employeeId, positionId, allowed }))
      setSaveState({ kind: "saved", at: new Date() })
    } catch (error) {
      setSaveState({ kind: "error", message: String(error) })
    } finally {
      setPending((current) => {
        const next = new Set(current)
        next.delete(key)
        return next
      })
    }
  }, [])

  const isPending = (employeeId: string, positionId: string) => pending.has(`${employeeId}|${positionId}`)

  return { matrix, loadError, reload, toggle, isPending, saveState, busy: pending.size > 0 }
}

export function saveStateLabel(state: SaveState) {
  switch (state.kind) {
    case "idle":
      return "Änderungen werden sofort gespeichert."
    case "saving":
      return "Speichert …"
    case "saved":
      return `Alle Änderungen gespeichert (${state.at.toLocaleTimeString("de-DE", { hour: "2-digit", minute: "2-digit", second: "2-digit" })}).`
    case "error":
      return `Nicht gespeichert: ${state.message}`
  }
}
