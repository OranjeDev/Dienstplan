// Release-Skripte und Updater-Konfiguration. Ausführen: npm run test:release
// Alle Namen sind erfunden.
import assert from "node:assert/strict"
import { createHash, createPrivateKey, createPublicKey, sign } from "node:crypto"
import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { test } from "node:test"
import { ENDPOINT, checkRelease } from "../../scripts/release/check-release.mjs"
import { buildLatestJson, verifyUpdaterSignature } from "../../scripts/release/latest-json.mjs"
import { countNamesIn, loadNames, scan } from "../../scripts/release/personal-data.mjs"

const tempDir = () => fs.mkdtempSync(path.join(os.tmpdir(), "dienstplan-release-test-"))

function project({ version = "1.2.3", cargo = version, pubkey = "key", notes = "Neu" } = {}) {
  const root = tempDir()
  const write = (file, content) => {
    fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true })
    fs.writeFileSync(path.join(root, file), content)
  }
  write("package.json", JSON.stringify({ version }))
  write("package-lock.json", JSON.stringify({ version, packages: { "": { version } } }))
  write(
    "src-tauri/tauri.conf.json",
    JSON.stringify({ version, plugins: { updater: { pubkey, endpoints: [ENDPOINT], requireSignedVersion: true } } }),
  )
  write("src-tauri/Cargo.toml", `[package]\r\nname = "dienstplan"\r\nversion = "${cargo}"\r\n\r\n[dependencies]\r\n`)
  write("src-tauri/Cargo.lock", `[[package]]\nname = "dienstplan"\nversion = "${cargo}"\n`)
  if (notes) write(`release-notes/v${version}.md`, notes)
  return root
}

test("stimmiges Projekt ist freigabefähig", () => {
  assert.deepEqual(checkRelease(project(), "v1.2.3").problems, [])
})

test("abweichende Versionen, falsches Tag, fehlender Schlüssel und fehlende Notizen fallen auf", () => {
  assert.match(checkRelease(project({ cargo: "1.2.2" }), "v1.2.3").problems[0], /stimmen nicht überein/)
  assert.match(checkRelease(project(), "v1.2.4").problems[0], /passt nicht zur Version/)
  assert.match(checkRelease(project({ pubkey: "" }), "v1.2.3").problems[0], /öffentliche Signaturschlüssel/)
  assert.match(checkRelease(project({ notes: "" }), "v1.2.3").problems[0], /Release-Notizen/)
})

test("das echte Projekt hat übereinstimmende Versionen", () => {
  assert.deepEqual(checkRelease(process.cwd()).problems, [])
})

test("Updater-Konfiguration: nur HTTPS-Endpunkt, Signaturversion Pflicht, nur NSIS", () => {
  const config = JSON.parse(fs.readFileSync("src-tauri/tauri.conf.json", "utf8"))
  const updater = config.plugins.updater
  assert.deepEqual(updater.endpoints, [ENDPOINT])
  assert.equal(updater.requireSignedVersion, true)
  assert.deepEqual(config.bundle.targets, ["nsis"])
  assert.equal(config.identifier, "de.dienstplan.app", "Die Kennung bestimmt den Datenbankordner.")
  for (const key of Object.keys(updater)) assert.doesNotMatch(key, /dangerous|allowDowngrades/i)
})

test("das Backend bettet keine Mitarbeiterliste ein", () => {
  for (const file of fs.readdirSync("src-tauri/src", { recursive: true })) {
    if (!String(file).endsWith(".rs")) continue
    assert.doesNotMatch(fs.readFileSync(path.join("src-tauri/src", String(file)), "utf8"), /employees\.seed/, String(file))
  }
})

const names = [{ first: "Erika", last: "Beispielfrau" }]

test("Namensprüfung findet Namen in Text, JSON und UTF-16", () => {
  const found = (text, encoding = "utf8") => countNamesIn(Buffer.from(text, encoding), names)
  assert.equal(found("Dienst: Beispielfrau, früh"), 1)
  assert.equal(found('{"lastName": "Beispielfrau"}'), 1)
  assert.equal(found("xxErika Beispielfrauxx"), 1)
  assert.equal(found("Erika Beispielfrau", "utf16le"), 1)
  assert.equal(found("Erika allein und Beispielfrauenhaus"), 0)
})

test("Namensprüfung meldet Datenbanken und gibt keine Namen aus", () => {
  const dir = tempDir()
  fs.writeFileSync(path.join(dir, "dienstplan.db"), "leer")
  fs.writeFileSync(path.join(dir, "app.js"), "const x = 'Beispielfrau'")
  const { files, findings } = scan([dir], names)
  assert.equal(files, 2)
  assert.equal(findings.length, 2)
  assert.doesNotMatch(findings.map((finding) => finding.reason).join(" "), /Beispielfrau/)
})

test("Namensprüfung ohne Namensliste schlägt fehl", () => {
  const file = path.join(tempDir(), "namen.json")
  fs.writeFileSync(file, "[]")
  assert.throws(() => loadNames(file), /Keine Namen/)
})

// Öffentlich bekannter Testschlüssel aus RFC 8032 (Abschnitt 7.1, Test 1), kein Geheimnis.
const testKey = createPrivateKey({
  key: Buffer.from("302e020100300506032b657004220420" + "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60", "hex"),
  format: "der",
  type: "pkcs8",
})
const keyId = Buffer.from("0102030405060708", "hex")
const encode = (lines) => Buffer.from(lines.join("\n")).toString("base64")
const testPubkey = encode([
  "untrusted comment: test",
  Buffer.concat([Buffer.from("Ed"), keyId, createPublicKey(testKey).export({ format: "der", type: "spki" }).subarray(12)]).toString("base64"),
])

function signLikeTauri(data, version) {
  const signature = sign(null, createHash("blake2b512").update(data).digest(), testKey)
  const trusted = `timestamp:1\tfile:setup.exe\tversion:${version}`
  return encode([
    "untrusted comment: test",
    Buffer.concat([Buffer.from("ED"), keyId, signature]).toString("base64"),
    `trusted comment: ${trusted}`,
    sign(null, Buffer.concat([signature, Buffer.from(trusted)]), testKey).toString("base64"),
  ])
}

test("Signaturprüfung akzeptiert nur passende Datei, Version und Schlüssel", () => {
  const data = Buffer.from("installer")
  const signature = signLikeTauri(data, "1.2.3")
  verifyUpdaterSignature(data, signature, testPubkey, "1.2.3")
  assert.throws(() => verifyUpdaterSignature(Buffer.from("verändert"), signature, testPubkey, "1.2.3"), /passt nicht/)
  assert.throws(() => verifyUpdaterSignature(data, signature, testPubkey, "1.2.4"), /Signierte Version/)
  assert.throws(() => verifyUpdaterSignature(data, signature, "", "1.2.3"), /ungültig/)
  assert.throws(() => verifyUpdaterSignature(data, "", testPubkey, "1.2.3"), /ungültig/)
})

test("latest.json verweist auf das Release-Repository", () => {
  const latest = buildLatestJson({
    version: "1.2.3",
    notes: " Neu ",
    signature: "abc\n",
    fileName: "dienstplan_1.2.3_x64-setup.exe",
    date: new Date("2026-03-01T00:00:00Z"),
  })
  assert.equal(latest.notes, "Neu")
  assert.equal(latest.platforms["windows-x86_64-nsis"].signature, "abc")
  assert.equal(
    latest.platforms["windows-x86_64"].url,
    "https://github.com/OranjeDev/Dienstplan-Releases/releases/download/v1.2.3/dienstplan_1.2.3_x64-setup.exe",
  )
  assert.throws(() => buildLatestJson({ version: "1.2.3", notes: "", signature: "", fileName: "a b.exe", date: new Date() }))
})
