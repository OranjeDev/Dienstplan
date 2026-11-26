// Erkennung der Kartenübertragung eines Tastatur-Ausweislesers. Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { test } from "node:test"
import {
  CARD_IDLE_RESET_MS,
  CARD_MAX_LENGTH,
  CARD_MIN_LENGTH,
  createCardCollector,
  createSingleFlight,
  isManualCardField,
  MANUAL_CARD_FIELD,
} from "../../src/lib/cardInput.ts"

test("nur das markierte Code-Feld ist von der Lesererfassung ausgenommen", () => {
  const field = { hasAttribute: (name: string) => name === MANUAL_CARD_FIELD }
  assert.equal(isManualCardField(field), true)
  assert.equal(isManualCardField({ hasAttribute: () => false }), false)
  assert.equal(isManualCardField({}), false)
  assert.equal(isManualCardField(null), false)
})

/** Tippt eine Zeichenfolge mit festem Abstand und liefert alle erkannten Karten. */
function type(collector: ReturnType<typeof createCardCollector>, keys: string[], start = 0, gap = 5) {
  const cards: string[] = []
  keys.forEach((key, index) => {
    const { card } = collector.push({ key }, start + index * gap)
    if (card !== null) cards.push(card)
  })
  return cards
}

const chars = (text: string) => [...text]

test("vollständige Übertragung mit Enter liefert genau eine Kennung", () => {
  const collector = createCardCollector()
  assert.deepEqual(type(collector, [...chars("04A1B2C3D4"), "Enter"]), ["04A1B2C3D4"])
  // Ein zusätzliches Enter löst nichts erneut aus.
  assert.deepEqual(type(collector, ["Enter"], 100), [])
})

test("ohne Abschlusszeichen passiert nichts", () => {
  const collector = createCardCollector()
  assert.deepEqual(type(collector, chars("1234567890")), [])
})

test("leere und zu kurze Eingaben lösen nichts aus", () => {
  const collector = createCardCollector()
  assert.deepEqual(type(collector, ["Enter"]), [])
  assert.deepEqual(type(collector, [...chars("1".repeat(CARD_MIN_LENGTH - 1)), "Enter"], 100), [])
  assert.deepEqual(type(collector, [...chars("1".repeat(CARD_MIN_LENGTH)), "Enter"], 200), ["1111"])
})

test("zu lange oder fehlerhafte Übertragungen werden komplett verworfen", () => {
  const collector = createCardCollector()
  assert.deepEqual(type(collector, [...chars("1".repeat(CARD_MAX_LENGTH + 1)), "Enter"]), [])
  assert.deepEqual(type(collector, [...chars("12 456"), "Enter"], 1000), [], "Leerzeichen")
  assert.deepEqual(type(collector, [...chars("12;456"), "Enter"], 2000), [], "Sonderzeichen")
  // Danach funktioniert die nächste Übertragung wieder.
  assert.deepEqual(type(collector, [...chars("ABCD1234"), "Enter"], 3000), ["ABCD1234"])
})

test("ein liegen gebliebenes Bruchstück verfällt nach der Pause", () => {
  const collector = createCardCollector()
  type(collector, chars("99"), 0)
  const cards = type(collector, [...chars("123456"), "Enter"], CARD_IDLE_RESET_MS + 100)
  assert.deepEqual(cards, ["123456"])
})

test("Tastenkombinationen, Funktionstasten und gehaltene Tasten sind keine Karte", () => {
  const collector = createCardCollector()
  assert.deepEqual(collector.push({ key: "a", ctrlKey: true }, 0), { card: null, consumed: false })
  assert.deepEqual(collector.push({ key: "F5" }, 1), { card: null, consumed: false })
  assert.deepEqual(collector.push({ key: "Shift" }, 2), { card: null, consumed: false })
  for (let i = 0; i < 6; i++) collector.push({ key: "1", repeat: i > 0 }, 10 + i)
  assert.equal(collector.push({ key: "Enter" }, 20).card, null)
})

test("Enter gehört zur Erfassung und aktiviert nichts anderes", () => {
  const collector = createCardCollector()
  assert.equal(collector.push({ key: "Enter" }, 0).consumed, true)
})

test("genau ein Anmeldeaufruf je Übertragung, keine parallelen Aufrufe", async () => {
  let calls = 0
  let release: () => void = () => undefined
  const submit = createSingleFlight<string>(async () => {
    calls += 1
    await new Promise<void>((resolve) => (release = resolve))
  })
  const first = submit("CARD1")
  assert.equal(await submit("CARD1"), false, "zweiter Aufruf während des ersten wird verworfen")
  release()
  assert.equal(await first, true)
  assert.equal(calls, 1)
  // Nach Abschluss ist ein neuer Versuch möglich.
  const next = submit("CARD2")
  release()
  assert.equal(await next, true)
  assert.equal(calls, 2)
})
