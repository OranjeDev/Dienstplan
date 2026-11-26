// Reine Hilfsfunktionen der Anmelde-Oberfläche. Ausführen: npm run test:ui

export const TEST_MODE_NOTICE = "TESTMODUS – beliebiger Ausweis meldet als Admin an"

/** Das Backend meldet eine fehlende oder abgelaufene Sitzung mit diesem Präfix. */
export const LOGIN_REQUIRED = "[Anmeldung erforderlich]"

export function isLoginRequired(error: unknown): boolean {
  const text = typeof error === "string" ? error : error instanceof Error ? error.message : ""
  return text.startsWith(LOGIN_REQUIRED)
}

/**
 * Fehlertext für die manuelle Eingabe: Die Formatmeldung des Backends spricht vom
 * Vorhalten der Karte. Andere Meldungen bleiben unverändert.
 */
export function manualCodeError(message: string): string {
  return message.includes("nicht vollständig erkannt")
    ? "Der Ausweis-Code ist ungültig. Erlaubt sind 4 bis 64 Buchstaben und Ziffern."
    : message
}

/** Aufforderung während eines Kartenvorgangs. */
export function scanPrompt(stage: "stepUp" | "firstScan" | "secondScan" | "confirmRecovery" | "done"): string {
  if (stage === "stepUp") return "Zur Bestätigung: Bitte die Karte vorhalten, mit der Sie angemeldet sind."
  if (stage === "firstScan") return "Bitte die neue Karte an den Leser halten (1. Mal)."
  if (stage === "secondScan") return "Bitte dieselbe Karte noch einmal an den Leser halten (2. Mal)."
  return ""
}

/** Entfernt die technischen Präfixe der Backend-Meldungen für die Anzeige. */
export function displayError(error: unknown): string {
  const text = typeof error === "string" ? error : error instanceof Error ? error.message : "Unbekannter Fehler"
  return text.replace(/^\[[^\]]+\]\s*/, "")
}
