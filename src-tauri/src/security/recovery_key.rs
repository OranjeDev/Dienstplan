//! Wiederherstellungsschlüssel: 256 Bit Zufall, für Menschen lesbar dargestellt.
//!
//! Darstellung: Base32 ohne mehrdeutige Zeichen (Crockford-Alphabet), in
//! Vierergruppen, plus einer Prüfgruppe zur Erkennung von Tippfehlern. Die
//! Prüfgruppe ist **keine** Sicherheitsfunktion; die Sicherheit liegt allein
//! in den 256 Bit Zufall. Der Schlüssel ist unabhängig von jedem Passwort.

use super::crypto::{self, KEY_LEN};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// 32 Byte = 256 Bit = 51,2 Zeichen zu 5 Bit → 52 Zeichen (4 Füllbits).
const DATA_CHARS: usize = 52;
const GROUP: usize = 4;
pub const DATA_GROUPS: usize = DATA_CHARS / GROUP;
const CHECK_CHARS: usize = 4;

pub struct RecoveryKey(Zeroizing<[u8; KEY_LEN]>);

impl RecoveryKey {
    pub fn generate() -> Result<Self, String> {
        Ok(RecoveryKey(Zeroizing::new(
            crypto::random_bytes::<KEY_LEN>()?,
        )))
    }

    pub fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        RecoveryKey(Zeroizing::new(bytes))
    }

    pub fn bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }

    /// Gekürzter Fingerabdruck als Kennung (kein Geheimnis, nicht umkehrbar).
    pub fn key_id(&self) -> String {
        let digest = Sha256::digest(self.0.as_ref());
        crypto::to_hex(&digest[..8])
    }

    fn data_chars(&self) -> String {
        let mut bits: u32 = 0;
        let mut count = 0u32;
        let mut text = String::with_capacity(DATA_CHARS);
        for byte in self.0.iter() {
            bits = (bits << 8) | u32::from(*byte);
            count += 8;
            while count >= 5 {
                let index = (bits >> (count - 5)) & 0x1f;
                text.push(ALPHABET[index as usize] as char);
                count -= 5;
            }
            bits &= (1 << count) - 1;
        }
        if count > 0 {
            let index = (bits << (5 - count)) & 0x1f;
            text.push(ALPHABET[index as usize] as char);
        }
        text
    }

    fn check_chars(&self) -> String {
        let digest = Sha256::digest(self.0.as_ref());
        let mut value =
            (u32::from(digest[0]) << 16) | (u32::from(digest[1]) << 8) | u32::from(digest[2]);
        let mut text = String::new();
        for _ in 0..CHECK_CHARS {
            text.push(ALPHABET[(value & 0x1f) as usize] as char);
            value >>= 5;
        }
        text
    }

    /// `XXXX-XXXX-…` (13 Datengruppen + 1 Prüfgruppe).
    pub fn display(&self) -> String {
        let mut text = self.data_chars();
        text.push_str(&self.check_chars());
        text.as_bytes()
            .chunks(GROUP)
            .map(|chunk| std::str::from_utf8(chunk).unwrap_or(""))
            .collect::<Vec<_>>()
            .join("-")
    }

    /// Datengruppe `index` (0-basiert) für die Bestätigungsabfrage.
    pub fn group(&self, index: usize) -> Option<String> {
        let data = self.data_chars();
        data.as_bytes()
            .chunks(GROUP)
            .nth(index)
            .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let invalid = || {
            "Der Wiederherstellungsschlüssel ist ungültig. Bitte die Eingabe prüfen.".to_string()
        };
        let normalized: String = text
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(|c| match c.to_ascii_uppercase() {
                'I' | 'L' => '1',
                'O' => '0',
                other => other,
            })
            .collect();
        if normalized.len() != DATA_CHARS + CHECK_CHARS {
            return Err(invalid());
        }
        let mut bits: u32 = 0;
        let mut count = 0u32;
        let mut bytes = Vec::with_capacity(KEY_LEN);
        for c in normalized.bytes().take(DATA_CHARS) {
            let value = ALPHABET.iter().position(|a| *a == c).ok_or_else(invalid)? as u32;
            bits = (bits << 5) | value;
            count += 5;
            if count >= 8 {
                bytes.push((bits >> (count - 8)) as u8);
                count -= 8;
                bits &= (1 << count) - 1;
            }
        }
        if bytes.len() != KEY_LEN || bits != 0 {
            return Err(invalid());
        }
        let array = <[u8; KEY_LEN]>::try_from(bytes.as_slice()).map_err(|_| invalid())?;
        let key = RecoveryKey::from_bytes(array);
        if normalized[DATA_CHARS..] != key.check_chars() {
            return Err(invalid());
        }
        Ok(key)
    }
}

impl std::fmt::Debug for RecoveryKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RecoveryKey(<verborgen>)")
    }
}
