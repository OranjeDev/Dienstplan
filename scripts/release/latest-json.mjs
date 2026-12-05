// Prüft die Signatur des Installers gegen den öffentlichen Schlüssel der App und
// erzeugt daraus latest.json.
//
//   node scripts/release/latest-json.mjs <Installer.exe> <Ausgabeordner>
//
// Passt der private Schlüssel (GitHub-Secret) nicht zum öffentlichen Schlüssel in
// tauri.conf.json, würde jede installierte App das Update ablehnen. Das fällt
// hier auf, bevor etwas veröffentlicht wird.

import { createHash, createPublicKey, verify } from "node:crypto"
import fs from "node:fs"
import path from "node:path"
import { fileURLToPath } from "node:url"
import { RELEASE_REPO, notesPath, readVersions } from "./check-release.mjs"

const fromBase64 = (text) => Buffer.from(text.trim(), "base64")

/** Zeilen einer Minisign-Datei, wie Tauri sie zusätzlich base64-kodiert ablegt. */
const minisignLines = (encoded) => fromBase64(encoded).toString("utf8").split(/\r?\n/)

/** Wirft, wenn die Signatur nicht zu Datei, Schlüssel und Version passt. */
export function verifyUpdaterSignature(data, signature, pubkey, version) {
  const keyBytes = fromBase64(minisignLines(pubkey)[1] ?? "")
  if (keyBytes.length !== 42) throw new Error("Der öffentliche Schlüssel ist ungültig.")
  const lines = minisignLines(signature)
  const signatureBytes = fromBase64(lines[1] ?? "")
  const trusted = (lines[2] ?? "").replace(/^trusted comment: /, "")
  const globalSignature = fromBase64(lines[3] ?? "")
  if (signatureBytes.length !== 74 || globalSignature.length !== 64) throw new Error("Die Signaturdatei ist ungültig.")
  if (!signatureBytes.subarray(2, 10).equals(keyBytes.subarray(2, 10))) {
    throw new Error("Die Signatur stammt von einem anderen Schlüssel als dem in tauri.conf.json.")
  }

  const key = createPublicKey({
    // DER-Vorspann eines Ed25519-Schlüssels (SubjectPublicKeyInfo).
    key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), keyBytes.subarray(10)]),
    format: "der",
    type: "spki",
  })
  const raw = signatureBytes.subarray(10)
  // „ED“: signiert wird der BLAKE2b-Hash der Datei, „Ed“: die Datei selbst.
  const algorithm = signatureBytes.subarray(0, 2).toString("ascii")
  const message = algorithm === "ED" ? createHash("blake2b512").update(data).digest() : data
  if (!verify(null, message, key, raw)) throw new Error("Die Signatur passt nicht zur Installationsdatei.")
  if (!verify(null, Buffer.concat([raw, Buffer.from(trusted, "utf8")]), key, globalSignature)) {
    throw new Error("Der signierte Kommentar wurde verändert.")
  }
  const signedVersion = trusted.split("\t").find((part) => part.startsWith("version:"))?.slice("version:".length)
  if (signedVersion !== version) {
    throw new Error(`Signierte Version "${signedVersion ?? "keine"}" passt nicht zu ${version}.`)
  }
}

export function buildLatestJson({ version, notes, signature, fileName, date }) {
  // GitHub ersetzt Leerzeichen in Dateinamen; die Adresse würde dann nicht stimmen.
  if (!/^[A-Za-z0-9._-]+$/.test(fileName)) throw new Error(`Unerwarteter Dateiname: ${fileName}`)
  const entry = {
    signature: signature.trim(),
    url: `https://github.com/${RELEASE_REPO}/releases/download/v${version}/${fileName}`,
  }
  return {
    version,
    notes: notes.trim(),
    pub_date: date.toISOString(),
    platforms: { "windows-x86_64-nsis": entry, "windows-x86_64": entry },
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [installer, outputDir] = process.argv.slice(2)
  if (!installer || !outputDir) throw new Error("Aufruf: latest-json.mjs <Installer.exe> <Ausgabeordner>")
  const root = process.cwd()
  const version = readVersions(root)["src-tauri/tauri.conf.json"]
  const config = JSON.parse(fs.readFileSync(path.join(root, "src-tauri/tauri.conf.json"), "utf8"))
  const signature = fs.readFileSync(`${installer}.sig`, "utf8")
  verifyUpdaterSignature(fs.readFileSync(installer), signature, config.plugins.updater.pubkey, version)

  const latest = buildLatestJson({
    version,
    notes: fs.readFileSync(path.join(root, notesPath(version)), "utf8"),
    signature,
    fileName: path.basename(installer),
    date: new Date(),
  })
  fs.mkdirSync(outputDir, { recursive: true })
  fs.writeFileSync(path.join(outputDir, "latest.json"), `${JSON.stringify(latest, null, 2)}\n`)
  console.log(`Signatur geprüft, latest.json für Version ${version} erstellt.`)
}
