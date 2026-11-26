// Hilfsfunktionen der Anmelde-Oberfläche (Phase 7 / Schritt 6, Phase 1). Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { readdirSync, readFileSync, statSync } from "node:fs"
import { join } from "node:path"
import { test } from "node:test"
import { displayError, isLoginRequired, manualCodeError, scanPrompt, TEST_MODE_NOTICE } from "../../src/lib/authView.ts"
import { LEGACY_IDENTITY_NOTE, actorLabel } from "../../src/lib/releaseView.ts"

test("Hinweistext des Testmodus ist festgelegt", () => {
  assert.equal(TEST_MODE_NOTICE, "TESTMODUS – beliebiger Ausweis meldet als Admin an")
})

test("Fehler des Backends: Anmeldung erforderlich wird erkannt, Präfixe verschwinden in der Anzeige", () => {
  assert.equal(isLoginRequired("[Anmeldung erforderlich] Bitte anmelden."), true)
  assert.equal(isLoginRequired("[Keine Berechtigung] Nein."), false)
  assert.equal(displayError("[Keine Berechtigung] Diese Aktion ist nicht erlaubt."), "Diese Aktion ist nicht erlaubt.")
})

test("Historische Freigaben werden als nicht verifiziert gekennzeichnet", () => {
  assert.match(actorLabel("Max Altname", null, false), new RegExp(LEGACY_IDENTITY_NOTE))
  assert.equal(actorLabel("Anna Beispiel", "objektleiter", true), "Anna Beispiel (Objektleiter)")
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

test("Das Frontend übergibt weder Namen noch Rolle und entscheidet nicht über den Testmodus", () => {
  assert.doesNotMatch(readFileSync("src/api/release.ts", "utf8"), /approver|actor/)
  const auth = readFileSync("src/api/auth.ts", "utf8")
  assert.doesNotMatch(auth, /role\b|testMode\s*:/i)
  // Das alte Passwort geht ausschließlich an den einmaligen Erstzugang.
  const rest = auth.replace(/export const enrollmentBegin = .*/, "").replace(/\/\/.*/g, "")
  assert.doesNotMatch(rest, /password|passwort/i)
})

test("Eingabefelder gibt es nur im Erstzugang und als Ausweis-Code in der Anmeldung", () => {
  for (const file of sources("src/components/auth")) {
    const text = readFileSync(file, "utf8")
    assert.doesNotMatch(text, /<select/, file)
    if (file.endsWith("EnrollmentScreen.tsx") || file.endsWith("LoginScreen.tsx")) continue
    assert.doesNotMatch(text, /<input|type="password"/, file)
  }
})

test("Manuelle Anmeldung: ein verdecktes Feld, derselbe Aufruf, Code unverändert", () => {
  const text = readFileSync("src/components/auth/LoginScreen.tsx", "utf8")
  assert.equal(text.match(/<input/g)?.length, 1)
  assert.match(text, /type="password"/)
  assert.match(text, /placeholder="Ausweis-Code eingeben"/)
  assert.match(text, /autoComplete="off"/)
  assert.equal(text.match(/api\./g)?.length, 1, "nur api.cardLogin")
  assert.match(text, /api\.cardLogin\(card\)/)
  // Nichts abschneiden oder umformatieren (führende Nullen bleiben erhalten).
  assert.doesNotMatch(text, /maxLength|\.trim\(|toUpperCase|toLowerCase|Number\(|parseInt|\.replace\(|\.slice\(/)
  assert.doesNotMatch(text, /autoFocus/, "der Leser darf nicht vom Feld abhängen")
})

test("Fehlertext der manuellen Eingabe", () => {
  assert.match(manualCodeError("Der Ausweis wurde nicht vollständig erkannt. Bitte erneut vorhalten."), /ungültig/)
  assert.equal(manualCodeError("Dieser Ausweis ist nicht freigeschaltet."), "Dieser Ausweis ist nicht freigeschaltet.")
})

test("Erstzugang und Kartenverwaltung speichern nichts im Browser", () => {
  for (const file of sources("src/components/auth")) {
    assert.doesNotMatch(readFileSync(file, "utf8"), /localStorage\.|sessionStorage\.|indexedDB\./, file)
  }
})

test("Aufforderungen beim Einlesen", () => {
  assert.match(scanPrompt("stepUp"), /angemeldet/)
  assert.match(scanPrompt("firstScan"), /1\. Mal/)
  assert.match(scanPrompt("secondScan"), /2\. Mal/)
})
