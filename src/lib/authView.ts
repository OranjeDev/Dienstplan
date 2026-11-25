// Reine Hilfsfunktionen der Anmelde-Oberfläche (Phase 7 / Schritt 6, Phase 1).
// Ausführen: npm run test:ui
//
// Die Passwortprüfung hier dient nur der schnellen Rückmeldung. Verbindlich ist
// ausschließlich die Prüfung im Backend.

export const MIN_PASSWORD_CHARS = 14
export const MAX_PASSWORD_CHARS = 128

export function passwordProblem(
  username: string,
  password: string,
  confirm: string,
  min: number = MIN_PASSWORD_CHARS,
): string | null {
  if (password.length === 0) return "Bitte ein Passwort eingeben."
  if (password.trim().length === 0) return "Das Passwort darf nicht nur aus Leerzeichen bestehen."
  const length = [...password].length
  if (length < min) return `Das Passwort muss mindestens ${min} Zeichen lang sein (aktuell ${length}).`
  if (length > MAX_PASSWORD_CHARS) return `Das Passwort darf höchstens ${MAX_PASSWORD_CHARS} Zeichen lang sein.`
  if (username.trim() !== "" && password.toLowerCase() === username.trim().toLowerCase()) {
    return "Das Passwort darf nicht dem Benutzernamen entsprechen."
  }
  if (password !== confirm) return "Die Passwortbestätigung stimmt nicht überein."
  return null
}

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

/** `XXXX-XXXX-…` in Gruppen zerlegen (für die Bestätigungsabfrage). */
export function recoveryGroups(display: string): string[] {
  return display.split("-")
}

/** Dateiname und Inhalt der optionalen Klartext-Sicherung des Wiederherstellungsschlüssels. */
export function recoveryFileContent(display: string, createdOn: string): string {
  return [
    "Dienstplan – Wiederherstellungsschlüssel",
    `Erstellt am: ${createdOn}`,
    "",
    display,
    "",
    "ACHTUNG: Diese Datei ist NICHT verschlüsselt. Wer sie liest, kann zusammen mit der",
    "Datenbank das Objektleiter-Passwort zurücksetzen. Bewahren Sie sie getrennt von",
    "Datenbank und Backups an einem sicheren Ort auf (z. B. ausgedruckt im Tresor).",
    "",
  ].join("\n")
}
