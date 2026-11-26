import { useCallback, useEffect, useRef, useState, type ReactNode } from "react"
import "./auth.css"
import * as api from "../../api/auth"
import { displayError } from "../../lib/authView"
import { removeLegacyFreigabeName } from "../../lib/legacyStorage"
import type { AuthStatus, SessionView } from "../../types/auth"
import EnrollmentScreen from "./EnrollmentScreen"
import LoginScreen from "./LoginScreen"
import { SessionContext } from "./SessionContext"
import TestModeBanner from "./TestModeBanner"

const POLL_MS = 20_000
const TOUCH_EVERY_MS = 60_000

type Props = {
  children: (session: SessionView, actions: { logout: () => void; refresh: () => void }) => ReactNode
}

/**
 * Schaltet die Anwendung hinter die Ausweis-Anmeldung. Der Zustand der Sitzung
 * kommt ausschließlich aus dem Backend (`auth_status`). Bedienaktivität verlängert
 * die Sitzung, Inaktivität beendet sie im Backend (Standard 15 Minuten).
 */
function AuthGate({ children }: Props) {
  const [status, setStatus] = useState<AuthStatus | null>(null)
  const [loadError, setLoadError] = useState<string | null>(null)
  const lastTouch = useRef(0)

  const refresh = useCallback(async () => {
    try {
      setStatus(await api.authStatus())
      setLoadError(null)
    } catch (cause) {
      setLoadError(displayError(cause))
    }
  }, [])

  useEffect(() => {
    removeLegacyFreigabeName()
    void refresh()
  }, [refresh])

  const loggedIn = status?.session != null

  // Sitzungsablauf im Backend erkennen (Abfrage, Fokuswechsel).
  useEffect(() => {
    if (!loggedIn) return
    const timer = window.setInterval(() => void refresh(), POLL_MS)
    const onFocus = () => void refresh()
    window.addEventListener("focus", onFocus)
    return () => {
      window.clearInterval(timer)
      window.removeEventListener("focus", onFocus)
    }
  }, [loggedIn, refresh])

  // Bedienaktivität (Klick, Taste) verlängert die Sitzung höchstens einmal pro Minute.
  useEffect(() => {
    if (!loggedIn) return
    const onActivity = () => {
      const now = Date.now()
      if (now - lastTouch.current < TOUCH_EVERY_MS) return
      lastTouch.current = now
      void api.touch().catch(() => void refresh())
    }
    window.addEventListener("pointerdown", onActivity)
    window.addEventListener("keydown", onActivity)
    return () => {
      window.removeEventListener("pointerdown", onActivity)
      window.removeEventListener("keydown", onActivity)
    }
  }, [loggedIn, refresh])

  const logout = useCallback(async () => {
    try {
      await api.logout()
    } catch {
      /* Sitzung war schon beendet */
    }
    await refresh()
  }, [refresh])

  const onLoggedIn = useCallback(() => void refresh(), [refresh])

  if (!status) {
    return (
      <main className="auth-page">
        <div className="auth-card">
          <p className="auth-text">{loadError ? `Anmeldestatus nicht verfügbar: ${loadError}` : "Anmeldestatus wird geladen …"}</p>
          {loadError && (
            <button className="secondary-button" onClick={() => void refresh()}>
              Erneut versuchen
            </button>
          )}
        </div>
      </main>
    )
  }

  if (status.startupError) {
    return (
      <main className="auth-page">
        <div className="auth-card auth-wide">
          <p className="auth-error" role="alert">
            {status.startupError}
          </p>
          <p className="auth-text">Anmeldung und Erstzugang sind gesperrt, bis das behoben ist.</p>
        </div>
      </main>
    )
  }

  const session = status.session
  return (
    <>
      {status.testMode && <TestModeBanner />}
      {session ? (
        <SessionContext.Provider value={session}>
          {children(session, { logout: () => void logout(), refresh: () => void refresh() })}
        </SessionContext.Provider>
      ) : status.enrollmentRequired ? (
        <EnrollmentScreen onDone={onLoggedIn} />
      ) : (
        <LoginScreen onLoggedIn={onLoggedIn} />
      )}
    </>
  )
}

export default AuthGate
