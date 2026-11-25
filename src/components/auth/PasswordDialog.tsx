import { useState } from "react"
import * as api from "../../api/auth"
import { displayError } from "../../lib/authView"
import ConfirmDialog from "../generator/ConfirmDialog"
import PasswordFields from "./PasswordFields"

type Props = {
  username: string
  minPasswordLength: number
  /** Erzwungene Änderung (Einmalpasswort): kein Abbrechen. */
  forced?: boolean
  onChanged: () => void
  onCancel?: () => void
}

/** Eigenes Passwort ändern (beide Rollen). */
function PasswordDialog({ username, minPasswordLength, forced = false, onChanged, onCancel }: Props) {
  const [oldPassword, setOldPassword] = useState("")
  const [password, setPassword] = useState("")
  const [confirm, setConfirm] = useState("")
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const submit = async () => {
    setBusy(true)
    setError(null)
    try {
      await api.changePassword(oldPassword, password, confirm)
      setOldPassword("")
      setPassword("")
      setConfirm("")
      onChanged()
    } catch (cause) {
      setError(displayError(cause))
    } finally {
      setBusy(false)
    }
  }

  return (
    <ConfirmDialog
      title={forced ? "Neues Passwort festlegen" : "Passwort ändern"}
      eyebrow="KONTO"
      confirmLabel="Passwort ändern"
      confirmDisabled={oldPassword.length === 0 || password.length === 0}
      busy={busy}
      onConfirm={() => void submit()}
      onCancel={() => (forced ? undefined : onCancel?.())}
    >
      {forced && (
        <p>Ihr Passwort wurde zurückgesetzt. Bitte legen Sie jetzt ein eigenes Passwort fest, bevor Sie weiterarbeiten.</p>
      )}
      <label className="auth-field">
        Bisheriges Passwort
        <input type="password" value={oldPassword} autoComplete="current-password" onChange={(event) => setOldPassword(event.target.value)} />
      </label>
      <PasswordFields
        username={username}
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
    </ConfirmDialog>
  )
}

export default PasswordDialog
