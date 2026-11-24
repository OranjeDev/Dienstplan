/**
 * Statusanzeige eines Freiwunsches im Prüfbericht (Phase 6, Schritt 9).
 *
 * Quelle der früheren Fehlanzeige „nicht erfüllt (, fixiert)“: Im
 * positionsbasierten Modell hat ein Wunsch keine Schichtart (`shift = null`),
 * der Text setzte sie aber ungeprüft in die Klammer ein. Jetzt werden nur
 * vorhandene, nicht leere Bestandteile angezeigt; ohne Zusatz entfällt die
 * Klammer vollständig.
 */
export type WishStatusInput = {
  fulfilled: boolean
  /** „fixiert“ | „Entwurf“ oder leer, falls nicht erfüllt */
  violatedBy?: string | null
  /** Schichtart (Übergangsmodell); im positionsbasierten Modell leer */
  shift?: string | null
}

/** „erfüllt“, „nicht erfüllt“, „nicht erfüllt (fixiert)“, „nicht erfüllt (Früh, Entwurf)“ */
export function wishStatusLabel(wish: WishStatusInput): string {
  if (wish.fulfilled) return "erfüllt"
  const details = [wish.shift, wish.violatedBy]
    .map((part) => (typeof part === "string" ? part.trim() : ""))
    .filter((part) => part.length > 0)
  return details.length > 0 ? `nicht erfüllt (${details.join(", ")})` : "nicht erfüllt"
}
