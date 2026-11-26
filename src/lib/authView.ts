// Reine Hilfsfunktionen der Anmelde-Oberfläche. Ausführen: npm run test:ui

export const TEST_MODE_NOTICE = "TESTMODUS – beliebiger Ausweis meldet als Admin an"

/** Das Backend meldet eine fehlende oder abgelaufene Sitzung mit diesem Präfix. */
export const LOGIN_REQUIRED = "[Anmeldung erforderlich]"

export function isLoginRequired(error: unknown): boolean {
  const text = typeof error === "string" ? error : error instanceof Error ? error.message : ""
  return text.startsWith(LOGIN_REQUIRED)
}

/** Entfernt die technischen Präfixe der Backend-Meldungen für die Anzeige. */
export function displayError(error: unknown): string {
  const text = typeof error === "string" ? error : error instanceof Error ? error.message : "Unbekannter Fehler"
  return text.replace(/^\[[^\]]+\]\s*/, "")
}
