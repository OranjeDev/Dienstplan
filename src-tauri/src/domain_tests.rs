//! Grenze des Bereichs `domain` (Phase 2 / Schritt 5): kein SQL, kein Tauri,
//! kein Datei- oder Netzzugriff, keine Verweise auf den übrigen Code.
//!
//! Gelesen wird das Verzeichnis selbst, damit auch neue Dateien geprüft werden.

use std::path::{Path, PathBuf};

/// Zeichenfolgen, die in `domain` nicht vorkommen dürfen.
const FORBIDDEN: [&str; 17] = [
    "rusqlite",
    "Connection",
    "Transaction",
    "SELECT ",
    "INSERT INTO",
    "UPDATE ",
    "DELETE FROM",
    "tauri",
    "AppHandle",
    "std::fs",
    "std::net",
    "std::process",
    "crate::database",
    "crate::scheduler",
    "crate::migrations",
    "crate::export",
    "super::super",
];

fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
}

/// Verstöße im Quelltext; Kommentarzeilen zählen nicht.
fn violations(source: &str) -> Vec<String> {
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    let code = code.join("\n");
    let mut found: Vec<String> = FORBIDDEN
        .iter()
        .filter(|word| code.contains(**word))
        .map(|word| word.to_string())
        .collect();
    // Jeder Verweis von der Kratenwurzel muss wieder in `domain` landen.
    if code
        .split("crate::")
        .skip(1)
        .any(|rest| !rest.starts_with("domain::"))
    {
        found.push("crate:: außerhalb von domain".into());
    }
    found
}

#[test]
fn domain_has_no_sql_tauri_or_outside_references() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/domain");
    let mut files = Vec::new();
    rust_files(&dir, &mut files);
    assert!(files.len() >= 27, "nur {} Dateien gefunden", files.len());
    let found: Vec<String> = files
        .iter()
        .flat_map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            violations(&std::fs::read_to_string(path).unwrap())
                .into_iter()
                .map(move |word| format!("{name}: {word}"))
        })
        .collect();
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn the_check_actually_detects_violations() {
    assert!(violations("// rusqlite nur im Kommentar\nfn f() {}").is_empty());
    assert!(violations("use crate::domain::catalog;").is_empty());
    for bad in [
        "use rusqlite::params;",
        "fn f(c: &Connection) {}",
        "let q = \"SELECT id FROM employees\";",
        "#[tauri::command]",
        "use crate::scheduler::repository;",
        "use crate::database::open_connection;",
        "let d = crate::export::name();",
    ] {
        assert!(!violations(bad).is_empty(), "nicht erkannt: {bad}");
    }
}
