import { useState } from "react"
import * as api from "../../api/auth"
import { displayError } from "../../lib/authView"
import type { AccountHint, SessionView } from "../../types/auth"
import PasswordFields from "./PasswordFields"

type Props = {
  accounts: AccountHint[]
  minPasswordLength: number
  onLoggedIn: (session: SessionView) => void
}

/** Lokale Anmeldung. Es gibt keinen Server und keine externe Anmeldung. */
function LoginScreen({ accounts, minPasswordLength, onLoggedIn }: Props) {
  const [username, setUsername] = useState(accounts[0]?.username ?? "")
  const [password, setPassword] = useState("")
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [notice, setNotice] = useState<string | null>(null)
  const [recovering, setRecovering] = useState(false)

  const submit = async () => {
    setBusy(true)
    setError(null)
    try {
      const session = await api.login(username, password)
      setPassword("")
      onLoggedIn(session)
    } catch (cause) {
      setPassword("")
      setError(displayError(cause))
    } finally {
      setBusy(false)
    }
  }

  if (recovering) {
    return (
      <RecoveryForm
        minPasswordLength={minPasswordLength}
        onDone={() => {
          setRecovering(false)
          setNotice("Das Objektleiter-Passwort wurde neu gesetzt. Bitte jetzt anmelden.")
        }}
        onCancel={() => setRecovering(false)}
      />
    )
  }

  return (
    <main className="auth-page">
      <form
        className="auth-card"
        onSubmit={(event) => {
          event.preventDefault()
          void submit()
        }}
      >
        <div className="auth-brand">
          <span className="brand-logo" aria-hidden="true">
            ▦
          </span>
          <h1>Dienstplan</h1>
          <p>Lokale Anmeldung</p>
        </div>
        {accounts.length > 0 ? (
          <label className="auth-field">
            Benutzer
            <select value={username} onChange={(event) => setUsername(event.target.value)}>
              {accounts.map((account) => (
                <option key={account.username} value={account.username}>
                  {account.username} – {account.roleLabel}
                </option>
              ))}
            </select>
          </label>
        ) : (
          <label className="auth-field">
            Benutzername
            <input value={username} onChange={(event) => setUsername(event.target.value)} autoComplete="username" />
          </label>
        )}
        <label className="auth-field">
          Passwort
          <input
            type="password"
            value={password}
            autoComplete="current-password"
            autoFocus
            onChange={(event) => setPassword(event.target.value)}
          />
        </label>
        {notice && <p className="auth-notice">{notice}</p>}
        {error && (
          <p className="auth-error" role="alert">
            {error}
          </p>
        )}
        <button className="primary-button auth-submit" type="submit" disabled={busy || password.length === 0 || username.trim() === ""}>
          {busy ? "Anmeldung läuft …" : "Anmelden"}
        </button>
        <button
          className="auth-link"
          type="button"
          onClick={() => {
            setNotice(null)
            setError(null)
            setRecovering(true)
          }}
        >
          Passwort vergessen (Objektleiter)
        </button>
      </form>
    </main>
  )
}

function RecoveryForm({
  minPasswordLength,
  onDone,
  onCancel,
}: {
  minPasswordLength: number
  onDone: () => void
  onCancel: () => void
}) {
  const [key, setKey] = useState("")
  const [password, setPassword] = useState("")
  const [confirm, setConfirm] = useState("")
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const submit = async () => {
    setBusy(true)
    setError(null)
    try {
      await api.recover(key, password, confirm)
      setKey("")
      setPassword("")
      setConfirm("")
      onDone()
    } catch (cause) {
      setError(displayError(cause))
    } finally {
      setBusy(false)
    }
  }

  return (
    <main className="auth-page">
      <form
        className="auth-card"
        onSubmit={(event) => {
          event.preventDefault()
          void submit()
        }}
      >
        <div className="auth-brand">
          <h1>Passwort zurücksetzen</h1>
          <p>Mit dem Wiederherstellungsschlüssel des Objektleiters</p>
        </div>
        <label className="auth-field">
          Wiederherstellungsschlüssel
          <input
            value={key}
            onChange={(event) => setKey(event.target.value)}
            autoComplete="off"
            spellCheck={false}
            autoFocus
            className="auth-mono"
          />
        </label>
        <PasswordFields
          username=""
          password={password}
          confirm={confirm}
          onPassword={setPassword}
          onConfirm={setConfirm}
          min={minPasswordLength}
          label="Neues Passwort"
        />
        {error && (
          <p className="auth-error" role="alert">
            {error}
          </p>
        )}
        <button className="primary-button auth-submit" type="submit" disabled={busy || key.trim() === "" || password.length === 0}>
          {busy ? "Bitte warten …" : "Passwort neu setzen"}
        </button>
        <button className="auth-link" type="button" onClick={onCancel}>
          Zurück zur Anmeldung
        </button>
      </form>
    </main>
  )
}

export default LoginScreen
