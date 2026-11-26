//! Kartenkennung des Ausweislesers.
//!
//! Die Kennung ist **kein Geheimnis**, aber sie wird nie protokolliert,
//! gespeichert oder an das Frontend zurückgegeben. Gültig sind ausschließlich
//! 4 bis 64 Zeichen aus 0-9, A-Z, a-z (Großschreibung wird vereinheitlicht).

pub const MIN_LENGTH: usize = 4;
pub const MAX_LENGTH: usize = 64;

pub struct CardId(String);

impl CardId {
    pub fn parse(raw: &str) -> Result<CardId, ()> {
        let text = raw.trim_end_matches(['\r', '\n', '\t']);
        if text.len() < MIN_LENGTH
            || text.len() > MAX_LENGTH
            || !text.bytes().all(|b| b.is_ascii_alphanumeric())
        {
            return Err(());
        }
        Ok(CardId(text.to_ascii_uppercase()))
    }

    /// Vereinheitlichte Kennung – nur für den HMAC-Prüfwert.
    pub fn normalized(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for CardId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let _ = &self.0;
        f.write_str("CardId(<verborgen>)")
    }
}
