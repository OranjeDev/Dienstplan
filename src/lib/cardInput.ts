// Erkennung einer vollständigen Kartenübertragung eines Ausweislesers, der sich
// wie eine Tastatur verhält (z. B. WaveID/pcProx). Ausführen: npm run test:ui
//
// Eine Übertragung gilt nur, wenn sie
//   - ausschließlich aus erlaubten Zeichen (0-9, A-Z, a-z) besteht,
//   - zwischen MIN und MAX Zeichen lang ist und
//   - mit dem Abschlusszeichen **Enter** endet (Leser entsprechend einstellen).
// Die Pausenzeit verwirft nur liegen gebliebene Bruchstücke; sie ist **keine**
// Sicherheitsmaßnahme. Die Oberfläche bewertet die Kennung nicht, sie reicht sie
// unverändert an das Backend weiter, das allein über die Anmeldung entscheidet.

export const CARD_MIN_LENGTH = 4
export const CARD_MAX_LENGTH = 64
/** Längste Pause zwischen zwei Zeichen derselben Übertragung. */
export const CARD_IDLE_RESET_MS = 2000

/** Markiert das Feld zur manuellen Eingabe des Ausweis-Codes. */
export const MANUAL_CARD_FIELD = "data-manual-card"

/** true, wenn ein Tastendruck dem manuellen Eingabefeld gilt. */
export function isManualCardField(target: unknown): boolean {
  const element = target as { hasAttribute?: (name: string) => boolean } | null
  return typeof element?.hasAttribute === "function" && element.hasAttribute(MANUAL_CARD_FIELD)
}

export type CardKey = {
  key: string
  ctrlKey?: boolean
  altKey?: boolean
  metaKey?: boolean
  repeat?: boolean
}

export type CardKeyResult = {
  /** Vollständige Kennung, wenn mit diesem Tastendruck eine Übertragung endet. */
  card: string | null
  /** true: Der Tastendruck gehört zur Erfassung und soll nichts anderes auslösen. */
  consumed: boolean
}

export function createCardCollector() {
  let buffer = ""
  /** Übertragung enthielt Unerlaubtes oder war zu lang: bis zum Abschluss verwerfen. */
  let poisoned = false
  let lastAt = 0

  const reset = () => {
    buffer = ""
    poisoned = false
  }

  return {
    reset,
    push(event: CardKey, now: number): CardKeyResult {
      const ignored = { card: null, consumed: false }
      // Tastenkombinationen (Strg, Alt, Windows) sind nie Teil einer Karte.
      if (event.ctrlKey || event.altKey || event.metaKey) return ignored
      if (event.key === "Shift" || event.key === "CapsLock") return ignored

      if (buffer.length > 0 || poisoned) {
        if (now - lastAt > CARD_IDLE_RESET_MS) reset()
      }

      if (event.key === "Enter") {
        const card = !poisoned && !event.repeat && buffer.length >= CARD_MIN_LENGTH ? buffer : null
        reset()
        return { card, consumed: true }
      }

      if (event.key.length !== 1) return ignored

      lastAt = now
      // Eine gedrückt gehaltene Taste erzeugt Wiederholungen: keine Kartenübertragung.
      if (event.repeat || !/^[0-9A-Za-z]$/.test(event.key) || buffer.length >= CARD_MAX_LENGTH) {
        poisoned = true
        return { card: null, consumed: true }
      }
      buffer += event.key
      return { card: null, consumed: true }
    },
  }
}

/**
 * Sorgt dafür, dass eine Kartenübertragung höchstens **einen** Anmeldeaufruf
 * auslöst und während eines laufenden Aufrufs keine weiteren entstehen.
 */
export function createSingleFlight<T>(run: (value: T) => Promise<void>) {
  let busy = false
  return async (value: T): Promise<boolean> => {
    if (busy) return false
    busy = true
    try {
      await run(value)
    } finally {
      busy = false
    }
    return true
  }
}
