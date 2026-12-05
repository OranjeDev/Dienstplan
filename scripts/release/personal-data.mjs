// Sucht Mitarbeiternamen und Datenbankdateien in allem, was veröffentlicht wird.
// Gibt nie Namen aus, nur Dateipfade und Trefferzahlen (CI-Protokolle).
//
//   node scripts/release/personal-data.mjs <Datei oder Ordner> …
//
// Die Namensliste stammt aus src/data/employees.seed.json (nur im privaten Repository).

import fs from "node:fs"
import path from "node:path"
import { fileURLToPath } from "node:url"

export const DEFAULT_NAMES_FILE = "src/data/employees.seed.json"
const FORBIDDEN_FILES = /(\.(db|db3|sqlite|sqlite3|db-wal|db-shm|keystore|cardkey)|employees\.seed\.json)$/i

export function loadNames(file = DEFAULT_NAMES_FILE) {
  const names = JSON.parse(fs.readFileSync(file, "utf8")).map((entry) => ({
    first: String(entry.firstName ?? "").trim(),
    last: String(entry.lastName ?? "").trim(),
  }))
  // Fehlschlagen statt eine wirkungslose Prüfung als bestanden zu melden.
  if (!names.some((name) => name.last)) throw new Error(`Keine Namen zum Prüfen in ${file}.`)
  return names
}

const isLetter = (character) => character !== undefined && /\p{L}/u.test(character)

function containsWord(text, word) {
  for (let at = text.indexOf(word); at >= 0; at = text.indexOf(word, at + 1)) {
    if (!isLetter(text[at - 1]) && !isLetter(text[at + word.length])) return true
  }
  return false
}

/**
 * Anzahl der Personen, deren Name im Inhalt vorkommt: Nachname als eigenes Wort,
 * Vor- und Nachname zusammen oder der Nachname als Wert eines Datensatzes.
 * Vornamen allein zählen nicht (zu viele Zufallstreffer).
 */
export function countNamesIn(buffer, names) {
  // Rust- und Web-Inhalte sind UTF-8, Windows-Ressourcen und Installer-Texte UTF-16.
  const texts = [buffer.toString("utf8"), buffer.toString("utf16le"), buffer.subarray(1).toString("utf16le")]
  return names.filter(({ first, last }) => {
    if (!last) return false
    const phrases = [`"lastName": "${last}"`, `"lastName":"${last}"`]
    if (first) phrases.push(`${first} ${last}`, `${last}, ${first}`, `${first}${last}`, `${last}${first}`)
    return texts.some((text) => containsWord(text, last) || phrases.some((phrase) => text.includes(phrase)))
  }).length
}

function* walk(target) {
  if (fs.statSync(target).isDirectory()) {
    for (const entry of fs.readdirSync(target)) yield* walk(path.join(target, entry))
  } else {
    yield target
  }
}

export function scan(targets, names) {
  const findings = []
  let files = 0
  for (const target of targets) {
    for (const file of walk(target)) {
      files += 1
      if (FORBIDDEN_FILES.test(file)) findings.push({ file, reason: "unzulässige Datendatei" })
      const count = countNamesIn(fs.readFileSync(file), names)
      if (count > 0) findings.push({ file, reason: `${count} Name(n) aus der Mitarbeiterliste` })
    }
  }
  return { files, findings }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const targets = process.argv.slice(2)
  if (targets.length === 0) throw new Error("Bitte mindestens eine Datei oder einen Ordner angeben.")
  const { files, findings } = scan(targets, loadNames())
  if (files === 0) throw new Error("Es wurde keine Datei geprüft.")
  for (const { file, reason } of findings) console.error(`FEHLER ${file}: ${reason}`)
  console.log(`${files} Datei(en) geprüft, ${findings.length} Fund(e).`)
  process.exit(findings.length > 0 ? 1 : 0)
}
