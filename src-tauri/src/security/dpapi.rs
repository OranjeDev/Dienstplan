//! Windows DPAPI (Benutzerkontext) für den Kartenschlüssel.
//!
//! `CryptProtectData` ohne `LOCAL_MACHINE`: nur dasselbe Windows-Benutzerkonto
//! kann entschlüsseln. Keine Oberfläche, eine feste Zusatzkennung trennt
//! Anwendungen (kein Geheimnis).

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    const ENTROPY: &[u8] = b"de.dienstplan.app/card-key/v1";

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        }
    }

    /// Kopiert das Ergebnis aus dem von Windows angelegten Puffer und gibt ihn frei.
    ///
    /// # Safety
    /// `out` muss ein erfolgreich gefülltes Ergebnis einer DPAPI-Funktion sein.
    unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        std::ptr::write_bytes(out.pbData, 0, out.cbData as usize);
        LocalFree(out.pbData as _);
        result
    }

    pub fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
        let input = blob(data);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        // SAFETY: Eingaben zeigen auf gültige Puffer, die den Aufruf überdauern;
        // `out` wird von Windows gefüllt und in `take` freigegeben.
        unsafe {
            if CryptProtectData(
                &input,
                std::ptr::null(),
                &entropy,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            ) == 0
            {
                return Err(
                    "Windows konnte den Kartenschlüssel nicht schützen (DPAPI).".to_string()
                );
            }
            Ok(take(out))
        }
    }

    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
        let input = blob(data);
        let entropy = blob(ENTROPY);
        let mut out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        // SAFETY: wie oben.
        unsafe {
            if CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                &entropy,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            ) == 0
            {
                return Err(
                    "Windows konnte den Kartenschlüssel nicht entschlüsseln (DPAPI).".to_string(),
                );
            }
            Ok(take(out))
        }
    }
}

#[cfg(not(windows))]
mod imp {
    const UNSUPPORTED: &str =
        "Der Kartenschlüssel kann nur unter Windows (DPAPI) geschützt werden.";

    pub fn protect(_: &[u8]) -> Result<Vec<u8>, String> {
        Err(UNSUPPORTED.to_string())
    }

    pub fn unprotect(_: &[u8]) -> Result<Vec<u8>, String> {
        Err(UNSUPPORTED.to_string())
    }
}

pub use imp::{protect, unprotect};
