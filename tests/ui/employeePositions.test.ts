// Mitarbeiterformular ohne Einsatzberechtigungen; Freigaben nur unter
// „Positionsfreigaben“. Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { test } from "node:test"

const read = (path: string) => readFileSync(path, "utf8")

test("Anlegen und Bearbeiten zeigen und ändern keine Einsatzberechtigungen", () => {
  const form = read("src/components/EmployeeManagement.tsx")
  assert.doesNotMatch(form, /EmployeePermissions|>Einsatzberechtigungen</)
  assert.doesNotMatch(form, /permissions\.toggle|setPositionPermission/)
  // Die Mitarbeiter-Kommandos fassen gespeicherte Freigaben nicht an.
  assert.doesNotMatch(read("src-tauri/src/database.rs"), /employee_position_permissions/)
})

test("die Matrix heißt in der Oberfläche „Positionsfreigaben“ und bleibt der Bearbeitungsort", () => {
  assert.match(read("src/components/PermissionMatrixView.tsx"), /<h1>Positionsfreigaben<\/h1>/)
  assert.match(read("src/components/PermissionMatrixView.tsx"), /toggle/)
  for (const path of [
    "src/App.tsx",
    "src/components/EmployeeManagement.tsx",
    "src/components/PlanningSettingsView.tsx",
  ]) {
    assert.doesNotMatch(read(path), /^\s*Berechtigungsmatrix( öffnen)?\s*$/m, path)
  }
  assert.doesNotMatch(read("src/lib/settingsView.ts"), /Berechtigungsmatrix/)
})

test("Dienstprofile kommen in Oberfläche, Datenmodell und Startdaten nicht mehr vor", () => {
  for (const path of [
    "src/components/EmployeeManagement.tsx",
    "src/components/PermissionMatrixView.tsx",
    "src/components/generator/CellEditor.tsx",
    "src/types/catalog.ts",
    "src/data/employees.seed.json",
  ]) {
    assert.doesNotMatch(read(path), /Dienstprofil|shiftProfile|individualShifts|im Profil/, path)
  }
})
