import { useEffect, useState } from "react"
import * as api from "../../api/auth"
import { createCardCollector, createSingleFlight } from "../../lib/cardInput"
import { displayError } from "../../lib/authView"
import type { SessionView } from "../../types/auth"

type Props = {
  onLoggedIn: (session: SessionView) => void
}

/**
 * Anmeldung ausschließlich per Mitarbeiter-Ausweis. Der Leser tippt wie eine
 * Tastatur; erfasst wird nur, solange dieser Bildschirm sichtbar ist. Es gibt
 * keine Eingabefelder. Die Kennung wird weder angezeigt noch gespeichert.
 */
function LoginScreen({ onLoggedIn }: Props) {
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    const collector = createCardCollector()
    const submit = createSingleFlight<string>(async (card) => {
      setBusy(true)
      setError(null)
      try {
        onLoggedIn(await api.cardLogin(card))
      } catch (cause) {
        setError(displayError(cause))
      } finally {
        setBusy(false)
      }
    })
    const onKeyDown = (event: KeyboardEvent) => {
      const { card, consumed } = collector.push(event, Date.now())
      if (consumed) event.preventDefault()
      if (card !== null) void submit(card)
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [onLoggedIn])

  return (
    <main className="auth-page">
      <div className="auth-card">
        <div className="auth-brand">
          <span className="brand-logo" aria-hidden="true">
            ▦
          </span>
          <h1>Dienstplan</h1>
          <p>Anmeldung mit Mitarbeiter-Ausweis</p>
        </div>
        <p className="auth-prompt" role="status">
          {busy ? "Ausweis wird geprüft …" : "Bitte den Ausweis an den Leser halten."}
        </p>
        {error && (
          <p className="auth-error" role="alert">
            {error}
          </p>
        )}
      </div>
    </main>
  )
}

export default LoginScreen
