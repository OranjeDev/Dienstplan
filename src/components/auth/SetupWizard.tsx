import { useRef, useState } from "react"
import * as api from "../../api/auth"
import { displayError, recoveryFileContent, recoveryGroups } from "../../lib/authView"
import type { SessionView, SetupChallenge } from "../../types/auth"
import PasswordFields from "./PasswordFields"

type Props = {
  minPasswordLength: number
  onDone: (session: SessionView) => void
}

/**
 * Ersteinrichtung: Objektleiter anlegen, Wiederherstellungsschlüssel einmalig
 * anzeigen und Aufbewahrung bestätigen lassen. Erst nach der Bestätigung wird
 * etwas gespeichert. Der Schlüssel liegt nur im Arbeitsspeicher dieses
 * Dialogs, nie in localStorage oder sessionStorage.
 */
function SetupWizard({ minPasswordLength, onDone }: Props) {
  const [username, setUsername] = useState("")
  const [password, setPassword] = useState("")
  const [confirm, setConfirm] = useState("")
  const [challenge, setChallenge] = useState<SetupChallenge | null>(null)
  const [answers, setAnswers] = useState<string[]>(["", "", ""])
  const [fileRisk, setFileRisk] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [copied, setCopied] = useState(false)
  const clearTimer = useRef<number | null>(null)

  const begin = async () => {
    setBusy(true)
    setError(null)
    try {
      setChallenge(await api.beginSetup(username, password, confirm))
      setPassword("")
      setConfirm("")
    } catch (cause) {
      setError(displayError(cause))
    } finally {
      setBusy(false)
    }
  }

  const complete = async () => {
    setBusy(true)
    setError(null)
    try {
      const session = await api.completeSetup(answers)
      setChallenge(null)
      onDone(session)
    } catch (cause) {
      setError(displayError(cause))
    } finally {
      setBusy(false)
    }
  }

  const copyKey = async () => {
    if (!challenge) return
    try {
      await navigator.clipboard.writeText(challenge.recoveryKey)
      setCopied(true)
      // Die Zwischenablage ist nicht geschützt: nach 60 Sekunden wird sie geleert.
      if (clearTimer.current != null) window.clearTimeout(clearTimer.current)
      clearTimer.current = window.setTimeout(() => {
        void navigator.clipboard.writeText("").catch(() => undefined)
        setCopied(false)
      }, 60_000)
    } catch {
      setError("Das Kopieren in die Zwischenablage ist nicht möglich. Bitte den Schlüssel abschreiben.")
    }
  }

  const saveFile = () => {
    if (!challenge) return
    const text = recoveryFileContent(challenge.recoveryKey, new Date().toLocaleDateString("de-DE"))
    const url = URL.createObjectURL(new Blob([text], { type: "text/plain;charset=utf-8" }))
    const link = document.createElement("a")
    link.href = url
    link.download = "dienstplan-wiederherstellungsschluessel.txt"
    link.click()
    window.setTimeout(() => URL.revokeObjectURL(url), 1000)
  }

  if (!challenge) {
    return (
      <main className="auth-page">
        <form
          className="auth-card"
          onSubmit={(event) => {
            event.preventDefault()
            void begin()
          }}
        >
          <div className="auth-brand">
            <h1>Ersteinrichtung</h1>
            <p>Objektleiter-Konto anlegen</p>
          </div>
          <p className="auth-text">
            Der Objektleiter besitzt alle Berechtigungen. Es gibt keine Standardpasswörter und keine Hintertür: Wer das
            Passwort und den Wiederherstellungsschlüssel verliert, kann nicht mehr auf das Konto zugreifen.
          </p>
          <label className="auth-field">
            Benutzername
            <input value={username} onChange={(event) => setUsername(event.target.value)} maxLength={40} autoFocus />
          </label>
          <PasswordFields
            username={username}
            password={password}
            confirm={confirm}
            onPassword={setPassword}
            onConfirm={setConfirm}
            min={minPasswordLength}
          />
          {error && (
            <p className="auth-error" role="alert">
              {error}
            </p>
          )}
          <button className="primary-button auth-submit" type="submit" disabled={busy || username.trim() === "" || password.length === 0}>
            {busy ? "Bitte warten …" : "Weiter"}
          </button>
        </form>
      </main>
    )
  }

  const groups = recoveryGroups(challenge.recoveryKey)
  return (
    <main className="auth-page">
      <form
        className="auth-card auth-wide"
        onSubmit={(event) => {
          event.preventDefault()
          void complete()
        }}
      >
        <div className="auth-brand">
          <h1>Wiederherstellungsschlüssel</h1>
          <p>Wird nur jetzt einmal angezeigt</p>
        </div>
        <p className="auth-text">
          Mit diesem Schlüssel können Sie das Objektleiter-Passwort zurücksetzen, falls Sie es vergessen. <strong>Ohne Passwort
          und ohne diesen Schlüssel sind die Zugangsdaten verloren.</strong> Bewahren Sie ihn getrennt vom Rechner auf (z. B. ausgedruckt).
        </p>
        <div className="auth-key" aria-label="Wiederherstellungsschlüssel">
          {groups.map((group, index) => (
            <span key={index}>{group}</span>
          ))}
        </div>
        <div className="auth-actions">
          <button type="button" className="secondary-button" onClick={() => void copyKey()}>
            {copied ? "Kopiert (wird in 60 s geleert)" : "In Zwischenablage kopieren"}
          </button>
        </div>
        <details className="auth-details">
          <summary>Optional: als Textdatei speichern (unverschlüsselt)</summary>
          <p className="auth-warning">
            Sicherheitsrisiko: Die Datei enthält den Schlüssel im Klartext. Wer sie findet, kann zusammen mit der Datenbank das
            Objektleiter-Passwort zurücksetzen. Speichern Sie sie nur auf einem getrennten, sicheren Datenträger und nicht im
            Programmordner oder in einer Cloud.
          </p>
          <label className="auth-check">
            <input type="checkbox" checked={fileRisk} onChange={(event) => setFileRisk(event.target.checked)} />
            Ich kenne das Risiko und möchte die Datei trotzdem speichern.
          </label>
          <button type="button" className="secondary-button" disabled={!fileRisk} onClick={saveFile}>
            Datei speichern …
          </button>
        </details>
        <p className="auth-text">
          Zur Bestätigung, dass Sie den Schlüssel aufbewahrt haben, geben Sie bitte diese Gruppen ein:
        </p>
        <div className="auth-answers">
          {challenge.challengePositions.map((position, index) => (
            <label className="auth-field" key={position}>
              Gruppe {position}
              <input
                value={answers[index]}
                onChange={(event) => setAnswers((current) => current.map((value, i) => (i === index ? event.target.value : value)))}
                autoComplete="off"
                spellCheck={false}
                maxLength={8}
                className="auth-mono"
              />
            </label>
          ))}
        </div>
        {error && (
          <p className="auth-error" role="alert">
            {error}
          </p>
        )}
        <button className="primary-button auth-submit" type="submit" disabled={busy || answers.some((a) => a.trim() === "")}>
          {busy ? "Bitte warten …" : "Einrichtung abschließen"}
        </button>
      </form>
    </main>
  )
}

export default SetupWizard
