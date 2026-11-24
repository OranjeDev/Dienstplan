/**
 * Einheitliche Reihenfolge der Mitarbeiter im Dashboard (Dienstplanansicht):
 * aufsteigend nach Familienname, bei Gleichheit nach Vorname, zuletzt nach ID
 * (damit die Reihenfolge deterministisch bleibt). Deutsche Sortierung:
 * Umlaute werden wie ihre Grundbuchstaben einsortiert (ä = a), Groß-/
 * Kleinschreibung bestimmt nur bei sonst gleichen Namen die Reihenfolge.
 * Es wird nichts gespeichert – die Sortierung gilt bei jedem Laden.
 */
export type SortableEmployee = {
  id: string
  firstName: string
  lastName: string
}

const collator = new Intl.Collator("de-DE", { sensitivity: "variant", numeric: true })

const clean = (value: string | null | undefined) => (value ?? "").trim()

export function compareEmployees(a: SortableEmployee, b: SortableEmployee): number {
  return (
    collator.compare(clean(a.lastName), clean(b.lastName)) ||
    collator.compare(clean(a.firstName), clean(b.firstName)) ||
    collator.compare(a.id, b.id)
  )
}

/** Sortierte Kopie; die übergebene Liste bleibt unverändert. */
export function sortEmployeesByName<T extends SortableEmployee>(employees: readonly T[]): T[] {
  return [...employees].sort(compareEmployees)
}
