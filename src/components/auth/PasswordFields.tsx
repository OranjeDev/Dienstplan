import { passwordProblem } from "../../lib/authView"

type Props = {
  username: string
  password: string
  confirm: string
  onPassword: (value: string) => void
  onConfirm: (value: string) => void
  min: number
  label?: string
  /** Fokus auf das erste Feld beim Öffnen */
  autoFocus?: boolean
}

/** Passwort und Bestätigung mit Sofortrückmeldung (verbindlich prüft das Backend). */
function PasswordFields({ username, password, confirm, onPassword, onConfirm, min, label = "Passwort", autoFocus }: Props) {
  const problem = password.length > 0 || confirm.length > 0 ? passwordProblem(username, password, confirm, min) : null
  return (
    <>
      <label className="auth-field">
        {label} (mindestens {min} Zeichen)
        <input
          type="password"
          value={password}
          autoComplete="new-password"
          autoFocus={autoFocus}
          onChange={(event) => onPassword(event.target.value)}
        />
      </label>
      <label className="auth-field">
        {label} wiederholen
        <input type="password" value={confirm} autoComplete="new-password" onChange={(event) => onConfirm(event.target.value)} />
      </label>
      {problem && <p className="auth-hint">{problem}</p>}
    </>
  )
}

export default PasswordFields
