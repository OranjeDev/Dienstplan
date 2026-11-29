// Keine Wochenstunden-Vorgabe in Oberfläche und Planungslogik. Ausführen: npm run test:ui
import assert from "node:assert/strict"
import { readdirSync, readFileSync } from "node:fs"
import { test } from "node:test"

test("Wochenstunden kommen in Oberfläche, Datenmodell und Startdaten nicht mehr vor", () => {
  const files = (readdirSync("src", { recursive: true }) as string[]).filter(
    (path) => /\.(tsx?|json)$/.test(path) && !path.startsWith("Dienstplan_V1_6_5_Fix"),
  )
  assert.ok(files.length > 20)
  for (const path of files) {
    assert.doesNotMatch(readFileSync(`src/${path}`, "utf8"), /weeklyHours|Wochenstunden|40[ -]Stunden/, path)
  }
})
