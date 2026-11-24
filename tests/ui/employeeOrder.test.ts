// Dashboard-Reihenfolge der Mitarbeiter (Schritt 9). Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { test } from "node:test"
import { sortEmployeesByName } from "../../src/lib/employeeOrder.ts"

const e = (id: string, firstName: string, lastName: string) => ({ id, firstName, lastName })
const names = (list: { firstName: string; lastName: string }[]) => list.map((x) => `${x.lastName}, ${x.firstName}`)

test("aufsteigend nach Familienname", () => {
  const sorted = sortEmployeesByName([
    e("1", "Peter", "Schneider"),
    e("2", "Anna", "Becker"),
    e("3", "Thomas", "Müller"),
    e("4", "Marcel", "Ludwig"),
    e("5", "Markus", "Bosch"),
  ])
  assert.deepEqual(names(sorted), ["Becker, Anna", "Bosch, Markus", "Ludwig, Marcel", "Müller, Thomas", "Schneider, Peter"])
})

test("gleiche Familiennamen werden nach Vornamen sortiert", () => {
  const sorted = sortEmployeesByName([e("1", "Markus", "Bosch"), e("2", "Anna", "Bosch"), e("3", "Zoe", "Becker"), e("4", "Bert", "Bosch")])
  assert.deepEqual(names(sorted), ["Becker, Zoe", "Bosch, Anna", "Bosch, Bert", "Bosch, Markus"])
})

test("deutsche Umlaute werden wie ihre Grundbuchstaben einsortiert", () => {
  const sorted = sortEmployeesByName([
    e("1", "A", "Zeller"),
    e("2", "B", "Österreich"),
    e("3", "C", "Ostermann"),
    e("4", "D", "Ärztin"),
    e("5", "E", "Abel"),
    e("6", "F", "Übel"),
    e("7", "G", "Ulrich"),
    e("8", "H", "Müller"),
    e("9", "I", "Maier"),
  ])
  // Ä wie A, Ö wie O, Ü wie U – nicht ans Ende hinter Z (reine Byte-Reihenfolge).
  assert.deepEqual(
    sorted.map((x) => x.lastName),
    ["Abel", "Ärztin", "Maier", "Müller", "Ostermann", "Österreich", "Übel", "Ulrich", "Zeller"],
  )
})

test("Groß-/Kleinschreibung und Leerzeichen stören die Reihenfolge nicht", () => {
  const sorted = sortEmployeesByName([e("1", "a", "  müller"), e("2", "b", "Maier"), e("3", "c", "meyer"), e("4", "d", "Becker ")])
  assert.deepEqual(
    sorted.map((x) => x.lastName.trim()),
    ["Becker", "Maier", "meyer", "müller"],
  )
})

test("neuer Mitarbeiter erscheint an der alphabetisch richtigen Stelle", () => {
  const before = [e("1", "Anna", "Becker"), e("2", "Marcel", "Ludwig"), e("3", "Peter", "Schneider")]
  const after = sortEmployeesByName([...before, e("99", "Neu", "Lang")])
  assert.deepEqual(names(after), ["Becker, Anna", "Lang, Neu", "Ludwig, Marcel", "Schneider, Peter"])
  assert.equal(sortEmployeesByName([...before, e("98", "X", "Aaron")])[0].lastName, "Aaron")
  assert.equal(sortEmployeesByName([...before, e("97", "Y", "Zimmer")]).at(-1)?.lastName, "Zimmer")
})

test("geänderter Familienname wird beim nächsten Laden berücksichtigt", () => {
  const list = [e("1", "Anna", "Becker"), e("2", "Marcel", "Ludwig"), e("3", "Peter", "Schneider")]
  assert.equal(sortEmployeesByName(list)[0].id, "1")
  const renamed = list.map((x) => (x.id === "1" ? { ...x, lastName: "Wagner" } : x))
  assert.deepEqual(
    sortEmployeesByName(renamed).map((x) => x.id),
    ["2", "3", "1"],
  )
})

test("deterministisch: unabhängig von Eingabereihenfolge und wiederholbar (Laden, Monatswechsel, Neustart)", () => {
  const base = [e("1", "Anna", "Bosch"), e("2", "Anna", "Bosch"), e("3", "Zoe", "Abel"), e("4", "Marcel", "Ludwig"), e("5", "Ida", "Österreich")]
  const expected = sortEmployeesByName(base).map((x) => x.id)
  // Nichts wird gespeichert: dieselben Daten ergeben immer dieselbe Reihenfolge.
  const permutations = [[...base].reverse(), [base[2], base[4], base[0], base[3], base[1]], [base[1], base[0], base[4], base[2], base[3]]]
  for (const input of permutations) assert.deepEqual(sortEmployeesByName(input).map((x) => x.id), expected)
  for (let month = 0; month < 12; month += 1) assert.deepEqual(sortEmployeesByName(base).map((x) => x.id), expected)
  // Völlig gleiche Namen: die ID entscheidet.
  assert.deepEqual(expected.slice(1, 3), ["1", "2"])
})

test("die übergebene Liste bleibt unverändert (andere Bereiche werden nicht umsortiert)", () => {
  const original = [e("2", "Marcel", "Ludwig"), e("1", "Anna", "Becker")]
  const snapshot = JSON.stringify(original)
  sortEmployeesByName(original)
  assert.equal(JSON.stringify(original), snapshot)
})

test("fehlende Namensteile führen nicht zu Fehlern", () => {
  const sorted = sortEmployeesByName([e("1", "Anna", ""), e("2", "", "Becker"), e("3", "Max", "Ähre")])
  assert.equal(sorted.length, 3)
  assert.equal(sorted[0].id, "1")
})
