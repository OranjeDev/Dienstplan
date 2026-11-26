//! Schlüsselhüllen (Keystore) nach `docs/security-architecture.md`, Abschnitt 4.2.
//!
//! Der zufällige Datenbankschlüssel (DEK) liegt **nie im Klartext** vor. Er
//! ist mehrfach verschlüsselt („Hüllen“): je Benutzerkonto mit einem Schlüssel
//! aus dessen **eigenem Passwort** (Argon2id) und einmal mit einem Schlüssel
//! aus dem Wiederherstellungsschlüssel. Die Passwortprüfung **ist** das
//! Entschlüsseln der Hülle (Entscheidung D1, Variante B): Es gibt keinen
//! separaten Passwort-Hash, den man umgehen könnte.
//!
//! Konto, Benutzername und Rolle sind als zusätzliche authentifizierte Daten
//! (AAD) an die Hülle gebunden. Wer in der Datei die Rolle ändert, macht die
//! Hülle unlesbar.
//!
//! Stand Phase 1: Die Datenbank ist noch **nicht** verschlüsselt (SQLCipher
//! folgt in einer späteren Phase), der DEK ist erzeugt und gesichert, wird
//! aber noch nicht auf die Datenbank angewendet. Die Windows-DPAPI-Schicht
//! um die Passworthüllen ist ebenfalls einer späteren Phase vorbehalten.

use super::access::Role;
use super::crypto::{self, KdfParams, Key, NONCE_LEN, SALT_LEN};
use super::recovery_key::RecoveryKey;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::Path;
use zeroize::Zeroizing;

pub const KEYSTORE_VERSION: u32 = 1;
pub const MAX_USERS: usize = 2;

/// Der entschlüsselte Datenbankschlüssel.
pub type Dek = Key;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSlot {
    pub user_id: String,
    pub username: String,
    pub role: Role,
    pub kdf: KdfParams,
    pub salt: String,
    pub nonce: String,
    pub ciphertext: String,
    #[serde(default)]
    pub failed_attempts: u32,
    #[serde(default)]
    pub locked_until_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoverySlot {
    pub key_id: String,
    pub salt: String,
    pub nonce: String,
    pub ciphertext: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Keystore {
    pub version: u32,
    pub created_at: String,
    pub recovery: RecoverySlot,
    pub users: Vec<UserSlot>,
}

/// Ergebnis eines Entsperrversuchs. Bewusst nicht unterscheidbar, ob der
/// Benutzer unbekannt oder das Passwort falsch war.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnlockError {
    Invalid,
    Locked { retry_after_secs: u64 },
}

fn user_aad(user_id: &str, username: &str, role: Role) -> Vec<u8> {
    format!(
        "dienstplan/keystore/v1/user|{user_id}|{}|{}",
        username.to_lowercase(),
        role.as_db()
    )
    .into_bytes()
}

fn recovery_aad(key_id: &str) -> Vec<u8> {
    format!("dienstplan/keystore/v1/recovery|{key_id}").into_bytes()
}

fn seal_user_slot(
    user_id: &str,
    username: &str,
    role: Role,
    password: &str,
    dek: &Dek,
    params: &KdfParams,
) -> Result<UserSlot, String> {
    let salt = crypto::random_bytes::<SALT_LEN>()?;
    let kek = crypto::derive_password_key(password.as_bytes(), &salt, params)?;
    let sealed = crypto::seal(&kek, &user_aad(user_id, username, role), dek.as_ref())?;
    Ok(UserSlot {
        user_id: user_id.to_string(),
        username: username.to_string(),
        role,
        kdf: *params,
        salt: crypto::to_hex(&salt),
        nonce: crypto::to_hex(&sealed.nonce),
        ciphertext: crypto::to_hex(&sealed.ciphertext),
        failed_attempts: 0,
        locked_until_unix: 0,
    })
}

fn dek_from_plain(plain: Zeroizing<Vec<u8>>) -> Result<Dek, ()> {
    let array = <[u8; crypto::KEY_LEN]>::try_from(plain.as_slice()).map_err(|_| ())?;
    Ok(Zeroizing::new(array))
}

impl Keystore {
    /// Legt einen neuen Keystore mit neuem DEK, dem ersten Konto und einem
    /// frischen Wiederherstellungsschlüssel an. Nichts wird gespeichert.
    pub fn create(
        user_id: &str,
        username: &str,
        role: Role,
        password: &str,
        params: &KdfParams,
        created_at: &str,
    ) -> Result<(Keystore, Dek, RecoveryKey), String> {
        let dek = crypto::random_key()?;
        let recovery_key = RecoveryKey::generate()?;
        let slot = seal_user_slot(user_id, username, role, password, &dek, params)?;
        let key_id = recovery_key.key_id();
        let salt = crypto::random_bytes::<SALT_LEN>()?;
        let kek = crypto::derive_recovery_key(recovery_key.bytes(), &salt);
        let sealed = crypto::seal(&kek, &recovery_aad(&key_id), dek.as_ref())?;
        let keystore = Keystore {
            version: KEYSTORE_VERSION,
            created_at: created_at.to_string(),
            recovery: RecoverySlot {
                key_id,
                salt: crypto::to_hex(&salt),
                nonce: crypto::to_hex(&sealed.nonce),
                ciphertext: crypto::to_hex(&sealed.ciphertext),
            },
            users: vec![slot],
        };
        Ok((keystore, dek, recovery_key))
    }

    pub fn slot_by_username(&self, username: &str) -> Option<&UserSlot> {
        let wanted = username.trim().to_lowercase();
        self.users
            .iter()
            .find(|slot| slot.username.to_lowercase() == wanted)
    }

    pub fn slot_by_id(&self, user_id: &str) -> Option<&UserSlot> {
        self.users.iter().find(|slot| slot.user_id == user_id)
    }

    fn slot_by_id_mut(&mut self, user_id: &str) -> Option<&mut UserSlot> {
        self.users.iter_mut().find(|slot| slot.user_id == user_id)
    }

    fn open_slot(slot: &UserSlot, password: &str) -> Result<Dek, ()> {
        let salt = crypto::from_hex_array::<SALT_LEN>(&slot.salt).map_err(|_| ())?;
        let nonce = crypto::from_hex_array::<NONCE_LEN>(&slot.nonce).map_err(|_| ())?;
        let ciphertext = crypto::from_hex(&slot.ciphertext).map_err(|_| ())?;
        let kek =
            crypto::derive_password_key(password.as_bytes(), &salt, &slot.kdf).map_err(|_| ())?;
        let plain = crypto::open(
            &kek,
            &user_aad(&slot.user_id, &slot.username, slot.role),
            &nonce,
            &ciphertext,
        )?;
        dek_from_plain(plain)
    }

    /// Entsperrt mit Benutzername und Passwort. Bei unbekanntem Benutzer läuft
    /// trotzdem eine Schlüsselableitung (kein Zeitunterschied, kein Hinweis auf
    /// die Existenz des Kontos).
    pub fn unlock(
        &self,
        username: &str,
        password: &str,
        now_unix: u64,
    ) -> Result<(UserSlot, Dek), UnlockError> {
        let Some(slot) = self.slot_by_username(username) else {
            let params = self
                .users
                .first()
                .map(|slot| slot.kdf)
                .unwrap_or(KdfParams::PRODUCTION);
            if let Ok(salt) = crypto::random_bytes::<SALT_LEN>() {
                let _ = crypto::derive_password_key(password.as_bytes(), &salt, &params);
            }
            return Err(UnlockError::Invalid);
        };
        if slot.locked_until_unix > now_unix {
            return Err(UnlockError::Locked {
                retry_after_secs: slot.locked_until_unix - now_unix,
            });
        }
        match Self::open_slot(slot, password) {
            Ok(dek) => Ok((slot.clone(), dek)),
            Err(()) => Err(UnlockError::Invalid),
        }
    }

    /// Entsperrt mit dem Wiederherstellungsschlüssel.
    pub fn unlock_recovery(&self, key: &RecoveryKey) -> Result<Dek, ()> {
        let salt = crypto::from_hex_array::<SALT_LEN>(&self.recovery.salt).map_err(|_| ())?;
        let nonce = crypto::from_hex_array::<NONCE_LEN>(&self.recovery.nonce).map_err(|_| ())?;
        let ciphertext = crypto::from_hex(&self.recovery.ciphertext).map_err(|_| ())?;
        let kek = crypto::derive_recovery_key(key.bytes(), &salt);
        let plain = crypto::open(
            &kek,
            &recovery_aad(&self.recovery.key_id),
            &nonce,
            &ciphertext,
        )?;
        dek_from_plain(plain)
    }

    /// Ersetzt die Wiederherstellungshülle durch eine neue für `key`. Der bisherige
    /// Wiederherstellungsschlüssel ist danach ungültig; die Passworthüllen bleiben.
    pub fn set_recovery(&mut self, dek: &Dek, key: &RecoveryKey) -> Result<(), String> {
        let key_id = key.key_id();
        let salt = crypto::random_bytes::<SALT_LEN>()?;
        let kek = crypto::derive_recovery_key(key.bytes(), &salt);
        let sealed = crypto::seal(&kek, &recovery_aad(&key_id), dek.as_ref())?;
        self.recovery = RecoverySlot {
            key_id,
            salt: crypto::to_hex(&salt),
            nonce: crypto::to_hex(&sealed.nonce),
            ciphertext: crypto::to_hex(&sealed.ciphertext),
        };
        Ok(())
    }

    /// Fügt ein Konto hinzu: höchstens zwei Konten, höchstens eines je Rolle,
    /// Benutzername eindeutig (ohne Beachtung der Groß-/Kleinschreibung).
    pub fn add_user(
        &mut self,
        user_id: &str,
        username: &str,
        role: Role,
        password: &str,
        dek: &Dek,
        params: &KdfParams,
    ) -> Result<(), String> {
        if self.users.len() >= MAX_USERS {
            return Err("Es sind höchstens zwei Benutzerkonten zulässig.".to_string());
        }
        if self.users.iter().any(|slot| slot.role == role) {
            return Err(format!("Die Rolle „{}“ ist bereits besetzt.", role.label()));
        }
        if self.slot_by_username(username).is_some() {
            return Err("Dieser Benutzername ist bereits vergeben.".to_string());
        }
        let slot = seal_user_slot(user_id, username, role, password, dek, params)?;
        self.users.push(slot);
        Ok(())
    }

    /// Setzt ein neues Passwort (neues Salz, neue Hülle). Die alte Hülle ist
    /// damit ungültig.
    pub fn set_password(
        &mut self,
        user_id: &str,
        password: &str,
        dek: &Dek,
        params: &KdfParams,
    ) -> Result<(), String> {
        let (username, role) = {
            let slot = self
                .slot_by_id(user_id)
                .ok_or_else(|| "Das Konto wurde nicht gefunden.".to_string())?;
            (slot.username.clone(), slot.role)
        };
        let fresh = seal_user_slot(user_id, &username, role, password, dek, params)?;
        let slot = self
            .slot_by_id_mut(user_id)
            .ok_or_else(|| "Das Konto wurde nicht gefunden.".to_string())?;
        *slot = fresh;
        Ok(())
    }

    /// Entfernt die Hülle eines Kontos. Das Konto kann die Datenbank danach auch
    /// kryptografisch nicht mehr entsperren.
    pub fn remove_user(&mut self, user_id: &str) -> bool {
        let before = self.users.len();
        self.users.retain(|slot| slot.user_id != user_id);
        self.users.len() != before
    }

    /// Zählt einen Fehlversuch: Wartezeit 1, 2, 4 … höchstens 300 Sekunden.
    pub fn register_failure(&mut self, user_id: &str, now_unix: u64) {
        if let Some(slot) = self.slot_by_id_mut(user_id) {
            slot.failed_attempts = slot.failed_attempts.saturating_add(1);
            let exponent = (slot.failed_attempts - 1).min(8);
            let delay = (1u64 << exponent).min(300);
            slot.locked_until_unix = now_unix + delay;
        }
    }

    pub fn reset_failures(&mut self, user_id: &str) {
        if let Some(slot) = self.slot_by_id_mut(user_id) {
            slot.failed_attempts = 0;
            slot.locked_until_unix = 0;
        }
    }

    fn validate(&self) -> Result<(), String> {
        let broken = || "Die Schlüsseldatei ist beschädigt oder unvollständig.".to_string();
        if self.version != KEYSTORE_VERSION || self.users.len() > MAX_USERS {
            return Err(broken());
        }
        for slot in &self.users {
            if !slot.kdf.is_plausible() {
                return Err(broken());
            }
        }
        let mut roles: Vec<Role> = self.users.iter().map(|slot| slot.role).collect();
        roles.sort_by_key(|role| role.as_db());
        roles.dedup();
        if roles.len() != self.users.len() {
            return Err(broken());
        }
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Option<Keystore>, String> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(format!(
                    "Die Schlüsseldatei konnte nicht gelesen werden: {error}"
                ))
            }
        };
        let keystore: Keystore = serde_json::from_str(&text)
            .map_err(|_| "Die Schlüsseldatei ist beschädigt oder unvollständig.".to_string())?;
        keystore.validate()?;
        Ok(Some(keystore))
    }

    /// Speichert atomar: temporäre Datei schreiben, auf den Datenträger
    /// zwingen, dann umbenennen. Entweder der alte oder der neue Stand bleibt.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self)
            .map_err(|_| "Die Schlüsseldatei konnte nicht erzeugt werden.".to_string())?;
        let temp = path.with_extension("keystore.tmp");
        let write = || -> std::io::Result<()> {
            let mut file = fs::File::create(&temp)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            fs::rename(&temp, path)
        };
        write().map_err(|error| {
            let _ = fs::remove_file(&temp);
            format!("Die Schlüsseldatei konnte nicht gespeichert werden: {error}")
        })
    }
}
