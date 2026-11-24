// Statusanzeige der Freiwünsche (Schritt 9). Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { test } from "node:test"
import { wishStatusLabel } from "../../src/lib/wishStatus.ts"

const BROKEN = [/\(\s*\)/, /\(\s*,/, /,\s*\)/, /null|undefined/, /\{|\}/, /,\s*,/]
const clean = (text: string) => {
  for (const pattern of BROKEN) assert.ok(!pattern.test(text), `fehlerhafte Anzeige: „${text}“ (${pattern})`)
  return text
}

test("nicht erfüllter Wunsch durch fixierten Dienst (positionsbasiert: keine Schichtart)", () => {
  // Früher: „nicht erfüllt (, fixiert)“
  assert.equal(clean(wishStatusLabel({ fulfilled: false, violatedBy: "fixiert", shift: null })), "nicht erfüllt (fixiert)")
})

test("nicht erfüllter Wunsch durch Entwurfsdienst", () => {
  assert.equal(clean(wishStatusLabel({ fulfilled: false, violatedBy: "Entwurf", shift: null })), "nicht erfüllt (Entwurf)")
})

test("normaler, wichtiger und fester Wunsch erzeugen dieselbe, korrekte Struktur", () => {
  // Die Priorität steht als eigenes Badge daneben; der Status bleibt unabhängig davon.
  for (const priority of ["Normal", "Wichtig", "Fest"]) {
    const wish = { priority, fulfilled: false, violatedBy: "fixiert", shift: null }
    assert.equal(clean(wishStatusLabel(wish)), "nicht erfüllt (fixiert)", priority)
  }
})

test("Übergangsmodell mit Schichtart bleibt vollständig", () => {
  assert.equal(clean(wishStatusLabel({ fulfilled: false, violatedBy: "fixiert", shift: "Früh" })), "nicht erfüllt (Früh, fixiert)")
  assert.equal(clean(wishStatusLabel({ fulfilled: false, violatedBy: "Entwurf", shift: "Nacht" })), "nicht erfüllt (Nacht, Entwurf)")
})

test("erfüllter Wunsch", () => {
  assert.equal(wishStatusLabel({ fulfilled: true, violatedBy: null, shift: null }), "erfüllt")
  assert.equal(wishStatusLabel({ fulfilled: true }), "erfüllt")
})

test("ohne optionalen Zusatztext entfällt die Klammer ganz", () => {
  for (const wish of [
    { fulfilled: false },
    { fulfilled: false, violatedBy: null, shift: null },
    { fulfilled: false, violatedBy: "", shift: "" },
    { fulfilled: false, violatedBy: "   ", shift: undefined },
  ]) {
    assert.equal(clean(wishStatusLabel(wish)), "nicht erfüllt")
  }
})

test("nur Schichtart ohne Verursacher", () => {
  assert.equal(clean(wishStatusLabel({ fulfilled: false, violatedBy: null, shift: "Spät" })), "nicht erfüllt (Spät)")
})

test("Texte sind deutsch; die Anwendung hat keine weitere Übersetzung", () => {
  // Es gibt keine i18n-Schicht – alle Statustexte stammen aus dieser einen Funktion.
  for (const fulfilled of [true, false]) {
    const text = wishStatusLabel({ fulfilled, violatedBy: "fixiert" })
    assert.ok(/erfüllt/.test(text))
    assert.ok(!/fulfilled|not met|fixed/i.test(text))
  }
})
