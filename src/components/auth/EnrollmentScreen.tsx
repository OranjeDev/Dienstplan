import { useEffect, useState } from "react"
import * as api from "../../api/auth"
import { displayError, scanPrompt } from "../../lib/authView"
import type { FlowView } from "../../types/auth"
import { useCardScan } from "./useCardScan"

type Props = {
  onDone: () => void
}

/**
 * Erstzugang: einmalig das frühere Objektleiter-Passwort, dann die Karte zweimal,
 * dann den neuen Wiederherstellungsschlüssel aufbewahren und bestätigen. Die
 * Prüfungen laufen im Backend; Passwort und Schlüssel werden hier nicht
 * gespeichert.
 */
function EnrollmentScreen({ onDone }: Props) {
  const [password, setPassword] = useState("")
  const [flow, setFlow] = useState<FlowView | null>(null)
  const [answers, setAnswers] = useState<string[]>(["", "", ""])
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [done, setDone] = useState(false)

  useEffect(() => () => void api.enrollmentCancel().catch(() => undefined), [])

  const scanning = flow?.stage === "firstScan" || flow?.stage === "secondScan"
  useCardScan(scanning, async (card) => {
    setError(null)
    try {
      setFlow(await api.enrollmentScan(card))
    } catch (cause) {
      setError(displayError(cause))
    }
  })

  const run = async (task: () => Promise<void>) => {
    setBusy(true)
    setError(null)
    try {
      await task()
    } catch (cause) {
      setError(displayError(cause))
    } finally {
      setBusy(false)
    }
  }

  const begin = () =>
    run(async () => {
      try {
        setFlow(await api.enrollmentBegin(password))
      } finally {
        setPassword("")
      }
    })

  const confirm = () =>
    run(async () => {
      await api.enrollmentConfirm(answers)
      setFlow(null)
      setAnswers(["", "", ""])
      setDone(true)
    })

  const restart = () => {
    void api.enrollmentCancel().catch(() => undefined)
    setFlow(null)
    setAnswers(["", "", ""])
    setError(null)
  }

  return (
    <main className="auth-page">
      <form
        className="auth-card auth-wide"
        onSubmit={(event) => {
          event.preventDefault()
          if (flow?.stage === "confirmRecovery") void confirm()
          else if (!flow) void begin()
        }}
      >
        <div className="auth-brand">
          <h1>Erstzugang Objektleiter</h1>
          <p>Einmalige Registrierung Ihrer Karte</p>
        </div>

        {done ? (
          <>
            <p className="auth-notice">Die Karte ist registriert. Der Erstzugang ist jetzt geschlossen.</p>
            <button className="primary-button auth-submit" type="button" onClick={onDone}>
              Zur Anmeldung mit der Karte
            </button>
          </>
        ) : !flow ? (
          <>
            <p className="auth-text">
              Geben Sie einmalig Ihr bisheriges Objektleiter-Passwort ein. Danach meldet nur noch die Karte an.
            </p>
            <label className="auth-field">
              Bisheriges Passwort
              <input
                type="password"
                value={password}
                autoComplete="off"
                autoFocus
                onChange={(event) => setPassword(event.target.value)}
              />
            </label>
            <button className="primary-button auth-submit" type="submit" disabled={busy || password.length === 0}>
              {busy ? "Passwort wird geprüft …" : "Weiter"}
            </button>
          </>
        ) : scanning ? (
          <>
            {flow.mismatch && <p className="auth-warning">Die beiden Lesungen waren nicht gleich. Bitte von vorn.</p>}
            <p className="auth-prompt" role="status">
              {scanPrompt(flow.stage)}
            </p>
          </>
        ) : (
          <>
            <p className="auth-text">
              Neuer Wiederherstellungsschlüssel. Er wird <strong>nur jetzt</strong> angezeigt. Bitte ausdrucken oder
              abschreiben und getrennt vom Rechner aufbewahren.
            </p>
            <div className="auth-key" aria-label="Wiederherstellungsschlüssel">
              {(flow.recoveryKey ?? "").split("-").map((group, index) => (
                <span key={index}>{group}</span>
              ))}
            </div>
            <p className="auth-text">Zur Bestätigung der Aufbewahrung geben Sie bitte diese Gruppen ein:</p>
            <div className="auth-answers">
              {flow.challengePositions.map((position, index) => (
                <label className="auth-field" key={position}>
                  Gruppe {position}
                  <input
                    value={answers[index]}
                    onChange={(event) =>
                      setAnswers((current) => current.map((value, i) => (i === index ? event.target.value : value)))
                    }
                    autoComplete="off"
                    spellCheck={false}
                    maxLength={8}
                    className="auth-mono"
                  />
                </label>
              ))}
            </div>
            <button className="primary-button auth-submit" type="submit" disabled={busy || answers.some((a) => a.trim() === "")}>
              Schlüssel ist aufbewahrt – Karte registrieren
            </button>
          </>
        )}

        {error && (
          <p className="auth-error" role="alert">
            {error}
          </p>
        )}
        {flow && !done && (
          <button className="auth-link" type="button" onClick={restart}>
            Abbrechen und neu beginnen
          </button>
        )}
      </form>
    </main>
  )
}

export default EnrollmentScreen
