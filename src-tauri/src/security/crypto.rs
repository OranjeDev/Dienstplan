//! Kryptografische Bausteine (Phase 7 / Schritt 6, Phase 1).
//!
//! Es wird **keine eigene Kryptografie** implementiert, sondern ausschließlich
//! etablierte Bibliotheken verwendet (siehe `docs/security-architecture.md`):
//!
//! - Argon2id (`argon2`) leitet aus dem Passwort einen Schlüssel ab,
//! - XChaCha20-Poly1305 (`chacha20poly1305`) verschlüsselt und authentifiziert,
//! - HKDF-SHA256 (`hkdf`) leitet den Schlüssel aus dem Wiederherstellungsschlüssel ab,
//! - der Betriebssystem-Zufallsgenerator (`rand::rngs::OsRng`) erzeugt alle Schlüssel.
//!
//! Geheimnisse liegen in `Zeroizing`-Puffern und werden beim Verwerfen
//! überschrieben. Kein Typ hier implementiert `Debug` mit Inhalt.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use rand::TryRngCore;
use sha2::Sha256;
use zeroize::Zeroizing;

pub const KEY_LEN: usize = 32;
pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 24;

/// 256-Bit-Schlüssel, wird beim Verwerfen überschrieben.
pub type Key = Zeroizing<[u8; KEY_LEN]>;

/// Argon2id-Parameter. Die Produktionswerte stammen aus
/// `docs/security-architecture.md` (Abschnitt 4.2): 64 MiB, 3 Durchläufe,
/// Parallelität 1, 32 Byte Ausgabe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KdfParams {
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl KdfParams {
    pub const PRODUCTION: KdfParams = KdfParams {
        memory_kib: 64 * 1024,
        iterations: 3,
        parallelism: 1,
    };

    /// Nur für Tests: sehr schwache Parameter, damit die Testsuite schnell
    /// bleibt. Wird in Produktivcode nie verwendet.
    #[cfg(test)]
    pub const FAST_FOR_TESTS: KdfParams = KdfParams {
        memory_kib: 8,
        iterations: 1,
        parallelism: 1,
    };

    /// Grenzen für aus dem Keystore gelesene Parameter, damit eine
    /// manipulierte Datei keinen unbegrenzten Speicher oder keine
    /// unbegrenzte Rechenzeit anfordern kann.
    pub fn is_plausible(&self) -> bool {
        (8..=1_048_576).contains(&self.memory_kib)
            && (1..=20).contains(&self.iterations)
            && (1..=8).contains(&self.parallelism)
    }
}

pub fn random_bytes<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0u8; N];
    rand::rngs::OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| "Der Zufallsgenerator des Betriebssystems ist nicht verfügbar.".to_string())?;
    Ok(bytes)
}

pub fn random_key() -> Result<Key, String> {
    Ok(Zeroizing::new(random_bytes::<KEY_LEN>()?))
}

/// Argon2id: Passwort → Hüllenschlüssel.
pub fn derive_password_key(
    password: &[u8],
    salt: &[u8; SALT_LEN],
    params: &KdfParams,
) -> Result<Key, String> {
    if !params.is_plausible() {
        return Err("Ungültige Schlüsselableitungsparameter.".to_string());
    }
    let argon_params = Params::new(
        params.memory_kib,
        params.iterations,
        params.parallelism,
        Some(KEY_LEN),
    )
    .map_err(|_| "Ungültige Schlüsselableitungsparameter.".to_string())?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let mut output = Zeroizing::new([0u8; KEY_LEN]);
    argon
        .hash_password_into(password, salt, output.as_mut())
        .map_err(|_| "Die Schlüsselableitung ist fehlgeschlagen.".to_string())?;
    Ok(output)
}

/// HKDF-SHA256: Wiederherstellungsschlüssel (256 Bit Zufall) → Hüllenschlüssel.
pub fn derive_recovery_key(secret: &[u8; KEY_LEN], salt: &[u8; SALT_LEN]) -> Key {
    let hkdf = Hkdf::<Sha256>::new(Some(salt), secret);
    let mut output = Zeroizing::new([0u8; KEY_LEN]);
    hkdf.expand(b"dienstplan/keystore/v1/recovery-kek", output.as_mut())
        .expect("32 Byte sind für HKDF-SHA256 zulässig");
    output
}

pub struct Sealed {
    pub nonce: [u8; NONCE_LEN],
    pub ciphertext: Vec<u8>,
}

/// Verschlüsselt und authentifiziert. `aad` wird mitauthentifiziert (aber nicht
/// verschlüsselt), sodass eine Änderung von Konto, Name oder Rolle in der
/// Keystore-Datei beim Entschlüsseln auffällt.
pub fn seal(key: &Key, aad: &[u8], plaintext: &[u8]) -> Result<Sealed, String> {
    let nonce = random_bytes::<NONCE_LEN>()?;
    let cipher = XChaCha20Poly1305::new(key.as_ref().into());
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| "Verschlüsselung fehlgeschlagen.".to_string())?;
    Ok(Sealed { nonce, ciphertext })
}

/// Entschlüsselt. Ein falscher Schlüssel, geänderte Daten oder geänderte
/// `aad` liefern denselben, nicht unterscheidbaren Fehler.
pub fn open(
    key: &Key,
    aad: &[u8],
    nonce: &[u8; NONCE_LEN],
    ciphertext: &[u8],
) -> Result<Zeroizing<Vec<u8>>, ()> {
    let cipher = XChaCha20Poly1305::new(key.as_ref().into());
    cipher
        .decrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| ())
}

pub fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(DIGITS[(byte >> 4) as usize] as char);
        text.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    text
}

pub fn from_hex(text: &str) -> Result<Vec<u8>, String> {
    if !text.len().is_multiple_of(2) {
        return Err("Ungültige Hexadezimaldaten.".to_string());
    }
    let digit = |c: u8| -> Result<u8, String> {
        match c {
            b'0'..=b'9' => Ok(c - b'0'),
            b'a'..=b'f' => Ok(c - b'a' + 10),
            b'A'..=b'F' => Ok(c - b'A' + 10),
            _ => Err("Ungültige Hexadezimaldaten.".to_string()),
        }
    };
    text.as_bytes()
        .chunks(2)
        .map(|pair| Ok((digit(pair[0])? << 4) | digit(pair[1])?))
        .collect()
}

pub fn from_hex_array<const N: usize>(text: &str) -> Result<[u8; N], String> {
    let bytes = from_hex(text)?;
    <[u8; N]>::try_from(bytes.as_slice())
        .map_err(|_| "Ungültige Länge der Schlüsseldaten.".to_string())
}
