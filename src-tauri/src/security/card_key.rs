//! Geheimer Schlüssel für die Kartenkennungen.
//!
//! Gespeichert wird in der Datenbank nur `HMAC-SHA-256(Schlüssel, Kennung)`.
//! Der 256-Bit-Zufallsschlüssel liegt **außerhalb** der Datenbank in
//! `<datenbank>.cardkey` und ist mit Windows DPAPI an das Windows-Benutzerkonto
//! gebunden. Eine kopierte Datenbank (oder ein Backup) allein verrät deshalb
//! keine Kartennummern. Wer im selben Windows-Konto arbeitet, kann den
//! Schlüssel entschlüsseln – davor schützt dieses Verfahren nicht.
//!
//! Es gibt keinen Ersatzweg ohne DPAPI: Auf anderen Plattformen schlägt der
//! Zugriff fehl.

use super::crypto;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::fs;
use std::io::Write;
use std::path::Path;
use zeroize::Zeroizing;

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct KeyFile {
    version: u32,
    key_id: String,
    protected: String,
}

pub struct CardKey {
    id: String,
    secret: Zeroizing<[u8; 32]>,
}

fn broken() -> String {
    "Die Kartenschlüsseldatei ist beschädigt oder gehört zu einem anderen Windows-Konto. Es wird nichts neu erzeugt.".to_string()
}

impl CardKey {
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Prüfwert einer (bereits normalisierten) Kartenkennung als Hex-Text.
    pub fn mac(&self, normalized_card: &str) -> String {
        let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(self.secret.as_ref())
            .expect("HMAC akzeptiert jede Schlüssellänge");
        mac.update(b"dienstplan/card/v1|");
        mac.update(normalized_card.as_bytes());
        crypto::to_hex(&mac.finalize().into_bytes())
    }

    /// `Ok(None)`, wenn noch keine Datei existiert; beschädigt ist ein Fehler.
    pub fn load(path: &Path) -> Result<Option<CardKey>, String> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(format!(
                    "Die Kartenschlüsseldatei konnte nicht gelesen werden: {error}"
                ))
            }
        };
        let file: KeyFile = serde_json::from_str(&text).map_err(|_| broken())?;
        if file.version != VERSION {
            return Err(broken());
        }
        let protected = crypto::from_hex(&file.protected).map_err(|_| broken())?;
        let plain = Zeroizing::new(super::dpapi::unprotect(&protected).map_err(|_| broken())?);
        let secret = <[u8; 32]>::try_from(plain.as_slice()).map_err(|_| broken())?;
        Ok(Some(CardKey {
            id: file.key_id,
            secret: Zeroizing::new(secret),
        }))
    }

    /// Lädt den Schlüssel oder legt ihn **einmalig** an, wenn keine Datei da ist.
    /// Eine vorhandene Datei wird nie überschrieben.
    pub fn load_or_create(path: &Path) -> Result<CardKey, String> {
        if let Some(key) = CardKey::load(path)? {
            return Ok(key);
        }
        let secret = Zeroizing::new(crypto::random_bytes::<32>()?);
        let key_id = crypto::to_hex(&crypto::random_bytes::<8>()?);
        let protected = super::dpapi::protect(secret.as_ref())?;
        let text = serde_json::to_string_pretty(&KeyFile {
            version: VERSION,
            key_id: key_id.clone(),
            protected: crypto::to_hex(&protected),
        })
        .map_err(|_| "Die Kartenschlüsseldatei konnte nicht erzeugt werden.".to_string())?;
        let write = || -> std::io::Result<()> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()
        };
        write().map_err(|error| {
            format!("Die Kartenschlüsseldatei konnte nicht gespeichert werden: {error}")
        })?;
        Ok(CardKey { id: key_id, secret })
    }
}
