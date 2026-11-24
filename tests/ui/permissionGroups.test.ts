// Spaltengruppen der Berechtigungsmatrix (Schritt 9). Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { test } from "node:test"
import { isAllowed, matrixGroups, visiblePositions } from "../../src/types/catalog.ts"
import type { MatrixPosition, MatrixShift, PermissionMatrix } from "../../src/types/catalog.ts"

const shift = (id: string, name: string, active: boolean, positionCount: number, plannable: number): MatrixShift => ({
  id,
  name,
  color: "#336699",
  active,
  startMin: 360,
  endMin: 840,
  positionCount,
  plannablePositionCount: plannable,
})
const position = (id: string, code: string, shiftId: string, shiftName: string, assignable: boolean, shiftActive = true): MatrixPosition => ({
  id,
  code,
  name: "",
  shiftId,
  shiftName,
  shiftColor: "#336699",
  effectiveColor: "#336699",
  assignable,
  shiftActive,
})
const matrix = (shifts: MatrixShift[], positions: MatrixPosition[], allowed: [string, string][] = []): PermissionMatrix => ({
  employees: [],
  positions,
  shifts,
  allowed: allowed.map(([employeeId, positionId]) => ({ employeeId, positionId, allowed: true })),
  summaries: [],
})

test("neue Position erscheint in der Gruppe ihrer Schicht", () => {
  const m = matrix(
    [shift("s1", "Früh", true, 1, 1), shift("s2", "ANL", true, 1, 1)],
    [position("p1", "LF", "s1", "Früh", true), position("p2", "ANL", "s2", "ANL", true)],
  )
  const groups = matrixGroups(m, visiblePositions(m))
  assert.deepEqual(
    groups.map((g) => [g.shiftName, g.positions.map((p) => p.code)]),
    [
      ["Früh", ["LF"]],
      ["ANL", ["ANL"]],
    ],
  )
})

test("neue aktive Schicht ohne Position bleibt als leere Gruppe sichtbar", () => {
  const m = matrix([shift("s1", "Früh", true, 1, 1), shift("s2", "ANL", true, 0, 0)], [position("p1", "LF", "s1", "Früh", true)])
  const anl = matrixGroups(m, visiblePositions(m)).find((g) => g.shiftName === "ANL")
  assert.ok(anl && anl.positions.length === 0 && anl.active && anl.positionCount === 0)
})

test("aktive Schicht nur mit inaktiven Positionen: leere Gruppe mit Hinweis auf vorhandene Positionen", () => {
  const m = matrix([shift("s2", "ANL", true, 1, 0)], [position("p2", "ANL", "s2", "ANL", false)])
  const group = matrixGroups(m, visiblePositions(m))[0]
  assert.equal(group.positions.length, 0)
  assert.equal(group.positionCount, 1)
})

test("inaktive Schicht ist keine aktive Gruppe; mit gespeicherten Berechtigungen nur gekennzeichnet", () => {
  const noPerms = matrix([shift("s2", "ANL", false, 1, 0)], [position("p2", "ANL", "s2", "ANL", false, false)])
  assert.equal(matrixGroups(noPerms, visiblePositions(noPerms)).length, 0)

  const withPerms = matrix([shift("s2", "ANL", false, 1, 0)], [position("p2", "ANL", "s2", "ANL", false, false)], [["1", "p2"]])
  const groups = matrixGroups(withPerms, visiblePositions(withPerms))
  assert.equal(groups.length, 1)
  assert.equal(groups[0].active, false)
})

test("inaktive Position: nur sichtbar, solange Berechtigungen gespeichert sind", () => {
  const base = [position("p1", "LF", "s1", "Früh", true), position("p2", "LX", "s1", "Früh", false)]
  const shifts = [shift("s1", "Früh", true, 2, 1)]
  assert.deepEqual(
    visiblePositions(matrix(shifts, base)).map((p) => p.code),
    ["LF"],
  )
  assert.deepEqual(
    visiblePositions(matrix(shifts, base, [["1", "p2"]])).map((p) => p.code),
    ["LF", "LX"],
  )
  // Filter je Mitarbeiter (Mitarbeiterprofil) funktioniert weiter.
  assert.deepEqual(
    visiblePositions(matrix(shifts, base, [["1", "p2"]]), "2").map((p) => p.code),
    ["LF"],
  )
})

test("Änderung der Schichtzuordnung: Position wechselt die Gruppe", () => {
  const before = matrix([shift("s1", "Früh", true, 1, 1), shift("s2", "ANL", true, 0, 0)], [position("p1", "LF", "s1", "Früh", true)])
  const after = matrix([shift("s1", "Früh", true, 0, 0), shift("s2", "ANL", true, 1, 1)], [position("p1", "LF", "s2", "ANL", true)])
  assert.deepEqual(
    matrixGroups(before, visiblePositions(before)).map((g) => g.positions.length),
    [1, 0],
  )
  assert.deepEqual(
    matrixGroups(after, visiblePositions(after)).map((g) => g.positions.length),
    [0, 1],
  )
})

test("keine automatische Berechtigung: neue Position steht überall auf Nein", () => {
  const m = matrix([shift("s2", "ANL", true, 1, 1)], [position("p2", "ANL", "s2", "ANL", true)], [["1", "p-andere"]])
  for (const employee of ["1", "2", "3"]) assert.equal(isAllowed(m, employee, "p2"), false)
})
