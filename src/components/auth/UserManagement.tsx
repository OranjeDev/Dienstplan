import { useCallback, useEffect, useState } from "react"
import * as api from "../../api/auth"
import { displayError } from "../../lib/authView"
import { formatTimestamp } from "../../lib/releaseView"
import type { UserRecord } from "../../types/auth"
import ConfirmDialog from "../generator/ConfirmDialog"
import PasswordFields from "./PasswordFields"
import { useSession } from "./SessionContext"

type Props = {
  minPasswordLength: number
  onBack: () => void
}

type Dialog = { kind: "deactivate" | "reset"; user: UserRecord } | null

/**
 * Benutzerverwaltung – nur für den Objektleiter. Die Seite wird für andere
 * Rollen nicht angeboten; unabhängig davon weist das Backend jeden Aufruf
 * ohne die Berechtigung ab.
 */
function UserManagement({ minPasswordLength, onBack }: Props) {
  const session = useSession()
  const [users, setUsers] = useState<UserRecord[]>([])
  const [error, setError] = useState<string | null>(null)
  const [notice, setNotice] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [dialog, setDialog] = useState<Dialog>(null)
  const [username, setUsername] = useState("")
  const [password, setPassword] = useState("")
  const [confirm, setConfirm] = useState("")

  const load = useCallback(async () => {
    try {
      setUsers(await api.listUsers())
    } catch (cause) {
      setError(displayError(cause))
    }
  }, [])

  useEffect(() => {
    void load()
  }, [load])

  const run = async (task: () => Promise<string>) => {
    setBusy(true)
    setError(null)
    setNotice(null)
    try {
      setNotice(await task())
      setDialog(null)
      setUsername("")
      setPassword("")
      setConfirm("")
      await load()
    } catch (cause) {
      setError(displayError(cause))
    } finally {
      setBusy(false)
    }
  }

  if (!session?.permissions.manageUsers) {
    return (
      <div className="auth-admin">
        <p className="auth-error">Die Benutzerverwaltung ist nur für den Objektleiter verfügbar.</p>
        <button className="secondary-button" onClick={onBack}>
          Zurück
        </button>
      </div>
    )
  }

  const activePlanner = users.find((user) => user.role === "dienstplanverantwortlicher" && user.active)
  const hadPlanner = users.some((user) => user.role === "dienstplanverantwortlicher")

  return (
    <div className="auth-admin">
      <div className="auth-admin-head">
        <div>
          <h1>Benutzer</h1>
          <p>Ein Objektleiter und höchstens ein Dienstplanverantwortlicher</p>
        </div>
        <button className="secondary-button" onClick={onBack}>
          Zurück
        </button>
      </div>

      {error && (
        <p className="auth-error" role="alert">
          {error}
        </p>
      )}
      {notice && <p className="auth-notice">{notice}</p>}

      <section className="auth-panel">
        <table className="auth-table">
          <thead>
            <tr>
              <th>Benutzername</th>
              <th>Rolle</th>
              <th>Status</th>
              <th>Angelegt</th>
              <th>Letzte Anmeldung</th>
              <th>Passwort geändert</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {users.map((user) => (
              <tr key={user.id} className={user.active ? undefined : "auth-inactive"}>
                <td>{user.username}</td>
                <td>{user.role === "objektleiter" ? "Objektleiter" : "Dienstplanverantwortlicher"}</td>
                <td>
                  {user.active ? "aktiv" : "deaktiviert"}
                  {user.mustChangePassword && user.active ? " · Passwort muss geändert werden" : ""}
                </td>
                <td>{formatTimestamp(user.createdAt)}</td>
                <td>{user.lastLoginAt ? formatTimestamp(user.lastLoginAt) : "–"}</td>
                <td>{user.passwordChangedAt ? formatTimestamp(user.passwordChangedAt) : "–"}</td>
                <td className="auth-row-actions">
                  {user.active && user.role === "dienstplanverantwortlicher" && (
                    <>
                      <button className="secondary-button" disabled={busy} onClick={() => setDialog({ kind: "reset", user })}>
                        Passwort zurücksetzen …
                      </button>
                      <button className="secondary-button" disabled={busy} onClick={() => setDialog({ kind: "deactivate", user })}>
                        Deaktivieren …
                      </button>
                    </>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      {!activePlanner && (
        <section className="auth-panel">
          <h2>{hadPlanner ? "Dienstplanverantwortlichen ersetzen" : "Dienstplanverantwortlichen anlegen"}</h2>
          <p className="auth-text">
            Das Passwort ist ein Einmalpasswort: Beim ersten Anmelden muss die Person ein eigenes Passwort festlegen. Frühere
            Freigaben bleiben unverändert dem ursprünglichen Konto zugeordnet.
          </p>
          <form
            className="auth-form"
            onSubmit={(event) => {
              event.preventDefault()
              void run(async () => {
                const created = await api.createUser(username, password, confirm)
                return `Konto „${created.username}“ wurde angelegt.`
              })
            }}
          >
            <label className="auth-field">
              Benutzername
              <input value={username} onChange={(event) => setUsername(event.target.value)} maxLength={40} />
            </label>
            <PasswordFields
              username={username}
              password={password}
              confirm={confirm}
              onPassword={setPassword}
              onConfirm={setConfirm}
              min={minPasswordLength}
              label="Einmalpasswort"
            />
            <button className="primary-button" type="submit" disabled={busy || username.trim() === "" || password.length === 0}>
              {hadPlanner ? "Ersetzen" : "Anlegen"}
            </button>
          </form>
        </section>
      )}

      {dialog?.kind === "deactivate" && (
        <ConfirmDialog
          title="Konto deaktivieren?"
          eyebrow="BENUTZER"
          danger
          confirmLabel="Deaktivieren"
          busy={busy}
          onConfirm={() =>
            void run(async () => {
              await api.deactivateUser(dialog.user.id)
              return `Konto „${dialog.user.username}“ wurde deaktiviert. Es kann sich nicht mehr anmelden; seine früheren Freigaben und Einträge bleiben nachvollziehbar.`
            })
          }
          onCancel={() => setDialog(null)}
        >
          <p>
            „{dialog.user.username}“ kann sich danach nicht mehr anmelden, und der Zugang zum Datenbankschlüssel wird entfernt. Das
            Konto kann nicht reaktiviert werden; stattdessen legen Sie ein neues Konto an.
          </p>
        </ConfirmDialog>
      )}

      {dialog?.kind === "reset" && (
        <ConfirmDialog
          title="Passwort zurücksetzen?"
          eyebrow="BENUTZER"
          confirmLabel="Zurücksetzen"
          confirmDisabled={password.length === 0}
          busy={busy}
          onConfirm={() =>
            void run(async () => {
              await api.resetPassword(dialog.user.id, password, confirm)
              return `Das Passwort von „${dialog.user.username}“ wurde zurückgesetzt. Es muss bei der nächsten Anmeldung geändert werden.`
            })
          }
          onCancel={() => {
            setDialog(null)
            setPassword("")
            setConfirm("")
          }}
        >
          <p>Legen Sie ein Einmalpasswort für „{dialog.user.username}“ fest und geben Sie es persönlich weiter.</p>
          <PasswordFields
            username={dialog.user.username}
            password={password}
            confirm={confirm}
            onPassword={setPassword}
            onConfirm={setConfirm}
            min={minPasswordLength}
            label="Einmalpasswort"
          />
        </ConfirmDialog>
      )}
    </div>
  )
}

export default UserManagement
