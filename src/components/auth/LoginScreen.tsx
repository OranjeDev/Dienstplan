import { useRef, useState, type FormEvent } from "react"
import * as api from "../../api/auth"
import { displayError, manualCodeError } from "../../lib/authView"
import { createSingleFlight, MANUAL_CARD_FIELD } from "../../lib/cardInput"
import type { SessionView } from "../../types/auth"
import { useCardScan } from "./useCardScan"

type Props = {
  onLoggedIn: (session: SessionView) => void
}

type Attempt = { card: string; manual: boolean }

/**
 * Anmeldung per Mitarbeiter-Ausweis: über den Leser (tippt wie eine Tastatur)
 * oder durch Eingabe des Ausweis-Codes. Beide Wege nutzen denselben Aufruf; das
 * Backend prüft und entscheidet. Der Code wird verdeckt eingegeben, unverändert
 * weitergereicht und nach jedem Versuch verworfen.
 */
function LoginScreen({ onLoggedIn }: Props) {
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [code, setCode] = useState("")

  const login = async ({ card, manual }: Attempt) => {
    setBusy(true)
    setError(null)
    try {
      const session = await api.cardLogin(card)
      setCode("")
      onLoggedIn(session)
    } catch (cause) {
      // Auch nach Fehlern leeren: Reste dürfen sich nicht mit dem nächsten Lesen vermischen.
      setCode("")
      setError(manual ? manualCodeError(displayError(cause)) : displayError(cause))
    } finally {
      setBusy(false)
    }
  }

  // Eine gemeinsame Sperre: Leser und Eingabefeld lösen nie gleichzeitig Anmeldungen aus.
  const latestLogin = useRef(login)
  latestLogin.current = login
  const [submit] = useState(() => createSingleFlight<Attempt>((attempt) => latestLogin.current(attempt)))

  useCardScan(true, async (card) => {
    await submit({ card, manual: false })
  })

  const submitManual = (event: FormEvent) => {
    event.preventDefault()
    if (code !== "") void submit({ card: code, manual: true })
  }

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
        <form className="auth-form auth-manual" onSubmit={submitManual}>
          <div className="auth-field">
            <input
              {...{ [MANUAL_CARD_FIELD]: true }}
              type="password"
              value={code}
              onChange={(event) => setCode(event.target.value)}
              readOnly={busy}
              placeholder="Ausweis-Code eingeben"
              aria-label="Ausweis-Code"
              autoComplete="off"
              autoCapitalize="off"
              autoCorrect="off"
              spellCheck={false}
            />
          </div>
          <button className="primary-button auth-submit" type="submit" disabled={busy || code === ""}>
            Anmelden
          </button>
        </form>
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
