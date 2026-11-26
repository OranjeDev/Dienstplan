import { useEffect, useRef } from "react"
import { createCardCollector, createSingleFlight, isManualCardField } from "../../lib/cardInput"

/**
 * Erfasst Kartenübertragungen, solange `active` gesetzt ist. Je Übertragung
 * genau ein Aufruf; während eines Aufrufs werden weitere Lesungen verworfen.
 */
export function useCardScan(active: boolean, onCard: (card: string) => Promise<void>) {
  const handler = useRef(onCard)
  handler.current = onCard

  useEffect(() => {
    if (!active) return
    const collector = createCardCollector()
    const submit = createSingleFlight<string>((card) => handler.current(card))
    const onKeyDown = (event: KeyboardEvent) => {
      // Tasten im Code-Feld gehören dem Feld (auch die eines Lesers: Enter sendet es ab).
      if (isManualCardField(event.target)) {
        collector.reset()
        return
      }
      const { card, consumed } = collector.push(event, Date.now())
      if (consumed) event.preventDefault()
      if (card !== null) void submit(card)
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [active])
}
