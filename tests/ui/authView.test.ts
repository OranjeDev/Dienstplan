// Hilfsfunktionen der Anmelde-Oberfläche (Phase 7 / Schritt 6, Phase 1). Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { readdirSync, readFileSync, statSync } from "node:fs"
import { join } from "node:path"
import { test } from "node:test"
import {
  displayError,
  isLoginRequired,
  MIN_PASSWORD_CHARS,
  passwordProblem,
  recoveryFileContent,
  recoveryGroups,
} from "../../src/lib/authView.ts"
import { LEGACY_IDENTITY_NOTE, actorLabel } from "../../src/lib/releaseView.ts"

test("Passwortregeln: mindestens 14 Zeichen", () => {
  assert.equal(MIN_PASSWORD_CHARS, 14)
  assert.match(passwordProblem("a", "", "") ?? "", /eingeben/)
  assert.match(passwordProblem("a", "   ", "   ") ?? "", /Leerzeichen/)
  assert.match(passwordProblem("a", "1234567890123", "1234567890123") ?? "", /mindestens 14/)
  assert.equal(passwordProblem("a", "Ein-gutes-Passwort", "Ein-gutes-Passwort"), null)
  assert.match(passwordProblem("a", "Ein-gutes-Passwort", "anders") ?? "", /bestätigung/i)
  assert.match(passwordProblem("Anna-Beispiel-Lang", "anna-beispiel-lang", "anna-beispiel-lang") ?? "", /Benutzernamen/)
})

test("Fehler des Backends: Anmeldung erforderlich wird erkannt, Präfixe verschwinden in der Anzeige", () => {
  assert.equal(isLoginRequired("[Anmeldung erforderlich] Bitte anmelden."), true)
  assert.equal(isLoginRequired("[Keine Berechtigung] Nein."), false)
  assert.equal(isLoginRequired(new Error("[Anmeldung erforderlich] x")), true)
  assert.equal(displayError("[Keine Berechtigung] Diese Aktion ist nicht erlaubt."), "Diese Aktion ist nicht erlaubt.")
  assert.equal(displayError("Benutzername oder Passwort falsch."), "Benutzername oder Passwort falsch.")
})

test("Wiederherstellungsschlüssel: Gruppen und Datei mit deutlicher Warnung", () => {
  assert.deepEqual(recoveryGroups("AAAA-BBBB-CCCC"), ["AAAA", "BBBB", "CCCC"])
  const text = recoveryFileContent("AAAA-BBBB", "25.11.2026")
  assert.match(text, /AAAA-BBBB/)
  assert.match(text, /NICHT verschlüsselt/)
})

test("Historische Freigaben werden als nicht verifiziert gekennzeichnet", () => {
  assert.match(actorLabel("Max Altname", null, false), new RegExp(LEGACY_IDENTITY_NOTE))
  assert.equal(actorLabel("Anna Beispiel", "objektleiter", true), "Anna Beispiel (Objektleiter)")
  assert.equal(actorLabel("Berta", "dienstplanverantwortlicher", true), "Berta (Dienstplanverantwortlicher)")
  assert.equal(LEGACY_IDENTITY_NOTE, "Historischer Eintrag – ursprüngliche Identität nicht verifiziert")
})

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name)
    return statSync(path).isDirectory() ? sources(path) : /\.(ts|tsx)$/.test(name) ? [path] : []
  })
}

test("Keine Sitzungstokens, Passwörter oder Schlüssel im Browser-Speicher", () => {
  for (const file of sources("src")) {
    // Kommentare zählen nicht (sie dürfen den Grundsatz erklären).
    const text = readFileSync(file, "utf8").replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:])\/\/.*$/gm, "$1")
    const usesStorage = /(localStorage|sessionStorage|indexedDB|document\.cookie)/.test(text)
    if (!usesStorage) continue
    // Erlaubt sind nur Komfortwerte ohne Bezug zu Anmeldung (siehe Dateien unten).
    assert.doesNotMatch(file.split("\\").join("/"), /auth|ReleasePanel|App\.tsx/, `${file} nutzt Browser-Speicher`)
    assert.doesNotMatch(text, /password|passwort|token|recovery|schluessel/i, `${file}: Geheimnis im Browser-Speicher?`)
  }
})

test("Das Frontend übergibt weder Namen noch Rolle für Freigabe und Zurückziehen", () => {
  const api = readFileSync("src/api/release.ts", "utf8")
  assert.doesNotMatch(api, /approver|actor/)
  const auth = readFileSync("src/api/auth.ts", "utf8")
  assert.doesNotMatch(auth, /role\b.*invoke|invoke.*\brole\b/, "Rolle darf nie aus dem Frontend kommen")
})
