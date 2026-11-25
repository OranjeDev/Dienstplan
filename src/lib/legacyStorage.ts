// Einmalige Bereinigung: Frühere Programmversionen merkten sich den frei eingegebenen
// Namen der freigebenden Person im Browser-Speicher. Die Identität kommt jetzt aus der
// Anmeldung; der alte Eintrag wird entfernt.

const OLD_FREIGABE_NAME_KEY = "dienstplan.release.approver"

export function removeLegacyFreigabeName(): void {
  try {
    window.localStorage.removeItem(OLD_FREIGABE_NAME_KEY)
  } catch {
    /* Speicher nicht verfügbar – nichts zu bereinigen */
  }
}
