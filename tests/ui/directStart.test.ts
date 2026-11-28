import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { test } from "node:test"
import { LEGACY_IDENTITY_NOTE, actorLabel } from "../../src/lib/releaseView.ts"

test("the app renders planning directly without an authentication gate", () => {
  const app = readFileSync("src/App.tsx", "utf8")
  assert.match(app, /return <Planner \/>/)
  assert.doesNotMatch(app, /AuthGate|SessionContext|LoginScreen|EnrollmentScreen|CardManagement/)
})

test("Tauri does not register login, enrollment, or card commands", () => {
  const entrypoint = readFileSync("src-tauri/src/lib.rs", "utf8")
  assert.doesNotMatch(entrypoint, /auth_(status|card_login|logout|touch)_command/)
  assert.doesNotMatch(entrypoint, /enrollment_(begin|scan|confirm|cancel)_command/)
  assert.doesNotMatch(entrypoint, /cards_list_command|card_change_(begin|scan|cancel)_command/)
})

test("release history distinguishes local approvals from legacy identities", () => {
  assert.equal(actorLabel("Lokale Planung", null, false), "Lokale Planung (nicht persönlich identifiziert)")
  assert.match(actorLabel("Max Altname", null, false), new RegExp(LEGACY_IDENTITY_NOTE))
  assert.equal(actorLabel("Anna Beispiel", "objektleiter", true), "Anna Beispiel (Objektleiter)")
})
